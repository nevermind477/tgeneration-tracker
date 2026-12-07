use std::collections::HashSet;
use std::path::Path;

use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::models::{RunInfo, status_label};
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
                submitted_date TEXT,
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
        // Additive migrations for databases created before Phase 2.
        self.ensure_column("runs", "submitted_date", "TEXT")?;
        Ok(())
    }

    fn ensure_column(&self, table: &str, column: &str, definition: &str) -> Result<()> {
        let mut statement = self.conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let columns = statement.query_map([], |row| row.get::<_, String>(1))?;
        for existing in columns {
            if existing? == column {
                return Ok(());
            }
        }
        self.conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
            [],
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

    /// Create or update a local account profile and return its id.
    pub fn ensure_account(
        &self,
        profile: &str,
        kind: &str,
        login: &str,
        display_name: Option<&str>,
    ) -> Result<i64> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            r#"
            INSERT INTO accounts (profile, kind, login, display_name, created_at, last_login_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?5)
            ON CONFLICT(profile) DO UPDATE SET
                kind = excluded.kind,
                login = excluded.login,
                display_name = COALESCE(excluded.display_name, accounts.display_name),
                last_login_at = excluded.last_login_at
            "#,
            params![profile, kind, login, display_name, now],
        )?;
        let id = self.conn.query_row(
            "SELECT id FROM accounts WHERE profile = ?1",
            [profile],
            |row| row.get::<_, i64>(0),
        )?;
        Ok(id)
    }

    /// Upsert one contest's runs and refresh solved_tasks for that contest.
    ///
    /// Returns the number of runs processed.
    pub fn upsert_runs(&self, account_id: i64, contest_id: i64, runs: &[RunInfo]) -> Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        let fetched_at = Utc::now().to_rfc3339();
        for run in runs {
            let submitted = Utc.timestamp_opt(run.run_time, 0).single();
            let submitted_at = submitted
                .map(|value| value.to_rfc3339())
                .unwrap_or_default();
            let submitted_date = submitted
                .map(|value| value.with_timezone(&Local).date_naive().to_string())
                .unwrap_or_default();
            tx.execute(
                r#"
                INSERT INTO runs (
                    account_id, contest_id, prob_id, run_id, submitted_at, submitted_date,
                    status, verdict, score, passed_tests, failed_test, fetched_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                ON CONFLICT(account_id, contest_id, run_id) DO UPDATE SET
                    submitted_at = excluded.submitted_at,
                    submitted_date = excluded.submitted_date,
                    status = excluded.status,
                    verdict = excluded.verdict,
                    score = excluded.score,
                    passed_tests = excluded.passed_tests,
                    failed_test = excluded.failed_test,
                    fetched_at = excluded.fetched_at
                "#,
                params![
                    account_id,
                    contest_id,
                    run.prob_id,
                    run.run_id,
                    submitted_at,
                    submitted_date,
                    run.status,
                    status_label(run.status),
                    run.score,
                    run.passed_tests,
                    run.failed_test,
                    fetched_at,
                ],
            )?;
        }

        tx.execute(
            r#"
            INSERT INTO solved_tasks (
                account_id, contest_id, prob_id, first_ac_at, best_score, attempts, is_baseline
            )
            SELECT
                account_id,
                contest_id,
                prob_id,
                MIN(CASE WHEN verdict IN ('OK', 'Accepted') THEN submitted_at END),
                MAX(COALESCE(score, 0)),
                COUNT(*),
                0
            FROM runs
            WHERE account_id = ?1 AND contest_id = ?2
            GROUP BY account_id, contest_id, prob_id
            ON CONFLICT(account_id, contest_id, prob_id) DO UPDATE SET
                first_ac_at = COALESCE(excluded.first_ac_at, solved_tasks.first_ac_at),
                best_score = MAX(COALESCE(solved_tasks.best_score, 0), COALESCE(excluded.best_score, 0)),
                attempts = excluded.attempts,
                is_baseline = 0
            "#,
            params![account_id, contest_id],
        )?;

        tx.commit()?;
        Ok(runs.len())
    }

    /// Daily accepted activity (unique task per day) for the heatmap.
    pub fn daily_activity(&self, account_id: i64, days: u32) -> Result<Vec<DailyActivity>> {
        let since =
            (Local::now().date_naive() - chrono::Duration::days(i64::from(days))).to_string();
        let mut statement = self.conn.prepare(
            r#"
            SELECT
                COALESCE(submitted_date, substr(submitted_at, 1, 10)) AS day,
                COUNT(DISTINCT contest_id || ':' || prob_id) AS solved,
                COUNT(*) AS attempts,
                COALESCE(SUM(score), 0) AS score
            FROM runs
            WHERE account_id = ?1
              AND COALESCE(submitted_date, substr(submitted_at, 1, 10)) >= ?2
              AND verdict IN ('OK', 'Accepted')
            GROUP BY day
            ORDER BY day
            "#,
        )?;
        let rows = statement.query_map(params![account_id, since], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;

        let mut activity = Vec::new();
        for row in rows {
            let (day, solved, attempts, score) = row?;
            if let Ok(date) = NaiveDate::parse_from_str(&day, "%Y-%m-%d") {
                activity.push(DailyActivity {
                    date,
                    solved,
                    attempts,
                    score,
                });
            }
        }
        Ok(activity)
    }

    /// Current/max consecutive active days based on `solved_tasks.first_ac_at`.
    pub fn streak(&self, account_id: i64, today: NaiveDate) -> Result<StreakSummary> {
        let total_solved = self.conn.query_row(
            "SELECT COUNT(*) FROM solved_tasks WHERE account_id = ?1 AND first_ac_at IS NOT NULL",
            [account_id],
            |row| row.get::<_, i64>(0),
        )?;
        let mut statement = self.conn.prepare(
            r#"
            SELECT DISTINCT first_ac_at
            FROM solved_tasks
            WHERE account_id = ?1 AND first_ac_at IS NOT NULL
            ORDER BY 1
            "#,
        )?;
        let rows = statement.query_map([account_id], |row| row.get::<_, String>(0))?;
        let mut unique_dates = std::collections::BTreeSet::new();
        for row in rows {
            let raw = row?;
            let date = DateTime::parse_from_rfc3339(&raw)
                .ok()
                .map(|value| value.with_timezone(&Local).date_naive())
                .or_else(|| NaiveDate::parse_from_str(&raw, "%Y-%m-%d").ok());
            if let Some(date) = date {
                unique_dates.insert(date);
            }
        }
        let dates: Vec<NaiveDate> = unique_dates.into_iter().collect();

        let active: HashSet<NaiveDate> = dates.iter().copied().collect();
        let yesterday = today - chrono::Duration::days(1);
        let mut current = 0i64;
        let mut cursor = if active.contains(&today) {
            today
        } else if active.contains(&yesterday) {
            yesterday
        } else {
            today
        };
        if active.contains(&cursor) {
            while active.contains(&cursor) {
                current += 1;
                cursor -= chrono::Duration::days(1);
            }
        }

        let mut max = 0i64;
        let mut run = 0i64;
        let mut previous: Option<NaiveDate> = None;
        for date in &dates {
            run = match previous {
                Some(prev) if *date == prev + chrono::Duration::days(1) => run + 1,
                _ => 1,
            };
            max = max.max(run);
            previous = Some(*date);
        }

        Ok(StreakSummary {
            current,
            max,
            active_days: dates.len() as i64,
            total_solved,
            last_active: dates.last().copied(),
        })
    }

    pub fn run_count(&self, account_id: i64) -> Result<i64> {
        let count = self.conn.query_row(
            "SELECT COUNT(*) FROM runs WHERE account_id = ?1",
            [account_id],
            |row| row.get(0),
        )?;
        Ok(count)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DailyActivity {
    pub date: NaiveDate,
    pub solved: i64,
    pub attempts: i64,
    pub score: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StreakSummary {
    pub current: i64,
    pub max: i64,
    pub active_days: i64,
    pub total_solved: i64,
    pub last_active: Option<NaiveDate>,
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

    #[test]
    fn upserts_runs_and_computes_streak() {
        use chrono::TimeZone;

        let dir = std::env::temp_dir().join(format!(
            "tgen-db-runs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("test.db");
        let db = Database::open_path(&path).expect("db");
        let account = db
            .ensure_account("test", "ejudge", "1", Some("Test User"))
            .expect("account");

        let day = |day: u32| {
            Utc.with_ymd_and_hms(2026, 12, day, 12, 0, 0)
                .single()
                .expect("date")
                .timestamp()
        };
        let runs = vec![
            RunInfo {
                run_id: 1,
                prob_id: 1,
                run_time: day(1),
                status: 8,
                failed_test: None,
                passed_tests: Some(10),
                score: Some(100),
            },
            RunInfo {
                run_id: 2,
                prob_id: 2,
                run_time: day(2),
                status: 0,
                failed_test: None,
                passed_tests: Some(10),
                score: Some(100),
            },
            RunInfo {
                run_id: 3,
                prob_id: 3,
                run_time: day(3),
                status: 5,
                failed_test: Some(2),
                passed_tests: Some(1),
                score: Some(10),
            },
        ];

        assert_eq!(db.upsert_runs(account, 25010, &runs).expect("runs"), 3);
        assert_eq!(db.run_count(account).expect("count"), 3);
        let streak = db
            .streak(
                account,
                NaiveDate::from_ymd_opt(2026, 12, 3).expect("today"),
            )
            .expect("streak");
        assert_eq!(streak.current, 2);
        assert_eq!(streak.max, 2);
        assert_eq!(streak.active_days, 2);
        assert_eq!(streak.total_solved, 2);
        let activity = db.daily_activity(account, 30).expect("activity");
        assert_eq!(activity.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
