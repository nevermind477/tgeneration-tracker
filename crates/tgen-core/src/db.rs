use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::algocourses::Deadline;
use crate::error::{Error, Result};
use crate::models::{RunInfo, StandingsPayload, status_label};
use crate::paths::Paths;
use crate::stats::standings_prob_id;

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

    fn meta_get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get::<_, String>(0)
            })
            .optional()?)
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
                course_id TEXT,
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
        self.ensure_column("deadlines", "course_id", "TEXT")?;
        self.backfill_submitted_dates()?;
        self.conn.execute(
            "UPDATE meta SET value = '2' WHERE key = 'schema_version' AND CAST(value AS INTEGER) < 2",
            [],
        )?;
        self.ensure_column(
            "solved_tasks",
            "source",
            "TEXT NOT NULL DEFAULT 'standings'",
        )?;
        self.conn.execute(
            r#"UPDATE solved_tasks SET source = 'v1'
               WHERE is_baseline = 1 OR EXISTS (
                   SELECT 1 FROM runs
                   WHERE runs.account_id = solved_tasks.account_id
                     AND runs.contest_id = solved_tasks.contest_id
                     AND runs.prob_id = solved_tasks.prob_id
                     AND runs.run_id < 0
               )"#,
            [],
        )?;
        self.conn.execute(
            r#"UPDATE solved_tasks SET source = 'ejudge'
               WHERE EXISTS (
                   SELECT 1 FROM runs
                   WHERE runs.account_id = solved_tasks.account_id
                     AND runs.contest_id = solved_tasks.contest_id
                     AND runs.prob_id = solved_tasks.prob_id
                     AND runs.run_id > 0
               )"#,
            [],
        )?;
        self.conn.execute(
            "UPDATE meta SET value = '3' WHERE key = 'schema_version' AND CAST(value AS INTEGER) < 3",
            [],
        )?;
        Ok(())
    }

    fn backfill_submitted_dates(&self) -> Result<()> {
        let mut statement = self.conn.prepare(
            "SELECT id, submitted_at FROM runs \
             WHERE submitted_date IS NULL AND submitted_at IS NOT NULL AND submitted_at <> ''",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut updates = Vec::new();
        for row in rows {
            let (id, raw) = row?;
            if let Ok(value) = DateTime::parse_from_rfc3339(&raw) {
                updates.push((id, value.with_timezone(&Local).date_naive().to_string()));
            }
        }
        drop(statement);
        if updates.is_empty() {
            return Ok(());
        }
        let tx = self.conn.unchecked_transaction()?;
        for (id, date) in updates {
            tx.execute(
                "UPDATE runs SET submitted_date = ?1 WHERE id = ?2",
                params![date, id],
            )?;
        }
        tx.commit()?;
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
        match self.conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
            [],
        ) {
            Ok(_) => Ok(()),
            Err(rusqlite::Error::SqliteFailure(_, Some(message)))
                if message.contains("duplicate column name") =>
            {
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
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
        let has_accepted = runs.iter().any(|run| run.status == 0 || run.status == 8);
        if has_accepted {
            // Ejudge is authoritative for this contest. Drop guessed standings/v1
            // dates so the same problem is not counted twice with synthetic ids.
            tx.execute(
                "DELETE FROM solved_tasks WHERE account_id = ?1 AND contest_id = ?2 AND source <> 'ejudge'",
                params![account_id, contest_id],
            )?;
        }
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
                account_id, contest_id, prob_id, first_ac_at, best_score, attempts, is_baseline, source
            )
            SELECT
                account_id,
                contest_id,
                prob_id,
                MIN(CASE WHEN verdict IN ('OK', 'Accepted') THEN submitted_at END),
                MAX(COALESCE(score, 0)),
                COUNT(*),
                0,
                'ejudge'
            FROM runs
            WHERE account_id = ?1 AND contest_id = ?2
            GROUP BY account_id, contest_id, prob_id
            ON CONFLICT(account_id, contest_id, prob_id) DO UPDATE SET
                first_ac_at = COALESCE(excluded.first_ac_at, solved_tasks.first_ac_at),
                best_score = MAX(COALESCE(solved_tasks.best_score, 0), COALESCE(excluded.best_score, 0)),
                attempts = excluded.attempts,
                is_baseline = 0,
                source = 'ejudge'
            "#,
            params![account_id, contest_id],
        )?;

        tx.commit()?;
        Ok(runs.len())
    }

    /// Daily solved activity for the heatmap.
    ///
    /// Solved counts come from `solved_tasks.first_ac_at`, so both v1 history and
    /// standings observations are included. Attempts and unsolved-day activity come
    /// from ejudge runs when available.
    pub fn daily_activity(&self, account_id: i64, days: u32) -> Result<Vec<DailyActivity>> {
        let since =
            Local::now().date_naive() - chrono::Duration::days(i64::from(days.saturating_sub(1)));
        let mut by_day: BTreeMap<NaiveDate, (i64, i64, i64, i64)> = BTreeMap::new();

        {
            let mut statement = self.conn.prepare(
                r#"
                SELECT first_ac_at, COALESCE(best_score, 0)
                FROM solved_tasks
                WHERE account_id = ?1 AND first_ac_at IS NOT NULL
                "#,
            )?;
            let rows = statement.query_map([account_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?;
            for row in rows {
                let (raw, score) = row?;
                let date = DateTime::parse_from_rfc3339(&raw)
                    .ok()
                    .map(|value| value.with_timezone(&Local).date_naive())
                    .or_else(|| NaiveDate::parse_from_str(&raw, "%Y-%m-%d").ok());
                if let Some(date) = date
                    && date >= since
                {
                    let entry = by_day.entry(date).or_default();
                    entry.0 += 1;
                    entry.2 += score;
                }
            }
        }

        {
            let mut statement = self.conn.prepare(
                r#"
                SELECT
                    COALESCE(submitted_date, substr(submitted_at, 1, 10)) AS day,
                    COUNT(*) AS attempts,
                    COALESCE(SUM(score), 0) AS score
                FROM runs
                WHERE account_id = ?1
                  AND COALESCE(submitted_date, substr(submitted_at, 1, 10)) >= ?2
                GROUP BY day
                "#,
            )?;
            let since_str = since.to_string();
            let rows = statement.query_map(params![account_id, since_str], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })?;
            for row in rows {
                let (day, attempts, score) = row?;
                if let Ok(date) = NaiveDate::parse_from_str(&day, "%Y-%m-%d") {
                    let entry = by_day.entry(date).or_default();
                    entry.1 += attempts;
                    entry.3 += score;
                }
            }
        }

        Ok(by_day
            .into_iter()
            .map(
                |(date, (solved, attempts, solved_score, run_score))| DailyActivity {
                    date,
                    solved,
                    attempts: attempts.max(solved),
                    score: if solved > 0 { solved_score } else { run_score },
                },
            )
            .collect())
    }

    /// Current/max consecutive active days based on `solved_tasks.first_ac_at`.
    pub fn streak(&self, account_id: i64, today: NaiveDate) -> Result<StreakSummary> {
        let total_solved = self.conn.query_row(
            "SELECT COUNT(*) FROM solved_tasks
             WHERE account_id = ?1 AND (first_ac_at IS NOT NULL OR is_baseline = 1)",
            [account_id],
            |row| row.get::<_, i64>(0),
        )?;
        let tracked_solved = self.conn.query_row(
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
            tracked_solved,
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

    pub fn solved_count_for_contest(&self, account_id: i64, contest_id: i64) -> Result<i64> {
        let count = self.conn.query_row(
            "SELECT COUNT(*) FROM solved_tasks
             WHERE account_id = ?1 AND contest_id = ?2
               AND (first_ac_at IS NOT NULL OR is_baseline = 1)",
            params![account_id, contest_id],
            |row| row.get(0),
        )?;
        Ok(count)
    }

    pub fn last_sync_error(&self, account_id: i64, resource: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT last_error FROM sync_state WHERE account_id = ?1 AND resource = ?2",
                params![account_id, resource],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten())
    }

    pub fn set_sync_error(
        &self,
        account_id: i64,
        resource: &str,
        error: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            r#"INSERT INTO sync_state (account_id, resource, last_sync_at, last_error)
               VALUES (?1, ?2, ?3, ?4)
               ON CONFLICT(account_id, resource) DO UPDATE SET
                   last_sync_at = excluded.last_sync_at,
                   last_error = excluded.last_error"#,
            params![account_id, resource, now, error],
        )?;
        Ok(())
    }

    pub fn record_snapshot(
        &self,
        account_id: i64,
        place: &str,
        score: i64,
        solved: i64,
        payload: &StandingsPayload,
    ) -> Result<Option<(String, i64)>> {
        let previous = self
            .conn
            .query_row(
                "SELECT place, score FROM snapshots WHERE account_id = ?1 ORDER BY id DESC LIMIT 1",
                [account_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()?;
        let now = Utc::now().to_rfc3339();
        let payload_json = serde_json::to_string(payload)?;
        self.conn.execute(
            r#"INSERT INTO snapshots (account_id, captured_at, place, score, solved, payload_json)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
            params![account_id, now, place, score, solved, payload_json],
        )?;
        Ok(previous)
    }

    /// Deadlines due within `horizon_hours`, with notification flags.
    pub fn pending_notifications(&self, horizon_hours: i64) -> Result<Vec<DeadlineNotice>> {
        let now = Utc::now().to_rfc3339();
        let horizon = (Utc::now() + chrono::Duration::hours(horizon_hours)).to_rfc3339();
        let mut statement = self.conn.prepare(
            r#"
            SELECT contest_id, title, due_at, due_raw,
                   notified_24h, notified_3h, notified_0h
            FROM deadlines
            WHERE due_at IS NOT NULL AND due_at >= ?1 AND due_at <= ?2
            ORDER BY due_at ASC
            "#,
        )?;
        let rows = statement.query_map(params![now, horizon], |row| {
            Ok(DeadlineNotice {
                contest_id: row.get(0)?,
                title: row.get(1)?,
                due_at: row.get(2)?,
                due_raw: row.get(3)?,
                notified_24h: row.get::<_, i64>(4)? != 0,
                notified_3h: row.get::<_, i64>(5)? != 0,
                notified_0h: row.get::<_, i64>(6)? != 0,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    pub fn mark_deadline_notified(&self, contest_id: i64, due_at: &str, level: &str) -> Result<()> {
        let column = match level {
            "24h" => "notified_24h",
            "3h" => "notified_3h",
            "0h" => "notified_0h",
            _ => return Err(Error::Config(format!("unknown notification level {level}"))),
        };
        self.conn.execute(
            &format!("UPDATE deadlines SET {column} = 1 WHERE contest_id = ?1 AND due_at = ?2"),
            params![contest_id, due_at],
        )?;
        Ok(())
    }

    pub fn save_standings_cache(
        &self,
        course: &str,
        filter: &str,
        payload: &StandingsPayload,
    ) -> Result<()> {
        let cache_key = format!("{course}:{filter}");
        let now = Utc::now().to_rfc3339();
        let json = serde_json::to_string(payload)?;
        self.conn.execute(
            r#"
            INSERT INTO standings_cache (cache_key, course_id, filter_tag, fetched_at, payload_json)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(cache_key) DO UPDATE SET
                fetched_at = excluded.fetched_at,
                payload_json = excluded.payload_json
            "#,
            params![cache_key, course, filter, now, json],
        )?;
        Ok(())
    }

    pub fn load_standings_cache(
        &self,
        course: &str,
        filter: &str,
    ) -> Result<Option<StandingsPayload>> {
        let cache_key = format!("{course}:{filter}");
        let row = self
            .conn
            .query_row(
                "SELECT payload_json FROM standings_cache WHERE cache_key = ?1",
                [cache_key],
                |row| row.get::<_, SqlValue>(0),
            )
            .optional()?;
        match row {
            Some(SqlValue::Text(json)) => Ok(Some(serde_json::from_str(&json)?)),
            Some(SqlValue::Blob(bytes)) => {
                let json = String::from_utf8(bytes)
                    .map_err(|error| Error::Parse(format!("cache is not UTF-8: {error}")))?;
                Ok(Some(serde_json::from_str(&json)?))
            }
            Some(_) => Err(Error::Parse("standings cache has invalid type".to_string())),
            None => Ok(None),
        }
    }

    pub fn standings_cache_fetched_at(&self, course: &str, filter: &str) -> Result<Option<String>> {
        let cache_key = format!("{course}:{filter}");
        Ok(self
            .conn
            .query_row(
                "SELECT fetched_at FROM standings_cache WHERE cache_key = ?1",
                [cache_key],
                |row| row.get::<_, String>(0),
            )
            .optional()?)
    }

    pub fn save_deadlines(&self, course: &str, deadlines: &[Deadline]) -> Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        // SQLite UNIQUE treats NULLs as distinct, so delete stale rows with no
        // parsed date before re-inserting them.
        tx.execute(
            "DELETE FROM deadlines WHERE course_id = ?1 AND due_at IS NULL",
            [course],
        )?;
        let mut saved = 0usize;
        for deadline in deadlines {
            let Ok(contest_id) = deadline.contest_id.parse::<i64>() else {
                continue;
            };
            if contest_id <= 0 || deadline.title.trim().is_empty() {
                continue;
            }
            let due_at = deadline.due_at.map(|value| value.to_rfc3339());
            tx.execute(
                r#"
                INSERT INTO deadlines (course_id, contest_id, title, due_at, due_raw, source)
                VALUES (?1, ?2, ?3, ?4, ?5, 'algocourses')
                ON CONFLICT(contest_id, due_at) DO UPDATE SET
                    course_id = excluded.course_id,
                    title = excluded.title,
                    due_raw = excluded.due_raw,
                    source = excluded.source
                "#,
                params![
                    course,
                    contest_id,
                    &deadline.title,
                    due_at,
                    &deadline.due_raw,
                ],
            )?;
            saved += 1;
        }
        tx.commit()?;
        Ok(saved)
    }

    pub fn upcoming_deadlines(&self, days: u32) -> Result<Vec<DeadlineRow>> {
        let now = Utc::now().to_rfc3339();
        let horizon = (Utc::now() + chrono::Duration::days(i64::from(days))).to_rfc3339();
        let mut statement = self.conn.prepare(
            r#"
            SELECT contest_id, title, due_at, due_raw
            FROM deadlines
            WHERE due_at IS NOT NULL AND due_at >= ?1 AND due_at <= ?2
            ORDER BY due_at ASC
            "#,
        )?;
        let rows = statement.query_map(params![now, horizon], |row| {
            Ok(DeadlineRow {
                contest_id: row.get(0)?,
                title: row.get(1)?,
                due_at: row.get(2)?,
                due_raw: row.get(3)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    pub fn solved_on_day(&self, account_id: i64, day: NaiveDate) -> Result<Vec<SolvedOnDay>> {
        let mut statement = self.conn.prepare(
            r#"
            SELECT contest_id, prob_id, first_ac_at, best_score, attempts, source
            FROM solved_tasks
            WHERE account_id = ?1 AND first_ac_at IS NOT NULL
            "#,
        )?;
        let rows = statement.query_map([account_id], |row| {
            Ok(SolvedOnDay {
                contest_id: row.get(0)?,
                prob_id: row.get(1)?,
                first_ac_at: row.get(2)?,
                best_score: row.get(3)?,
                attempts: row.get(4)?,
                source: row.get(5)?,
            })
        })?;
        let mut result = Vec::new();
        for row in rows {
            let item = row?;
            let date = DateTime::parse_from_rfc3339(&item.first_ac_at)
                .ok()
                .map(|value| value.with_timezone(&Local).date_naive())
                .or_else(|| NaiveDate::parse_from_str(&item.first_ac_at, "%Y-%m-%d").ok());
            if date == Some(day) {
                result.push(item);
            }
        }
        Ok(result)
    }

    pub fn recent_runs(&self, account_id: i64, limit: u32) -> Result<Vec<RunRow>> {
        let mut statement = self.conn.prepare(
            r#"
            SELECT run_id, contest_id, prob_id, submitted_at, verdict, score
            FROM runs
            WHERE account_id = ?1 AND run_id > 0
            ORDER BY submitted_at DESC
            LIMIT ?2
            "#,
        )?;
        let rows = statement.query_map(params![account_id, limit], |row| {
            Ok(RunRow {
                run_id: row.get(0)?,
                contest_id: row.get(1)?,
                prob_id: row.get(2)?,
                submitted_at: row.get(3)?,
                verdict: row.get(4)?,
                score: row.get(5)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    /// Observe a fresh public standings payload and remember newly solved tasks.
    ///
    /// The first observation for an account is treated as a baseline: currently
    /// solved tasks get no invented date. Later observations stamp newly solved
    /// tasks with the observation time so streak/heatmap work even without
    /// ejudge run access. Returns the number of newly dated solves.
    pub fn observe_standings(
        &self,
        account_id: i64,
        payload: &StandingsPayload,
        student_name: &str,
        now: DateTime<Local>,
    ) -> Result<Vec<String>> {
        let Some(student) = payload.find_student(student_name) else {
            return Ok(Vec::new());
        };
        let history_key = format!("history_start:{account_id}");
        let first_observation = self.meta_get(&history_key)?.is_none();
        let today = now.date_naive().to_string();
        let now_iso = now.to_rfc3339();
        let tx = self.conn.unchecked_transaction()?;
        if first_observation {
            tx.execute(
                "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, ?2)",
                params![history_key, today],
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO meta (key, value) VALUES ('history_start_date', ?1)",
                params![today],
            )?;
        }

        let mut newly_solved = Vec::new();
        for (contest_index, contest) in payload.contests.iter().enumerate() {
            let Some(per_contest) = student.per_contests.get(contest_index) else {
                continue;
            };
            for (problem_index, problem) in contest.problems.iter().enumerate() {
                let task_score = per_contest.tasks.get(problem_index).copied().unwrap_or(0);
                let upsolving_score = per_contest
                    .upsolving
                    .get(problem_index)
                    .copied()
                    .unwrap_or(0);
                let score = task_score.max(upsolving_score);
                if score <= 0 {
                    continue;
                }
                let prob_id = standings_prob_id(contest.contest_id, &problem.short);
                let existing = tx
                    .query_row(
                        "SELECT first_ac_at, best_score, is_baseline
                         FROM solved_tasks
                         WHERE account_id = ?1 AND contest_id = ?2 AND prob_id = ?3",
                        params![account_id, contest.contest_id, prob_id],
                        |row| {
                            Ok((
                                row.get::<_, Option<String>>(0)?,
                                row.get::<_, Option<i64>>(1)?,
                                row.get::<_, i64>(2)?,
                            ))
                        },
                    )
                    .optional()?;
                match existing {
                    None => {
                        let (first_ac_at, is_baseline) = if first_observation {
                            (None, 1)
                        } else {
                            newly_solved.push(format!(
                                "{}: {}. {}",
                                contest.name, problem.short, problem.long
                            ));
                            (Some(now_iso.as_str()), 0)
                        };
                        tx.execute(
                            "INSERT INTO solved_tasks (
                                account_id, contest_id, prob_id, first_ac_at, best_score,
                                attempts, is_baseline, source
                             ) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, 'standings')",
                            params![
                                account_id,
                                contest.contest_id,
                                prob_id,
                                first_ac_at,
                                score,
                                is_baseline,
                            ],
                        )?;
                    }
                    Some((first_ac_at, best_score, is_baseline)) => {
                        let mut tracked_first = first_ac_at;
                        if !first_observation && tracked_first.is_none() && is_baseline == 0 {
                            tracked_first = Some(now_iso.clone());
                            newly_solved.push(format!(
                                "{}: {}. {}",
                                contest.name, problem.short, problem.long
                            ));
                        }
                        let baseline = i64::from(tracked_first.is_none());
                        let best = best_score.unwrap_or(0).max(score);
                        tx.execute(
                            "UPDATE solved_tasks
                             SET first_ac_at = ?1, best_score = ?2,
                                 attempts = MAX(attempts, 1), is_baseline = ?3
                             WHERE account_id = ?4 AND contest_id = ?5 AND prob_id = ?6",
                            params![
                                tracked_first,
                                best,
                                baseline,
                                account_id,
                                contest.contest_id,
                                prob_id,
                            ],
                        )?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(newly_solved)
    }

    /// Import solved tasks from a v1 `tracker.db`.
    ///
    /// Dated tasks keep their real `solved_at` when present (or noon local as a
    /// fallback) and get a synthetic accepted run. Undated baseline tasks are
    /// imported into `solved_tasks` with `first_ac_at = NULL`, so totals match v1
    /// without inventing activity days.
    pub fn import_v1_solved_tasks(&self, account_id: i64, v1_db: &Path) -> Result<usize> {
        let source =
            Connection::open_with_flags(v1_db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let history_start: Option<String> = source
            .query_row(
                "SELECT value FROM meta WHERE key = 'history_start_date'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        let rows = {
            let mut statement = source.prepare(
                "SELECT contest_id, task_id, task_short, task_name, score,
                        solved_date, solved_at, is_baseline
                 FROM solved_tasks",
            )?;
            let mapped = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, i64>(7)?,
                ))
            })?;
            mapped.collect::<std::result::Result<Vec<_>, _>>()?
        };
        let fetched_at = Utc::now().to_rfc3339();
        let tx = self.conn.unchecked_transaction()?;
        let mut imported = 0usize;
        let mut earliest_date: Option<String> = None;
        for (contest_id, task_id, short, name, score, solved_date, solved_at, is_baseline) in rows {
            let date = solved_date
                .as_deref()
                .filter(|value| value.len() >= 10)
                .map(|value| value[..10].to_string());
            let dated = is_baseline == 0 && date.is_some();
            let submitted_at = if dated {
                solved_at
                    .clone()
                    .filter(|value| !value.is_empty())
                    .or_else(|| date.as_ref().map(|value| format!("{value}T12:00:00+03:00")))
            } else {
                None
            };
            let submitted_date = if dated {
                date.clone().or_else(|| {
                    submitted_at
                        .as_deref()
                        .and_then(|value| value.get(..10))
                        .map(str::to_string)
                })
            } else {
                None
            };
            let prob_id = standings_prob_id(contest_id, &short);
            let run_id = -(stable_id(&format!("v1:{contest_id}:{task_id}")) % 1_000_000_000) - 1;
            if let (Some(submitted_at), Some(submitted_date)) = (&submitted_at, &submitted_date) {
                tx.execute(
                    r#"
                    INSERT INTO runs (
                        account_id, contest_id, prob_id, run_id, submitted_at, submitted_date,
                        status, verdict, score, fetched_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 8, 'Accepted', ?7, ?8)
                    ON CONFLICT(account_id, contest_id, run_id) DO UPDATE SET
                        prob_id = excluded.prob_id,
                        submitted_at = excluded.submitted_at,
                        submitted_date = excluded.submitted_date,
                        status = excluded.status,
                        verdict = excluded.verdict,
                        score = excluded.score,
                        fetched_at = excluded.fetched_at
                    "#,
                    params![
                        account_id,
                        contest_id,
                        prob_id,
                        run_id,
                        submitted_at,
                        submitted_date,
                        score,
                        fetched_at,
                    ],
                )?;
                if earliest_date
                    .as_ref()
                    .is_none_or(|current| submitted_date < current)
                {
                    earliest_date = Some(submitted_date.clone());
                }
            }
            tx.execute(
                r#"
                INSERT INTO solved_tasks (
                    account_id, contest_id, prob_id, first_ac_at, best_score, attempts, is_baseline, source
                ) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, 'v1')
                ON CONFLICT(account_id, contest_id, prob_id) DO UPDATE SET
                    first_ac_at = COALESCE(excluded.first_ac_at, solved_tasks.first_ac_at),
                    best_score = MAX(COALESCE(solved_tasks.best_score, 0), COALESCE(excluded.best_score, 0)),
                    attempts = MAX(solved_tasks.attempts, excluded.attempts),
                    is_baseline = CASE
                        WHEN excluded.first_ac_at IS NOT NULL OR solved_tasks.first_ac_at IS NOT NULL THEN 0
                        ELSE 1
                    END,
                    source = CASE WHEN solved_tasks.source = 'ejudge' THEN 'ejudge' ELSE 'v1' END
                "#,
                params![
                    account_id,
                    contest_id,
                    prob_id,
                    submitted_at.as_deref(),
                    score,
                    if dated { 0 } else { 1 },
                ],
            )?;
            let title = if name.is_empty() {
                short
            } else {
                format!("{short}. {name}")
            };
            tracing::debug!(contest_id, title, dated, "imported v1 solved task");
            imported += 1;
        }
        if let Some(start) = history_start.or(earliest_date) {
            tx.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![format!("history_start:{account_id}"), start],
            )?;
            tx.execute(
                "INSERT INTO meta (key, value) VALUES ('history_start_date', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![start],
            )?;
        }
        tx.commit()?;
        Ok(imported)
    }
}

fn stable_id(value: &str) -> i64 {
    let mut hash = 14_695_981_039_346_656_037u64;
    for byte in value.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    (hash & 0x7fff_ffff_ffff_ffff) as i64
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
    /// All solved tasks known locally, including undated baseline tasks.
    pub total_solved: i64,
    /// Solved tasks that have a trustworthy date/time and feed the heatmap.
    pub tracked_solved: i64,
    pub last_active: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SolvedOnDay {
    pub contest_id: i64,
    pub prob_id: i64,
    pub first_ac_at: String,
    pub best_score: Option<i64>,
    pub attempts: i64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeadlineNotice {
    pub contest_id: i64,
    pub title: String,
    pub due_at: String,
    pub due_raw: String,
    pub notified_24h: bool,
    pub notified_3h: bool,
    pub notified_0h: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeadlineRow {
    pub contest_id: i64,
    pub title: String,
    pub due_at: Option<String>,
    pub due_raw: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunRow {
    pub run_id: i64,
    pub contest_id: i64,
    pub prob_id: i64,
    pub submitted_at: Option<String>,
    pub verdict: String,
    pub score: Option<i64>,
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
        assert_eq!(db.schema_version().expect("version"), "3");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn caches_standings_deadlines_and_recent_runs() {
        use chrono::TimeZone;

        let dir = std::env::temp_dir().join(format!(
            "tgen-db-cache-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let db = Database::open_path(&dir.join("test.db")).expect("db");
        let account = db
            .ensure_account("test", "ejudge", "1", None)
            .expect("account");

        let payload: StandingsPayload =
            serde_json::from_str(r#"{"standings":[{"name":"Иванов Иван","place":"2-3","score":80}],"contests":[],"filters":[]}"#)
                .expect("payload");
        db.save_standings_cache("c2026", "c2026", &payload)
            .expect("save standings");
        let cached = db
            .load_standings_cache("c2026", "c2026")
            .expect("load standings")
            .expect("cache");
        assert_eq!(cached.standings[0].name, "Иванов Иван");
        assert!(crate::stats::student_summary(&cached, "Иванов Иван").is_some());

        let deadline = Deadline {
            contest_id: "25010".to_string(),
            title: "Графы 1".to_string(),
            lesson_date: None,
            due_raw: "скоро".to_string(),
            due_at: Some(Utc::now() + chrono::Duration::days(30)),
        };
        db.save_deadlines("c2026", &[deadline]).expect("deadlines");
        let upcoming = db.upcoming_deadlines(365).expect("upcoming");
        assert_eq!(upcoming.len(), 1);
        assert_eq!(upcoming[0].contest_id, 25010);

        // NULL due_at must not duplicate on repeated syncs.
        let no_date = Deadline {
            contest_id: "25011".to_string(),
            title: "Без даты".to_string(),
            lesson_date: None,
            due_raw: "no date".to_string(),
            due_at: None,
        };
        db.save_deadlines("c2026", std::slice::from_ref(&no_date))
            .expect("null deadline");
        db.save_deadlines("c2026", std::slice::from_ref(&no_date))
            .expect("null deadline again");
        let count: i64 = db
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM deadlines WHERE contest_id = 25011",
                [],
                |row| row.get(0),
            )
            .expect("count");
        assert_eq!(count, 1);

        let soon = Deadline {
            contest_id: "25012".to_string(),
            title: "Скоро".to_string(),
            lesson_date: None,
            due_raw: "soon".to_string(),
            due_at: Some(Utc::now() + chrono::Duration::hours(20)),
        };
        db.save_deadlines("c2026", &[soon])
            .expect("pending deadline");
        let pending = db.pending_notifications(24).expect("pending");
        assert!(pending.iter().any(|item| item.contest_id == 25012));
        let due = pending
            .iter()
            .find(|item| item.contest_id == 25012)
            .expect("pending item")
            .due_at
            .clone();
        db.mark_deadline_notified(25012, &due, "24h")
            .expect("mark notified");
        let pending = db.pending_notifications(24).expect("pending again");
        assert!(
            pending
                .iter()
                .find(|item| item.contest_id == 25012)
                .expect("item")
                .notified_24h
        );

        let run = RunInfo {
            run_id: 1,
            prob_id: 1,
            run_time: Utc
                .with_ymd_and_hms(2026, 12, 8, 12, 0, 0)
                .single()
                .expect("run")
                .timestamp(),
            status: 8,
            failed_test: None,
            passed_tests: Some(10),
            score: Some(100),
        };
        db.upsert_runs(account, 25010, &[run]).expect("runs");
        let recent = db.recent_runs(account, 5).expect("recent");
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].verdict, "Accepted");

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
        assert_eq!(activity.len(), 3);
        let failed_day = activity
            .iter()
            .find(|day| day.date == NaiveDate::from_ymd_opt(2026, 12, 3).expect("day"))
            .expect("failed day");
        assert_eq!(failed_day.solved, 0);
        assert_eq!(failed_day.attempts, 1);
        let solved = db
            .solved_on_day(account, NaiveDate::from_ymd_opt(2026, 12, 1).expect("day"))
            .expect("solved on day");
        assert_eq!(solved.len(), 1);
        assert!(
            db.solved_on_day(account, NaiveDate::from_ymd_opt(2026, 12, 3).expect("day"))
                .expect("failed on day")
                .is_empty()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn observes_standings_baseline_and_new_solves() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let dir = std::env::temp_dir().join(format!(
            "tgen-db-observe-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let db = Database::open_path(&dir.join("test.db")).expect("db");
        let account = db
            .ensure_account("test", "ejudge", "local", None)
            .expect("account");
        let today = Local
            .with_ymd_and_hms(2026, 12, 24, 12, 0, 0)
            .single()
            .expect("date");

        let first: StandingsPayload = serde_json::from_str(
            r#"{
              "contests": [{"contest_id": 1, "name": "C1", "problems": [
                {"short": "A", "long": "A"}, {"short": "B", "long": "B"}
              ]}],
              "standings": [{"name": "Иван", "place": "1", "score": 1,
                "per_contests": [{"tasks": [1, 0], "upsolving": [1, 0], "score": 1}]}]
            }"#,
        )
        .expect("payload");
        assert_eq!(
            db.observe_standings(account, &first, "Иван", today)
                .expect("observe")
                .len(),
            0
        );
        let streak = db.streak(account, today.date_naive()).expect("streak");
        assert_eq!(streak.total_solved, 1);
        assert_eq!(streak.tracked_solved, 0);
        assert!(db.daily_activity(account, 30).expect("activity").is_empty());

        let second: StandingsPayload = serde_json::from_str(
            r#"{
              "contests": [{"contest_id": 1, "name": "C1", "problems": [
                {"short": "A", "long": "A"}, {"short": "B", "long": "B"}
              ]}],
              "standings": [{"name": "Иван", "place": "1", "score": 2,
                "per_contests": [{"tasks": [1, 0], "upsolving": [1, 2], "score": 2}]}]
            }"#,
        )
        .expect("payload");
        assert_eq!(
            db.observe_standings(account, &second, "Иван", today)
                .expect("observe")
                .len(),
            1
        );
        assert_eq!(
            db.observe_standings(account, &second, "Иван", today)
                .expect("observe again")
                .len(),
            0
        );
        let streak = db.streak(account, today.date_naive()).expect("streak");
        assert_eq!(streak.total_solved, 2);
        assert_eq!(streak.tracked_solved, 1);
        assert_eq!(streak.active_days, 1);
        assert_eq!(streak.current, 1);
        let activity = db.daily_activity(account, 30).expect("activity");
        assert_eq!(activity.len(), 1);
        assert_eq!(activity[0].solved, 1);
        assert_eq!(
            activity[0].date,
            NaiveDate::from_ymd_opt(2026, 12, 24).expect("date")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn upsert_runs_replaces_standings_guesses() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let dir = std::env::temp_dir().join(format!(
            "tgen-db-dedup-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let db = Database::open_path(&dir.join("test.db")).expect("db");
        let account = db
            .ensure_account("test", "ejudge", "local", None)
            .expect("account");
        let payload: StandingsPayload = serde_json::from_str(
            r#"{
              "contests": [{"contest_id": 1, "name": "C1", "problems": [
                {"short": "A", "long": "A"}
              ]}],
              "standings": [{"name": "Иван", "place": "1", "score": 1,
                "per_contests": [{"tasks": [1], "upsolving": [1], "score": 1}]}]
            }"#,
        )
        .expect("payload");
        let now = Local
            .with_ymd_and_hms(2026, 12, 24, 12, 0, 0)
            .single()
            .expect("date");
        assert_eq!(
            db.observe_standings(account, &payload, "Иван", now)
                .expect("observe")
                .len(),
            0
        );
        let run = RunInfo {
            run_id: 42,
            prob_id: 42,
            run_time: Utc
                .with_ymd_and_hms(2026, 12, 24, 11, 0, 0)
                .single()
                .expect("run")
                .timestamp(),
            status: 8,
            failed_test: None,
            passed_tests: Some(1),
            score: Some(1),
        };
        db.upsert_runs(account, 1, &[run]).expect("runs");
        let streak = db.streak(account, now.date_naive()).expect("streak");
        assert_eq!(streak.total_solved, 1);
        assert_eq!(streak.tracked_solved, 1);
        let source: String = db
            .connection()
            .query_row(
                "SELECT source FROM solved_tasks WHERE account_id = ?1 AND contest_id = 1",
                [account],
                |row| row.get(0),
            )
            .expect("source");
        assert_eq!(source, "ejudge");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
