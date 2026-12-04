//! Projection rows, checkpoints and set-aside events on Postgres.
//!
//! `append` and `read_all` are not touched. The runner reads the log through `read_all` and
//! writes rows here, in their own transaction, with the checkpoint.

use sqlx::{Postgres, Row};
use triad_core::projection::{ColumnChange, ColumnDef, diff_columns, is_safe_ident};
use triad_runtime::{
    AsideEvent, AsideStatus, PrepareOutcome, ProjectionCommit, ProjectionMeta, StoreError,
};

use crate::{PostgresStore, backend, to_i64};

fn ident(name: &str) -> Result<(), StoreError> {
    if is_safe_ident(name) {
        Ok(())
    } else {
        Err(StoreError::Backend(format!(
            "`{name}` is not a safe SQL identifier"
        )))
    }
}

fn lock_keys(name: &str, version: u32) -> (i32, i32) {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in format!("triad-projection:{name}:{version}").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let first = hash as i32;
    let second = (hash >> 32) as i32;
    if first == 0 && second == 0 {
        (7_482_190, 3)
    } else {
        (first, second)
    }
}

impl PostgresStore {
    pub(crate) async fn projection_try_lock(
        &self,
        name: &str,
        version: u32,
        holder: &str,
    ) -> Result<bool, StoreError> {
        let key = (name.to_owned(), version);
        if let Some((current, _)) = self
            .projection_locks
            .lock()
            .map_err(|err| backend(err.to_string()))?
            .get(&key)
        {
            return Ok(current == holder);
        }
        let (first, second) = lock_keys(name, version);
        let mut connection = self.pool().acquire().await.map_err(backend)?;
        let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock($1, $2)")
            .bind(first)
            .bind(second)
            .fetch_one(&mut *connection)
            .await
            .map_err(backend)?;
        if !locked {
            return Ok(false);
        }
        self.projection_locks
            .lock()
            .map_err(|err| backend(err.to_string()))?
            .insert(key, (holder.to_owned(), connection));
        Ok(true)
    }

    pub(crate) async fn projection_unlock(
        &self,
        name: &str,
        version: u32,
        _holder: &str,
    ) -> Result<(), StoreError> {
        let key = (name.to_owned(), version);
        let Some((_, mut connection)) = ({
            let mut guard = self
                .projection_locks
                .lock()
                .map_err(|err| backend(err.to_string()))?;
            match guard.get(&key) {
                Some((current, _)) if current == _holder => guard.remove(&key),
                _ => None,
            }
        }) else {
            return Ok(());
        };
        let (first, second) = lock_keys(name, version);
        sqlx::query("SELECT pg_advisory_unlock($1, $2)")
            .bind(first)
            .bind(second)
            .execute(&mut *connection)
            .await
            .map_err(backend)?;
        Ok(())
    }

    pub(crate) async fn projection_metas(
        &self,
        name: &str,
    ) -> Result<Vec<ProjectionMeta>, StoreError> {
        let rows = sqlx::query(
            "SELECT name, version, active, schema_hash, storage, holder, position \
             FROM triad_projection_meta WHERE name = $1 ORDER BY version",
        )
        .bind(name)
        .fetch_all(self.pool())
        .await
        .map_err(backend)?;
        rows.iter().map(meta_from_row).collect()
    }

    pub(crate) async fn projection_statuses(&self) -> Result<Vec<ProjectionMeta>, StoreError> {
        let rows = sqlx::query(
            "SELECT name, version, active, schema_hash, storage, holder, position \
             FROM triad_projection_meta ORDER BY name, version",
        )
        .fetch_all(self.pool())
        .await
        .map_err(backend)?;
        rows.iter().map(meta_from_row).collect()
    }

    pub(crate) async fn projection_upsert_meta(
        &self,
        meta: &ProjectionMeta,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO triad_projection_meta \
             (name, version, active, schema_hash, storage, holder, position) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (name, version) DO UPDATE SET \
               active = EXCLUDED.active, schema_hash = EXCLUDED.schema_hash, \
               storage = EXCLUDED.storage, holder = EXCLUDED.holder, \
               position = EXCLUDED.position, updated_at = now()",
        )
        .bind(&meta.name)
        .bind(i32::try_from(meta.version).map_err(backend)?)
        .bind(meta.active)
        .bind(&meta.schema_hash)
        .bind(&meta.storage)
        .bind(&meta.holder)
        .bind(to_i64(meta.position)?)
        .execute(self.pool())
        .await
        .map(|_| ())
        .map_err(backend)
    }

    pub(crate) async fn projection_commit(
        &self,
        commit: &ProjectionCommit,
    ) -> Result<bool, StoreError> {
        let mut tx = self.pool().begin().await.map_err(backend)?;
        let wrote = write_commit(&mut tx, commit).await?;
        if !wrote {
            return Ok(false);
        }
        tx.commit().await.map_err(backend)?;
        Ok(true)
    }

    pub(crate) async fn projection_row(
        &self,
        name: &str,
        version: u32,
        key: &str,
        table: Option<&str>,
    ) -> Result<Option<serde_json::Value>, StoreError> {
        if let Some(table) = table {
            let columns = live_columns(self.pool(), table).await?;
            let rows = read_table(self.pool(), table, &columns, Some(key)).await?;
            return Ok(rows.into_iter().next().map(|(_, doc)| doc));
        }
        let doc: Option<serde_json::Value> = sqlx::query_scalar(
            "SELECT doc FROM triad_projection_rows \
             WHERE projection = $1 AND version = $2 AND row_key = $3",
        )
        .bind(name)
        .bind(i32::try_from(version).map_err(backend)?)
        .bind(key)
        .fetch_optional(self.pool())
        .await
        .map_err(backend)?;
        Ok(doc)
    }

    pub(crate) async fn projection_rows(
        &self,
        name: &str,
        version: u32,
        table: Option<&str>,
    ) -> Result<Vec<(String, serde_json::Value)>, StoreError> {
        if let Some(table) = table {
            let columns = live_columns(self.pool(), table).await?;
            return read_table(self.pool(), table, &columns, None).await;
        }
        let rows = sqlx::query(
            "SELECT row_key, doc FROM triad_projection_rows \
             WHERE projection = $1 AND version = $2 ORDER BY row_key",
        )
        .bind(name)
        .bind(i32::try_from(version).map_err(backend)?)
        .fetch_all(self.pool())
        .await
        .map_err(backend)?;
        rows.iter()
            .map(|row| {
                Ok((
                    row.try_get("row_key").map_err(backend)?,
                    row.try_get("doc").map_err(backend)?,
                ))
            })
            .collect()
    }

    pub(crate) async fn projection_aside(
        &self,
        name: &str,
        version: u32,
    ) -> Result<Vec<AsideEvent>, StoreError> {
        let rows = sqlx::query(
            "SELECT position, aggregate, stream_id, event_id, event_type, schema_version, \
             stream_version, payload, actor, tenant, correlation_id, causation_id, message, status \
             FROM triad_projection_aside WHERE projection = $1 AND version = $2 \
             ORDER BY position",
        )
        .bind(name)
        .bind(i32::try_from(version).map_err(backend)?)
        .fetch_all(self.pool())
        .await
        .map_err(backend)?;
        rows.iter().map(aside_from_row).collect()
    }

    pub(crate) async fn projection_prepare_table(
        &self,
        table: &str,
        columns: &[ColumnDef],
        auto_migrate: bool,
    ) -> Result<PrepareOutcome, StoreError> {
        ident(table)?;
        for column in columns {
            ident(&column.name)?;
        }
        let have = live_columns(self.pool(), table).await?;
        if have.is_empty() && !table_exists(self.pool(), table).await? {
            create_table(self.pool(), table, columns).await?;
            return Ok(PrepareOutcome::Created);
        }
        let changes = diff_columns(&have, columns);
        if changes.is_empty() {
            return Ok(PrepareOutcome::Unchanged);
        }
        let sql = triad_runtime::migration_sql(table, &have, columns);
        if !auto_migrate {
            return Ok(PrepareOutcome::Blocked { sql });
        }
        apply_changes(self.pool(), table, &changes).await?;
        Ok(PrepareOutcome::Migrated { sql })
    }

    pub(crate) async fn projection_reset(
        &self,
        name: &str,
        version: u32,
        table: Option<&str>,
        schema_hash: &str,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool().begin().await.map_err(backend)?;
        let version_i = i32::try_from(version).map_err(backend)?;
        if let Some(table) = table {
            ident(table)?;
            sqlx::query(&format!("DELETE FROM {table}"))
                .execute(&mut *tx)
                .await
                .map_err(backend)?;
        } else {
            sqlx::query("DELETE FROM triad_projection_rows WHERE projection = $1 AND version = $2")
                .bind(name)
                .bind(version_i)
                .execute(&mut *tx)
                .await
                .map_err(backend)?;
        }
        sqlx::query("DELETE FROM triad_projection_aside WHERE projection = $1 AND version = $2")
            .bind(name)
            .bind(version_i)
            .execute(&mut *tx)
            .await
            .map_err(backend)?;
        sqlx::query(
            "UPDATE triad_projection_meta SET position = 0, schema_hash = $3, updated_at = now() \
             WHERE name = $1 AND version = $2",
        )
        .bind(name)
        .bind(version_i)
        .bind(schema_hash)
        .execute(&mut *tx)
        .await
        .map_err(backend)?;
        tx.commit().await.map_err(backend)?;
        Ok(())
    }
}

/// Writes `commit` and rolls the transaction back. Tests use this to prove a crash between the
/// row write and the checkpoint leaves nothing behind.
///
/// # Errors
/// Store failures from the writes themselves.
#[doc(hidden)]
pub async fn projection_commit_rolls_back(
    store: &PostgresStore,
    commit: &ProjectionCommit,
) -> Result<(), StoreError> {
    let mut tx = store.pool().begin().await.map_err(backend)?;
    let _ = write_commit(&mut tx, commit).await?;
    Ok(())
}

async fn write_commit(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    commit: &ProjectionCommit,
) -> Result<bool, StoreError> {
    let version = i32::try_from(commit.version).map_err(backend)?;
    let position = to_i64(commit.new_position)?;
    for (key, value) in &commit.rows {
        match (&commit.table, value) {
            (None, Some(doc)) => {
                sqlx::query(
                    "INSERT INTO triad_projection_rows (projection, version, row_key, doc, position) \
                     VALUES ($1, $2, $3, $4, $5) \
                     ON CONFLICT (projection, version, row_key) DO UPDATE \
                     SET doc = EXCLUDED.doc, position = EXCLUDED.position",
                )
                .bind(&commit.name)
                .bind(version)
                .bind(key)
                .bind(doc)
                .bind(position)
                .execute(&mut **tx)
                .await
                .map_err(backend)?;
            }
            (None, None) => {
                sqlx::query(
                    "DELETE FROM triad_projection_rows \
                     WHERE projection = $1 AND version = $2 AND row_key = $3",
                )
                .bind(&commit.name)
                .bind(version)
                .bind(key)
                .execute(&mut **tx)
                .await
                .map_err(backend)?;
            }
            (Some(table), Some(doc)) => {
                ident(table)?;
                upsert_table(tx, table, &commit.columns, key, position, doc).await?;
            }
            (Some(table), None) => {
                ident(table)?;
                sqlx::query(&format!("DELETE FROM {table} WHERE triad_key = $1"))
                    .bind(key)
                    .execute(&mut **tx)
                    .await
                    .map_err(backend)?;
            }
        }
    }
    for position in &commit.clear_aside {
        sqlx::query(
            "DELETE FROM triad_projection_aside \
             WHERE projection = $1 AND version = $2 AND position = $3",
        )
        .bind(&commit.name)
        .bind(version)
        .bind(to_i64(*position)?)
        .execute(&mut **tx)
        .await
        .map_err(backend)?;
    }
    for event in &commit.aside {
        sqlx::query(
            "INSERT INTO triad_projection_aside \
             (projection, version, position, aggregate, stream_id, event_id, event_type, \
              schema_version, stream_version, payload, actor, tenant, correlation_id, \
              causation_id, message, status) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16) \
             ON CONFLICT (projection, version, position) DO UPDATE SET \
               message = EXCLUDED.message, status = EXCLUDED.status",
        )
        .bind(&commit.name)
        .bind(version)
        .bind(to_i64(event.position)?)
        .bind(&event.aggregate)
        .bind(&event.stream_id)
        .bind(&event.event_id)
        .bind(&event.event_type)
        .bind(i32::try_from(event.schema_version).map_err(backend)?)
        .bind(to_i64(event.stream_version)?)
        .bind(&event.payload)
        .bind(&event.actor)
        .bind(&event.tenant)
        .bind(&event.correlation_id)
        .bind(&event.causation_id)
        .bind(&event.message)
        .bind(event.status.as_str())
        .execute(&mut **tx)
        .await
        .map_err(backend)?;
    }
    let updated = sqlx::query(
        "INSERT INTO triad_projection_meta \
         (name, version, active, schema_hash, storage, holder, position) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (name, version) DO UPDATE SET \
           position = EXCLUDED.position, schema_hash = EXCLUDED.schema_hash, \
           storage = EXCLUDED.storage, holder = EXCLUDED.holder, \
           active = CASE WHEN $8 THEN true ELSE triad_projection_meta.active END, \
           updated_at = now() \
         WHERE triad_projection_meta.position = $9",
    )
    .bind(&commit.name)
    .bind(version)
    .bind(commit.make_active)
    .bind(&commit.schema_hash)
    .bind(&commit.storage)
    .bind(&commit.holder)
    .bind(position)
    .bind(commit.make_active)
    .bind(to_i64(commit.expected_position)?)
    .execute(&mut **tx)
    .await
    .map_err(backend)?;
    if updated.rows_affected() == 0 {
        return Ok(false);
    }
    if commit.make_active {
        sqlx::query(
            "UPDATE triad_projection_meta SET active = (version = $2), updated_at = now() \
             WHERE name = $1",
        )
        .bind(&commit.name)
        .bind(version)
        .execute(&mut **tx)
        .await
        .map_err(backend)?;
    }
    Ok(true)
}

fn meta_from_row(row: &sqlx::postgres::PgRow) -> Result<ProjectionMeta, StoreError> {
    let version: i32 = row.try_get("version").map_err(backend)?;
    let position: i64 = row.try_get("position").map_err(backend)?;
    Ok(ProjectionMeta {
        name: row.try_get("name").map_err(backend)?,
        version: u32::try_from(version).map_err(backend)?,
        active: row.try_get("active").map_err(backend)?,
        schema_hash: row.try_get("schema_hash").map_err(backend)?,
        storage: row.try_get("storage").map_err(backend)?,
        holder: row.try_get("holder").map_err(backend)?,
        position: u64::try_from(position).map_err(backend)?,
    })
}

fn aside_from_row(row: &sqlx::postgres::PgRow) -> Result<AsideEvent, StoreError> {
    let position: i64 = row.try_get("position").map_err(backend)?;
    let schema_version: i32 = row.try_get("schema_version").map_err(backend)?;
    let stream_version: i64 = row.try_get("stream_version").map_err(backend)?;
    let status: String = row.try_get("status").map_err(backend)?;
    Ok(AsideEvent {
        position: u64::try_from(position).map_err(backend)?,
        aggregate: row.try_get("aggregate").map_err(backend)?,
        stream_id: row.try_get("stream_id").map_err(backend)?,
        event_id: row.try_get("event_id").map_err(backend)?,
        event_type: row.try_get("event_type").map_err(backend)?,
        schema_version: u32::try_from(schema_version).map_err(backend)?,
        stream_version: u64::try_from(stream_version).map_err(backend)?,
        payload: row.try_get("payload").map_err(backend)?,
        actor: row.try_get("actor").map_err(backend)?,
        tenant: row.try_get("tenant").map_err(backend)?,
        correlation_id: row.try_get("correlation_id").map_err(backend)?,
        causation_id: row.try_get("causation_id").map_err(backend)?,
        message: row.try_get("message").map_err(backend)?,
        status: AsideStatus::parse(&status),
    })
}

async fn table_exists(pool: &sqlx::PgPool, table: &str) -> Result<bool, StoreError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.tables \
         WHERE table_schema = current_schema() AND table_name = $1)",
    )
    .bind(table)
    .fetch_one(pool)
    .await
    .map_err(backend)?;
    Ok(exists)
}

async fn live_columns(pool: &sqlx::PgPool, table: &str) -> Result<Vec<ColumnDef>, StoreError> {
    let rows = sqlx::query(
        "SELECT column_name, udt_name FROM information_schema.columns \
         WHERE table_schema = current_schema() AND table_name = $1 ORDER BY ordinal_position",
    )
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(backend)?;
    let mut columns = Vec::new();
    for row in rows {
        let name: String = row.try_get("column_name").map_err(backend)?;
        if name == "triad_key" || name == "triad_position" {
            continue;
        }
        let udt: String = row.try_get("udt_name").map_err(backend)?;
        columns.push(ColumnDef {
            name,
            sql_type: match udt.as_str() {
                "int8" => "bigint",
                "float8" => "double precision",
                "bool" => "boolean",
                "jsonb" => "jsonb",
                _ => "text",
            }
            .to_owned(),
            nullable: true,
        });
    }
    Ok(columns)
}

async fn create_table(
    pool: &sqlx::PgPool,
    table: &str,
    columns: &[ColumnDef],
) -> Result<(), StoreError> {
    let mut body = "triad_key TEXT PRIMARY KEY, triad_position BIGINT NOT NULL".to_owned();
    for column in columns {
        body.push_str(&format!(", {} {}", column.name, column.sql_type));
    }
    sqlx::query(&format!("CREATE TABLE {table} ({body})"))
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(backend)
}

async fn apply_changes(
    pool: &sqlx::PgPool,
    table: &str,
    changes: &[ColumnChange],
) -> Result<(), StoreError> {
    let mut tx = pool.begin().await.map_err(backend)?;
    for change in changes {
        match change {
            ColumnChange::Add(column) => {
                sqlx::query(&format!(
                    "ALTER TABLE {table} ADD COLUMN {} {}",
                    column.name, column.sql_type
                ))
                .execute(&mut *tx)
                .await
                .map_err(backend)?;
            }
            ColumnChange::Drop { name } => {
                sqlx::query(&format!("ALTER TABLE {table} DROP COLUMN {name}"))
                    .execute(&mut *tx)
                    .await
                    .map_err(backend)?;
            }
            ColumnChange::Retype { name, to, .. } => {
                sqlx::query("SAVEPOINT triad_retype")
                    .execute(&mut *tx)
                    .await
                    .map_err(backend)?;
                let cast =
                    format!("ALTER TABLE {table} ALTER COLUMN {name} TYPE {to} USING {name}::{to}");
                if sqlx::query(&cast).execute(&mut *tx).await.is_err() {
                    sqlx::query("ROLLBACK TO SAVEPOINT triad_retype")
                        .execute(&mut *tx)
                        .await
                        .map_err(backend)?;
                    sqlx::query(&format!("ALTER TABLE {table} DROP COLUMN {name}"))
                        .execute(&mut *tx)
                        .await
                        .map_err(backend)?;
                    sqlx::query(&format!("ALTER TABLE {table} ADD COLUMN {name} {to}"))
                        .execute(&mut *tx)
                        .await
                        .map_err(backend)?;
                }
                sqlx::query("RELEASE SAVEPOINT triad_retype")
                    .execute(&mut *tx)
                    .await
                    .map_err(backend)?;
            }
        }
    }
    tx.commit().await.map_err(backend)?;
    Ok(())
}

async fn upsert_table(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    table: &str,
    columns: &[ColumnDef],
    key: &str,
    position: i64,
    doc: &serde_json::Value,
) -> Result<(), StoreError> {
    let mut names = "triad_key, triad_position".to_owned();
    let mut values = "$1, $2".to_owned();
    let mut updates = "triad_position = EXCLUDED.triad_position".to_owned();
    for (index, column) in columns.iter().enumerate() {
        let n = index + 3;
        names.push_str(&format!(", {}", column.name));
        values.push_str(&format!(", ${n}::{}", column.sql_type));
        updates.push_str(&format!(", {} = EXCLUDED.{}", column.name, column.name));
    }
    let sql = format!(
        "INSERT INTO {table} ({names}) VALUES ({values}) \
         ON CONFLICT (triad_key) DO UPDATE SET {updates}"
    );
    let mut query = sqlx::query(&sql).bind(key).bind(position);
    for column in columns {
        query = query.bind(column_text(doc.get(&column.name)));
    }
    query.execute(&mut **tx).await.map(|_| ()).map_err(backend)
}

fn column_text(value: Option<&serde_json::Value>) -> Option<String> {
    match value {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(text)) => Some(text.clone()),
        Some(serde_json::Value::Bool(flag)) => Some(flag.to_string()),
        Some(other) => Some(other.to_string()),
    }
}

async fn read_table(
    pool: &sqlx::PgPool,
    table: &str,
    columns: &[ColumnDef],
    only: Option<&str>,
) -> Result<Vec<(String, serde_json::Value)>, StoreError> {
    ident(table)?;
    let mut select = "triad_key".to_owned();
    for column in columns {
        ident(&column.name)?;
        select.push_str(&format!(", {}::text AS {}", column.name, column.name));
    }
    let sql = if only.is_some() {
        format!("SELECT {select} FROM {table} WHERE triad_key = $1")
    } else {
        format!("SELECT {select} FROM {table} ORDER BY triad_key")
    };
    let mut query = sqlx::query(&sql);
    if let Some(key) = only {
        query = query.bind(key);
    }
    let rows = query.fetch_all(pool).await.map_err(backend)?;
    rows.iter()
        .map(|row| {
            let key: String = row.try_get("triad_key").map_err(backend)?;
            let mut doc = serde_json::Map::new();
            for column in columns {
                let text: Option<String> = row.try_get(column.name.as_str()).map_err(backend)?;
                if let Some(text) = text {
                    doc.insert(column.name.clone(), text_to_json(&column.sql_type, &text));
                }
            }
            Ok((key, serde_json::Value::Object(doc)))
        })
        .collect()
}

fn text_to_json(sql_type: &str, text: &str) -> serde_json::Value {
    match sql_type {
        "bigint" | "double precision" => text
            .parse::<serde_json::Number>()
            .map(serde_json::Value::Number)
            .unwrap_or_else(|_| serde_json::Value::String(text.to_owned())),
        "boolean" => serde_json::Value::Bool(text == "true" || text == "t"),
        "jsonb" => serde_json::from_str(text)
            .unwrap_or_else(|_| serde_json::Value::String(text.to_owned())),
        _ => serde_json::Value::String(text.to_owned()),
    }
}
