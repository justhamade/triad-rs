//! Names are the join keys of the whole catalog, so the rules live in one place.
//!
//! * Commands and events are enums using serde's default (externally tagged) representation.
//!   The variant name is the serde wire name (`#[serde(rename)]` therefore changes it).
//! * Error codes match `^[a-z][a-z0-9_]*\.[a-z][a-z0-9_]*$` and are unique per application.
//! * Scenario names are unique per aggregate.
//!
//! M0 learns variant names without a macro (from values, and from the JSON Schema for
//! completeness checks); the M1 `#[derive(Model)]` generates them statically.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Returns the variant name of an externally tagged enum value, if it has one.
///
/// Reads the name serde passes for the variant and skips the payload, so the cost does not
/// grow with the command's fields. A value that is not an enum variant (a hand-written
/// `Serialize`) is serialized to JSON as before: a string, or an object with one key.
///
/// ```
/// use serde::Serialize;
/// use triad_core::naming::variant_name;
///
/// #[derive(Serialize)]
/// enum Command {
///     Close,
///     #[serde(rename = "deposit")]
///     Deposit { amount_cents: u64, memo: String },
/// }
///
/// assert_eq!(variant_name(&Command::Close).as_deref(), Some("Close"));
/// let deposit = Command::Deposit { amount_cents: 5, memo: "rent".into() };
/// assert_eq!(variant_name(&deposit).as_deref(), Some("deposit"));
/// assert_eq!(variant_name(&42), None);
/// ```
pub fn variant_name<T: Serialize>(value: &T) -> Option<String> {
    match value.serialize(VariantNameSerializer) {
        Ok(name) => Some(name),
        Err(NotAVariant::Custom) => None,
        Err(NotAVariant::Fallback) => match serde_json::to_value(value).ok()? {
            Value::String(name) => Some(name),
            Value::Object(map) if map.len() == 1 => map.into_iter().next().map(|(k, _)| k),
            _ => None,
        },
    }
}

/// Why [`VariantNameSerializer`] gave no name.
#[derive(Debug)]
enum NotAVariant {
    /// Not an enum variant: [`variant_name`] serializes to JSON instead.
    Fallback,
    /// The value's own `Serialize` failed.
    Custom,
}

impl std::fmt::Display for NotAVariant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not an enum variant")
    }
}

impl std::error::Error for NotAVariant {}

impl serde::ser::Error for NotAVariant {
    fn custom<M: std::fmt::Display>(_: M) -> Self {
        Self::Custom
    }
}

/// A serializer that returns an enum variant's name and never visits its fields.
struct VariantNameSerializer;

/// The fields of a tuple or struct variant, skipped.
struct SkipFields(&'static str);

impl serde::ser::SerializeTupleVariant for SkipFields {
    type Ok = String;
    type Error = NotAVariant;
    fn serialize_field<V: Serialize + ?Sized>(&mut self, _: &V) -> Result<(), NotAVariant> {
        Ok(())
    }
    fn end(self) -> Result<String, NotAVariant> {
        Ok(self.0.to_owned())
    }
}

impl serde::ser::SerializeStructVariant for SkipFields {
    type Ok = String;
    type Error = NotAVariant;
    fn serialize_field<V: Serialize + ?Sized>(
        &mut self,
        _: &'static str,
        _: &V,
    ) -> Result<(), NotAVariant> {
        Ok(())
    }
    fn end(self) -> Result<String, NotAVariant> {
        Ok(self.0.to_owned())
    }
}

/// Serializer methods for values that are not enum variants: hand them to the JSON fallback.
macro_rules! fallback {
    ($($method:ident($($arg:ty),*);)*) => {
        $(fn $method(self, $(_: $arg),*) -> Result<String, NotAVariant> {
            Err(NotAVariant::Fallback)
        })*
    };
}

impl serde::Serializer for VariantNameSerializer {
    type Ok = String;
    type Error = NotAVariant;
    type SerializeSeq = serde::ser::Impossible<String, NotAVariant>;
    type SerializeTuple = serde::ser::Impossible<String, NotAVariant>;
    type SerializeTupleStruct = serde::ser::Impossible<String, NotAVariant>;
    type SerializeTupleVariant = SkipFields;
    type SerializeMap = serde::ser::Impossible<String, NotAVariant>;
    type SerializeStruct = serde::ser::Impossible<String, NotAVariant>;
    type SerializeStructVariant = SkipFields;

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<String, NotAVariant> {
        Ok(variant.to_owned())
    }

    fn serialize_newtype_variant<V: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: &V,
    ) -> Result<String, NotAVariant> {
        Ok(variant.to_owned())
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<SkipFields, NotAVariant> {
        Ok(SkipFields(variant))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<SkipFields, NotAVariant> {
        Ok(SkipFields(variant))
    }

    // A hand-written `Serialize` that writes the name as a string, as JSON would read it.
    fn serialize_str(self, name: &str) -> Result<String, NotAVariant> {
        Ok(name.to_owned())
    }

    fn serialize_newtype_struct<V: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &V,
    ) -> Result<String, NotAVariant> {
        value.serialize(self)
    }

    fallback! {
        serialize_bool(bool);
        serialize_i8(i8);
        serialize_i16(i16);
        serialize_i32(i32);
        serialize_i64(i64);
        serialize_u8(u8);
        serialize_u16(u16);
        serialize_u32(u32);
        serialize_u64(u64);
        serialize_f32(f32);
        serialize_f64(f64);
        serialize_char(char);
        serialize_bytes(&[u8]);
        serialize_none();
        serialize_unit();
        serialize_unit_struct(&'static str);
    }

    // JSON writes `Some(x)` as `x`.
    fn serialize_some<V: Serialize + ?Sized>(self, value: &V) -> Result<String, NotAVariant> {
        value.serialize(self)
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Self::SerializeSeq, NotAVariant> {
        Err(NotAVariant::Fallback)
    }
    fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, NotAVariant> {
        Err(NotAVariant::Fallback)
    }
    fn serialize_tuple_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeTupleStruct, NotAVariant> {
        Err(NotAVariant::Fallback)
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Self::SerializeMap, NotAVariant> {
        Err(NotAVariant::Fallback)
    }
    fn serialize_struct(
        self,
        _: &'static str,
        _: usize,
    ) -> Result<Self::SerializeStruct, NotAVariant> {
        Err(NotAVariant::Fallback)
    }
}

/// Like [`variant_name`] but never fails; used for messages.
pub fn variant_name_or_unknown<T: Serialize>(value: &T) -> String {
    variant_name(value).unwrap_or_else(|| "<unnamed>".to_owned())
}

/// Variant names of an externally tagged enum, read from its JSON Schema.
///
/// Returns `None` when the schema is not in the shape schemars produces for externally tagged
/// enums (e.g. internally tagged or untagged enums), which `check` reports as unsupported.
pub fn schema_variant_names(schema: &Value) -> Option<Vec<String>> {
    let mut names: Vec<String> = Vec::new();
    push_enum_values(schema, &mut names);
    for key in ["oneOf", "anyOf"] {
        let Some(entries) = schema.get(key).and_then(Value::as_array) else {
            continue;
        };
        for entry in entries {
            if let Some(constant) = entry.get("const").and_then(Value::as_str) {
                names.push(constant.to_owned());
            } else if entry.get("enum").is_some() {
                push_enum_values(entry, &mut names);
            } else {
                let properties = entry.get("properties").and_then(Value::as_object)?;
                let required_one = entry
                    .get("required")
                    .and_then(Value::as_array)
                    .is_some_and(|r| r.len() == 1);
                // Internally tagged enums also have one required property, but its schema is a
                // constant (the tag value); externally tagged payloads never are.
                let tag_like = properties
                    .values()
                    .any(|p| p.get("const").is_some() || p.get("enum").is_some());
                match (properties.len(), required_one, properties.keys().next()) {
                    (1, true, Some(name)) if !tag_like => names.push(name.clone()),
                    _ => return None,
                }
            }
        }
    }
    if names.is_empty() { None } else { Some(names) }
}

/// Rust syntax shape of an enum variant, as far as the JSON Schema reveals it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariantShape {
    /// `Variant`
    Unit,
    /// `Variant { .. }`
    Struct,
    /// `Variant(..)`
    Tuple,
}

/// Looks up the shape of variant `name` in an externally tagged enum schema.
pub fn variant_shape(schema: &Value, name: &str) -> Option<VariantShape> {
    let mut candidates: Vec<&Value> = Vec::new();
    candidates.push(schema);
    for key in ["oneOf", "anyOf"] {
        if let Some(entries) = schema.get(key).and_then(Value::as_array) {
            candidates.extend(entries);
        }
    }
    for entry in candidates {
        let is_unit = entry.get("const").and_then(Value::as_str) == Some(name)
            || entry
                .get("enum")
                .and_then(Value::as_array)
                .is_some_and(|values| values.iter().any(|v| v.as_str() == Some(name)));
        if is_unit {
            return Some(VariantShape::Unit);
        }
        if let Some(payload) = entry.get("properties").and_then(|p| p.get(name)) {
            let is_struct = payload.get("properties").is_some()
                || payload.get("type").and_then(Value::as_str) == Some("object");
            return Some(if is_struct {
                VariantShape::Struct
            } else {
                VariantShape::Tuple
            });
        }
    }
    None
}

/// Field names and a short type hint for a struct-shaped externally tagged variant.
///
/// Returns `None` when the variant is missing or is not a JSON object. Hints come from the
/// schema (`string`, `integer`, …) so a scenario stub can name the fields it must fill in.
pub fn command_struct_fields(schema: &Value, variant: &str) -> Option<Vec<(String, String)>> {
    let payload = variant_payload(schema, variant)?;
    let properties = payload.get("properties")?.as_object()?;
    if properties.is_empty() && payload.get("type").and_then(Value::as_str) != Some("object") {
        return None;
    }
    let mut fields: Vec<(String, String)> = properties
        .iter()
        .map(|(name, child)| (name.clone(), schema_type_hint(child)))
        .collect();
    fields.sort_by(|a, b| a.0.cmp(&b.0));
    Some(fields)
}

fn variant_payload<'a>(schema: &'a Value, variant: &str) -> Option<&'a Value> {
    let mut candidates: Vec<&Value> = vec![schema];
    for key in ["oneOf", "anyOf"] {
        if let Some(entries) = schema.get(key).and_then(Value::as_array) {
            candidates.extend(entries);
        }
    }
    for entry in candidates {
        if let Some(payload) = entry.get("properties").and_then(|p| p.get(variant)) {
            return Some(payload);
        }
    }
    None
}

fn schema_type_hint(schema: &Value) -> String {
    match schema.get("type").and_then(Value::as_str) {
        Some("string") => "String".to_owned(),
        Some("integer") => "integer".to_owned(),
        Some("number") => "number".to_owned(),
        Some("boolean") => "bool".to_owned(),
        Some("array") => "array".to_owned(),
        Some("object") => "object".to_owned(),
        _ if schema.get("$ref").is_some() => "object".to_owned(),
        _ => "value".to_owned(),
    }
}

/// `true` for `PascalCase` identifiers (`Account`, `WasReset`): starts uppercase ASCII,
/// then ASCII letters and digits only.
pub fn is_pascal_case(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase()) && chars.all(|c| c.is_ascii_alphanumeric())
}

fn push_enum_values(schema: &Value, names: &mut Vec<String>) {
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        names.extend(values.iter().filter_map(Value::as_str).map(str::to_owned));
    }
}

/// `true` if `code` matches `^[a-z][a-z0-9_]*\.[a-z][a-z0-9_]*$`.
pub fn is_valid_error_code(code: &str) -> bool {
    fn segment_ok(segment: &str) -> bool {
        let mut chars = segment.chars();
        chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    }
    match code.split_once('.') {
        Some((namespace, name)) => segment_ok(namespace) && segment_ok(name),
        None => false,
    }
}

/// Checks that a value survives `serialize -> deserialize -> serialize` unchanged, comparing
/// the typed values (catches `#[serde(skip)]` fields that would be lost on replay).
pub(crate) fn round_trip_typed<T>(value: &T) -> Result<(), String>
where
    T: Serialize + DeserializeOwned + PartialEq,
{
    let json = serde_json::to_value(value).map_err(|e| format!("serialize failed: {e}"))?;
    let back: T = serde_json::from_value(json).map_err(|e| format!("deserialize failed: {e}"))?;
    if &back == value {
        Ok(())
    } else {
        Err("value changed after a serde round trip (a `#[serde(skip)]` field?)".to_owned())
    }
}

/// Round trip for types without a JSON-visible `PartialEq` story (commands, state): the JSON
/// must be stable *and* the typed values must compare equal. Equality (not `Debug`) is used
/// so a `HashMap`/`HashSet` field does not fail when iteration order changes; it still
/// catches `#[serde(skip)]` fields, which vanish from the JSON on both sides.
pub(crate) fn round_trip_json<T>(value: &T) -> Result<(), String>
where
    T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_value(value).map_err(|e| format!("serialize failed: {e}"))?;
    let back: T =
        serde_json::from_value(json.clone()).map_err(|e| format!("deserialize failed: {e}"))?;
    let again = serde_json::to_value(&back).map_err(|e| format!("serialize failed: {e}"))?;
    if json != again {
        return Err("JSON changed after a serde round trip".to_owned());
    }
    if value != &back {
        return Err(
            "value changed after a serde round trip (a `#[serde(skip)]` field or a lossy custom serializer?)"
                .to_owned(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::{BTreeMap, HashMap};

    #[derive(Serialize)]
    #[serde(rename_all = "snake_case")]
    enum Shapes {
        Unit,
        Newtype(u32),
        Tuple(u32, String),
        Struct { a: u32 },
        // Keys JSON cannot hold: `to_value` fails, but the name is still read.
        BadKeys(HashMap<(u8, u8), u8>),
    }

    #[derive(Serialize)]
    struct Wrapper(Shapes);

    #[derive(Serialize)]
    struct OneField {
        only: u32,
    }

    #[test]
    fn variant_names_come_from_serde_without_the_payload() {
        let names: Vec<Option<String>> = [
            Shapes::Unit,
            Shapes::Newtype(1),
            Shapes::Tuple(1, "x".into()),
            Shapes::Struct { a: 1 },
            Shapes::BadKeys(HashMap::from([((1, 2), 3)])),
        ]
        .iter()
        .map(variant_name)
        .collect();
        let expected =
            ["unit", "newtype", "tuple", "struct", "bad_keys"].map(|n| Some(n.to_owned()));
        assert_eq!(names, expected);
        assert_eq!(
            variant_name(&Wrapper(Shapes::Unit)).as_deref(),
            Some("unit")
        );
    }

    #[test]
    fn values_that_are_not_variants_read_as_json() {
        assert_eq!(variant_name(&"Close").as_deref(), Some("Close"));
        assert_eq!(variant_name(&OneField { only: 1 }).as_deref(), Some("only"));
        assert_eq!(
            variant_name(&BTreeMap::from([("Open", 1)])).as_deref(),
            Some("Open")
        );
        assert_eq!(variant_name(&BTreeMap::from([("a", 1), ("b", 2)])), None);
        assert_eq!(variant_name(&7_u8), None);
        assert_eq!(variant_name(&()), None);
        assert_eq!(variant_name(&Some(Shapes::Unit)).as_deref(), Some("unit"));
        assert_eq!(variant_name_or_unknown(&[1, 2]), "<unnamed>");
    }

    #[test]
    fn variant_shapes_and_pascal_case() {
        let schema = json!({ "oneOf": [
            { "const": "Unit" },
            { "type": "object", "properties": { "Struct": { "type": "object", "properties": {} } }, "required": ["Struct"] },
            { "type": "object", "properties": { "Tuple": { "type": "string" } }, "required": ["Tuple"] }
        ]});
        assert_eq!(variant_shape(&schema, "Unit"), Some(VariantShape::Unit));
        assert_eq!(variant_shape(&schema, "Struct"), Some(VariantShape::Struct));
        assert_eq!(variant_shape(&schema, "Tuple"), Some(VariantShape::Tuple));
        assert_eq!(variant_shape(&schema, "Nope"), None);
        assert_eq!(command_struct_fields(&schema, "Struct").unwrap(), vec![]);
        let with_fields = json!({ "oneOf": [{
            "type": "object",
            "properties": { "Open": { "type": "object", "properties": {
                "owner": { "type": "string" },
                "limit": { "type": "integer" }
            }, "required": ["owner", "limit"] } },
            "required": ["Open"]
        }]});
        assert_eq!(
            command_struct_fields(&with_fields, "Open").unwrap(),
            vec![
                ("limit".to_owned(), "integer".to_owned()),
                ("owner".to_owned(), "String".to_owned()),
            ]
        );
        assert!(
            is_pascal_case("WasReset")
                && !is_pascal_case("was_reset")
                && !is_pascal_case("Acc.ount")
        );
    }

    #[test]
    fn error_code_pattern() {
        assert!(is_valid_error_code("account.not_open"));
        assert!(is_valid_error_code("triad.conflict"));
        assert!(!is_valid_error_code("NotOpen"));
        assert!(!is_valid_error_code("account."));
        assert!(!is_valid_error_code("account.Not_open"));
        assert!(!is_valid_error_code("a.b.c"));
    }

    #[test]
    fn schema_names_from_mixed_enum() {
        let schema = json!({"oneOf": [
            {"type": "string", "const": "Reset"},
            {"type": "object", "properties": {"Add": {"type": "object"}}, "required": ["Add"]}
        ]});
        assert_eq!(
            schema_variant_names(&schema),
            Some(vec!["Reset".into(), "Add".into()])
        );
    }

    #[test]
    fn schema_names_from_all_unit_enum() {
        let schema = json!({"type": "string", "enum": ["A", "B"]});
        assert_eq!(
            schema_variant_names(&schema),
            Some(vec!["A".into(), "B".into()])
        );
    }

    #[test]
    fn unsupported_shapes_return_none() {
        let internally_tagged = json!({"oneOf": [
            {"type": "object", "properties": {"type": {"const": "Add"}, "n": {"type": "integer"}},
             "required": ["type", "n"]}
        ]});
        assert_eq!(schema_variant_names(&internally_tagged), None);
    }
    #[test]
    fn hashmap_fields_round_trip_stably() {
        use std::collections::HashMap;
        #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        struct WithMap {
            m: HashMap<String, i32>,
        }
        let value = WithMap {
            m: [("a", 1), ("b", 2), ("c", 3)]
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        };
        for _ in 0..64 {
            round_trip_json(&value).expect("HashMap field must not flap");
        }
    }
}
