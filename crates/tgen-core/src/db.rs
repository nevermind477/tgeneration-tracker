use std::path::Path;

use rusqlite::Connection;

use crate::error::Result;
use crate::paths::Paths;

/// SQLite storage for accounts, courses, runs, deadlines and sync state.
///
/// Phase 0/1 only creates the schema. Sync logic lands in Phase 2.
pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(paths: &Paths) -> Result<Self> {
        paths.ensure_dirs()?;
        Self::open_path(&paths.database_file())
    }

    pub fn open_path(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        let database = Self { conn };
        database.migrate()?;
        Ok(database)
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn migrate(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS accounts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                profile TEXT NOT NULL UNIQUE,
                kind TEXT NOT NULL,
                login TEXT NOT NULL,
                display_name TEXT,
                created_at TEXT NOT NULL,
                last_login_at TEXT
            );

            CREATE TABLE IF NOT EXISTS courses (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS contests (
                id INTEGER PRIMARY KEY,
                course_id TEXT NOT NULL,
                name TEXT NOT NULL,
                lesson_date TEXT,
                topic TEXT,
                deadline_at TEXT,
                deadline_raw TEXT,
                pdf_url TEXT,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS problems (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                contest_id INTEGER NOT NULL,
                short TEXT NOT NULL,
                long TEXT NOT NULL,
                position INTEGER NOT NULL,
                max_score INTEGER,
                UNIQUE (contest_id, short)
            );

            CREATE TABLE IF NOT EXISTS runs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                account_id INTEGER NOT NULL,
                contest_id INTEGER NOT NULL,
                prob_id INTEGER NOT NULL,
                run_id INTEGER NOT NULL,
                submitted_at TEXT,
                status INTEGER NOT NULL,
                verdict TEXT NOT NULL,
                score INTEGER,
                passed_tests INTEGER,
                failed_test INTEGER,
                language TEXT,
                source_hash TEXT,
                fetched_at TEXT NOT NULL,
                UNIQUE (account_id, contest_id, run_id)
            );

            CREATE TABLE IF NOT EXISTS run_tests (
                run_row_id INTEGER NOT NULL,
                test_num INTEGER NOT NULL,
                status TEXT,
                time_ms INTEGER,
                memory_kb INTEGER,
                input TEXT,
                output TEXT,
                expected TEXT,
                checker_comment TEXT,
                PRIMARY KEY (run_row_id, test_num)
            );

            CREATE TABLE IF NOT EXISTS solved_tasks (
                account_id INTEGER NOT NULL,
                contest_id INTEGER NOT NULL,
                prob_id INTEGER NOT NULL,
                first_ac_at TEXT,
                best_score INTEGER,
                attempts INTEGER NOT NULL DEFAULT 0,
                is_baseline INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (account_id, contest_id, prob_id)
            );

            CREATE TABLE IF NOT EXISTS snapshots (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                account_id INTEGER NOT NULL,
                captured_at TEXT NOT NULL,
                place TEXT,
                score INTEGER,
                solved INTEGER,
                payload_json TEXT
            );

            CREATE TABLE IF NOT EXISTS standings_cache (
                cache_key TEXT PRIMARY KEY,
                course_id TEXT NOT NULL,
                filter_tag TEXT NOT NULL,
                fetched_at TEXT NOT NULL,
                etag TEXT,
                payload_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS course_cache (
                course_id TEXT PRIMARY KEY,
                fetched_at TEXT NOT NULL,
                etag TEXT,
                html TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS deadlines (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                contest_id INTEGER NOT NULL,
                title TEXT NOT NULL,
                due_at TEXT,
                due_raw TEXT,
                source TEXT NOT NULL,
                notified_24h INTEGER NOT NULL DEFAULT 0,
                notified_3h INTEGER NOT NULL DEFAULT 0,
                notified_0h INTEGER NOT NULL DEFAULT 0,
                UNIQUE (contest_id, due_at)
            );

            CREATE TABLE IF NOT EXISTS sync_state (
                account_id INTEGER,
                resource TEXT NOT NULL,
                cursor TEXT,
                last_sync_at TEXT,
                last_error TEXT,
                PRIMARY KEY (account_id, resource)
            );

            CREATE INDEX IF NOT EXISTS idx_runs_account_contest_time
                ON runs (account_id, contest_id, submitted_at);
            CREATE INDEX IF NOT EXISTS idx_runs_account_status
                ON runs (account_id, status);
            CREATE INDEX IF NOT EXISTS idx_deadlines_due
                ON deadlines (due_at);
            CREATE INDEX IF NOT EXISTS idx_solved_first_ac
                ON solved_tasks (account_id, first_ac_at);

            INSERT OR IGNORE INTO meta (key, value) VALUES ('schema_version', '1');
            "#,
        )?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<String> {
        let value = self.conn.query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get::<_, String>(0),
        )?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_schema() {
        let dir = std::env::temp_dir().join(format!("tgen-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("test.db");
        let db = Database::open_path(&path).expect("db");
        assert_eq!(db.schema_version().expect("version"), "1");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
