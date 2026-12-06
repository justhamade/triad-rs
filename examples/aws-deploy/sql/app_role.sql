-- DML-only role for bank-server. Run once, as the RDS master user, after the
-- database exists. Terraform does not apply this file. Tasks keep using the
-- master secret until DATABASE_PASSWORD is switched to this role's secret.
--
-- Replace the password out of band. Do not commit a real one.
-- CREATE ROLE has no IF NOT EXISTS on older PostgreSQL; run this once.

CREATE ROLE triad_app LOGIN PASSWORD 'replace-me';

GRANT CONNECT ON DATABASE triad TO triad_app;
GRANT USAGE ON SCHEMA public TO triad_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO triad_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO triad_app;

ALTER DEFAULT PRIVILEGES IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO triad_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
  GRANT USAGE, SELECT ON SEQUENCES TO triad_app;
