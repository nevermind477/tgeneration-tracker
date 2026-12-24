use std::collections::{BTreeMap, HashMap};
use std::fs::OpenOptions;
use std::process::ExitCode;

use anyhow::{Context, Result};
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use clap::{Parser, Subcommand};
use serde_json::{Value, json};
use tgen_core::algocourses::AlgoCoursesClient;
use tgen_core::auth::{self, AuthState, Session};
use tgen_core::config::Config;
use tgen_core::db::{DailyActivity, Database, DeadlineRow};
use tgen_core::ejudge::EjudgeClient;
use tgen_core::models::StandingsPayload;
use tgen_core::paths::Paths;
use tgen_core::stats;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "tgen-daemon",
    version = tgen_core::VERSION,
    about = "T-Generation Tracker background daemon (Phase 2 skeleton)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the daemon in the foreground.
    Run,
    /// Print daemon status.
    Status,
    /// Ask the daemon to stop.
    Stop,
}

#[tokio::main]
async fn main() -> ExitCode {
    init_tracing();
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Run => run_server().await,
        Command::Status => client_request("state").await,
        Command::Stop => client_request("shutdown").await,
    }
}

struct DaemonLock {
    _file: std::fs::File,
}

impl DaemonLock {
    fn acquire(path: &std::path::Path) -> Result<Option<Self>> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
        }
    }
}

#[cfg(unix)]
async fn run_server() -> Result<()> {
    use tokio::net::UnixListener;

    let paths = Paths::new()?;
    paths.ensure_dirs()?;
    let lock_path = paths.runtime_dir.join("daemon.lock");
    let Some(_lock) = DaemonLock::acquire(&lock_path)? else {
        println!("tgen-daemon already running");
        return Ok(());
    };
    let socket = paths.socket_file();
    if socket.exists() {
        // Only remove a socket that provably has no live listener.
        if tokio::net::UnixStream::connect(&socket).await.is_ok() {
            println!("tgen-daemon already running");
            return Ok(());
        }
        let _ = std::fs::remove_file(&socket);
    }
    let listener =
        UnixListener::bind(&socket).with_context(|| format!("bind {}", socket.display()))?;
    println!(
        "tgen-daemon {} listening on {}",
        tgen_core::VERSION,
        socket.display()
    );

    tokio::spawn(async { notification_loop().await });
    tokio::spawn(async { refresh_loop().await });

    loop {
        let (stream, _) = listener.accept().await?;
        let socket_for_task = socket.clone();
        tokio::spawn(async move {
            let (reader, mut writer) = stream.into_split();
            let mut lines = BufReader::new(reader).lines();

            let hello = json!({
                "type": "hello",
                "v": 1,
                "app": "tgen",
                "version": tgen_core::VERSION,
                "pid": std::process::id(),
                "capabilities": [
                    "state", "refresh", "sync", "day_details", "auth_login", "auth_api_key",
                    "auth_logout", "shutdown",
                ],
            });
            if write_line(&mut writer, &hello).await.is_err() {
                return;
            }
            if let Err(error) = send_state(&mut writer).await {
                let _ = error;
            }

            while let Ok(Some(line)) = lines.next_line().await {
                let command = serde_json::from_str::<Value>(&line)
                    .unwrap_or_else(|_| json!({ "type": "error", "message": "invalid json" }));
                let kind = command
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                match kind {
                    "state" => {
                        let _ = send_state(&mut writer).await;
                    }
                    "refresh" => {
                        if let Err(error) = refresh_public_data().await {
                            tracing::warn!("manual refresh failed: {error:#}");
                        }
                        if let Err(error) = sync_ejudge_runs().await {
                            tracing::warn!("manual ejudge sync failed: {error:#}");
                        }
                        let _ = send_state(&mut writer).await;
                    }
                    "day_details" => {
                        let date = command.get("date").and_then(Value::as_str).unwrap_or("");
                        let in_contest = command
                            .get("in_contest")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        match day_details(date, in_contest) {
                            Ok(payload) => {
                                let _ = write_line(&mut writer, &payload).await;
                            }
                            Err(error) => {
                                let _ = write_line(
                                    &mut writer,
                                    &json!({"type": "error", "message": format!("{error:#}")}),
                                )
                                .await;
                            }
                        }
                    }
                    "sync" => {
                        if let Err(error) = sync_ejudge_runs().await {
                            tracing::warn!("ejudge sync failed: {error:#}");
                            let _ = write_line(
                                &mut writer,
                                &json!({"type": "error", "message": format!("{error:#}")}),
                            )
                            .await;
                        }
                        let _ = send_state(&mut writer).await;
                    }
                    "auth_login" => {
                        let contest = command.get("contest").and_then(Value::as_i64).unwrap_or(0);
                        let login = command.get("login").and_then(Value::as_str).unwrap_or("");
                        let password = command
                            .get("password")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if let Err(error) = authenticate_login(contest, login, password).await {
                            let _ = write_line(
                                &mut writer,
                                &json!({"type": "error", "message": format!("{error:#}")}),
                            )
                            .await;
                        } else if let Err(error) = sync_ejudge_runs().await {
                            tracing::warn!("post-login sync failed: {error:#}");
                        }
                        let _ = send_state(&mut writer).await;
                    }
                    "auth_api_key" => {
                        let contest = command.get("contest").and_then(Value::as_i64);
                        let token = command.get("token").and_then(Value::as_str).unwrap_or("");
                        if let Err(error) = authenticate_api_key(contest, token) {
                            let _ = write_line(
                                &mut writer,
                                &json!({"type": "error", "message": format!("{error:#}")}),
                            )
                            .await;
                        } else if let Err(error) = sync_ejudge_runs().await {
                            tracing::warn!("post-api-key sync failed: {error:#}");
                        }
                        let _ = send_state(&mut writer).await;
                    }
                    "auth_logout" => {
                        if let Err(error) = auth_logout() {
                            let _ = write_line(
                                &mut writer,
                                &json!({"type": "error", "message": format!("{error:#}")}),
                            )
                            .await;
                        }
                        let _ = send_state(&mut writer).await;
                    }
                    "settings" => {
                        let mut refresh_needed = false;
                        if let Some(updates) = command.get("updates") {
                            refresh_needed = updates.get("course").is_some()
                                || updates.get("filter").is_some()
                                || updates.get("student").is_some();
                            if let Err(error) = apply_settings(updates) {
                                let _ = write_line(
                                    &mut writer,
                                    &json!({"type": "error", "message": format!("{error:#}")}),
                                )
                                .await;
                            }
                        }
                        if refresh_needed && let Err(error) = refresh_public_data().await {
                            tracing::warn!("settings refresh failed: {error:#}");
                        }
                        let _ = send_state(&mut writer).await;
                    }
                    "shutdown" => {
                        let _ = write_line(&mut writer, &json!({"type": "bye"})).await;
                        let _ = std::fs::remove_file(&socket_for_task);
                        std::process::exit(0);
                    }
                    "ping" => {
                        let _ = write_line(&mut writer, &json!({"type": "pong"})).await;
                    }
                    _ => {
                        let _ = write_line(
                            &mut writer,
                            &json!({"type": "error", "message": "unknown command"}),
                        )
                        .await;
                    }
                }
            }
        });
    }
}

#[cfg(not(unix))]
async fn run_server() -> Result<()> {
    anyhow::bail!("tgen-daemon UDS transport is Unix-only in Phase 2; named pipe is TODO")
}

#[cfg(unix)]
async fn client_request(command: &str) -> Result<()> {
    use tokio::net::UnixStream;

    let paths = Paths::new()?;
    let socket = paths.socket_file();
    let stream = UnixStream::connect(&socket)
        .await
        .with_context(|| format!("connect {}", socket.display()))?;
    let (reader, mut writer) = stream.into_split();
    write_line(&mut writer, &json!({ "type": command })).await?;
    let mut lines = BufReader::new(reader).lines();
    for _ in 0..3 {
        if let Ok(Some(line)) = lines.next_line().await {
            println!("{line}");
            if line.contains("\"type\":\"state\"") {
                break;
            }
        } else {
            break;
        }
    }
    Ok(())
}

#[cfg(not(unix))]
async fn client_request(_command: &str) -> Result<()> {
    anyhow::bail!("tgen-daemon UDS transport is Unix-only in Phase 2")
}

async fn authenticate_login(contest: i64, login: &str, password: &str) -> Result<()> {
    if contest <= 0 {
        anyhow::bail!("укажи contest id");
    }
    if login.trim().is_empty() || password.is_empty() {
        anyhow::bail!("укажи логин и пароль ejudge");
    }
    let paths = Paths::new()?;
    let config = Config::load(&paths)?;
    if !auth::keyring_available() {
        anyhow::bail!("keyring недоступен; используй `tgen auth login --contest {contest}`");
    }
    let client = EjudgeClient::new(contest)?;
    let result = client.login_json(login.trim(), password).await?;
    let session = Session::from_login(&result);
    auth::store_keyring_session(&config.account.profile, &session)?;
    tracing::info!(contest, login = %result.user_login, "ejudge login succeeded");
    Ok(())
}

fn authenticate_api_key(contest: Option<i64>, token: &str) -> Result<()> {
    if token.trim().is_empty() {
        anyhow::bail!("пустой API key");
    }
    let paths = Paths::new()?;
    let config = Config::load(&paths)?;
    auth::store_keyring_api_key(&config.account.profile, contest, token.trim())?;
    Ok(())
}

fn auth_logout() -> Result<()> {
    let paths = Paths::new()?;
    let config = Config::load(&paths)?;
    auth::delete_keyring_session(&config.account.profile)?;
    auth::delete_keyring_api_keys(&config.account.profile)?;
    let _ = auth::clear_session(&paths)?;
    Ok(())
}

async fn sync_ejudge_runs() -> Result<usize> {
    let paths = Paths::new()?;
    let config = Config::load(&paths)?;
    let auth_state = AuthState::from_env_and_session_for(&paths, &config.account.profile);
    if !auth_state.is_authenticated() {
        return Ok(0);
    }
    let db = Database::open(&paths)?;
    let login = auth_state
        .login
        .clone()
        .unwrap_or_else(|| "local".to_string());
    let account_id = db.ensure_account(&config.account.profile, "ejudge", &login, None)?;
    let mut payload = db
        .load_standings_cache(&config.account.course, &config.account.filter)?
        .unwrap_or_default();
    if payload.contests.is_empty() {
        let client = AlgoCoursesClient::new()?;
        payload = client
            .standings(&config.account.course, &config.account.filter)
            .await?;
        db.save_standings_cache(&config.account.course, &config.account.filter, &payload)?;
    }
    let mut contest_ids: Vec<i64> = payload
        .contests
        .iter()
        .map(|contest| contest.contest_id)
        .collect();
    contest_ids.sort_unstable();
    tracing::debug!(contests = contest_ids.len(), "starting ejudge sync");

    let mut total = 0usize;
    for contest_id in contest_ids {
        let client =
            match auth::ejudge_client_for_sync(&paths, &config.account.profile, contest_id).await {
                Ok(client) => client,
                Err(error) => {
                    tracing::warn!(contest_id, "ejudge auth failed: {error:#}");
                    notify_sync_error(&paths, &config, account_id, &error.to_string())?;
                    continue;
                }
            };
        match client.list_runs(None).await {
            Ok(runs) => {
                tracing::debug!(contest_id, runs = runs.len(), "runs fetched");
                let count = db.upsert_runs(account_id, contest_id, &runs)?;
                tracing::debug!(contest_id, count, "runs upserted");
                total += count;
            }
            Err(error) => {
                tracing::warn!(contest_id, "list-runs failed: {error:#}");
                notify_sync_error(&paths, &config, account_id, &error.to_string())?;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    tracing::debug!(total, "ejudge sync finished");
    db.set_sync_error(account_id, "ejudge", None)?;
    Ok(total)
}

fn notify_sync_error(paths: &Paths, config: &Config, account_id: i64, error: &str) -> Result<()> {
    if !config.notifications.enabled {
        return Ok(());
    }
    let db = Database::open(paths)?;
    if db.last_sync_error(account_id, "ejudge")?.as_deref() != Some(error) {
        send_notification("Ошибка синхронизации", error, "normal");
        db.set_sync_error(account_id, "ejudge", Some(error))?;
    }
    Ok(())
}

async fn refresh_loop() {
    loop {
        if let Err(error) = refresh_public_data().await {
            tracing::warn!("background refresh failed: {error:#}");
        }
        if let Err(error) = sync_ejudge_runs().await {
            tracing::warn!("ejudge sync failed: {error:#}");
        }
        let minutes = current_refresh_minutes();
        tokio::time::sleep(std::time::Duration::from_secs(minutes * 60)).await;
    }
}

fn current_refresh_minutes() -> u64 {
    Paths::new()
        .ok()
        .and_then(|paths| Config::load(&paths).ok())
        .map(|config| config.sync.refresh_interval_minutes.clamp(1, 1440))
        .unwrap_or(15)
}

/// Fetch public standings/deadlines, update the cache and track newly solved
/// tasks from standings (works anonymously without ejudge run access).
async fn refresh_public_data() -> Result<()> {
    let paths = Paths::new()?;
    let config = Config::load(&paths)?;
    let db = Database::open(&paths)?;
    let auth = AuthState::from_env_and_session_for(&paths, &config.account.profile);
    let login = auth.login.unwrap_or_else(|| "local".to_string());
    let account_id = db.ensure_account(&config.account.profile, "ejudge", &login, None)?;
    let client = AlgoCoursesClient::new()?;

    let payload = client
        .standings(&config.account.course, &config.account.filter)
        .await
        .with_context(|| {
            format!(
                "fetch standings {}/{}",
                config.account.course, config.account.filter
            )
        })?;
    db.save_standings_cache(&config.account.course, &config.account.filter, &payload)?;
    if !config.account.student.trim().is_empty() {
        let newly =
            db.observe_standings(account_id, &payload, &config.account.student, Local::now())?;
        if !newly.is_empty() {
            tracing::info!(
                newly = newly.len(),
                contest = %config.account.course,
                filter = %config.account.filter,
                "tracked newly solved tasks"
            );
            if config.notifications.enabled {
                let titles = if newly.len() <= 3 {
                    newly.join(" • ")
                } else {
                    format!("{} (+ ещё {})", newly[..3].join(" • "), newly.len() - 3)
                };
                send_notification("Новая решённая задача!", &titles, "normal");
            }
        }
        if let Some(summary) = stats::student_summary(&payload, &config.account.student)
            && let Some((old_place, old_score)) = db.record_snapshot(
                account_id,
                &summary.place,
                summary.score,
                summary.total_solved,
                &payload,
            )?
            && config.notifications.enabled
            && (old_place != summary.place || old_score != summary.score)
        {
            send_notification(
                "Обновление рейтинга",
                &format!(
                    "{}: место #{} ({} б.)",
                    summary.name, summary.place, summary.score
                ),
                "normal",
            );
        }
    }

    match client.deadlines(&config.account.course).await {
        Ok(deadlines) => {
            db.save_deadlines(&config.account.course, &deadlines)?;
        }
        Err(error) => {
            tracing::warn!("deadline refresh failed: {error:#}");
        }
    }
    Ok(())
}

fn day_details(date: &str, in_contest: bool) -> Result<Value> {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .with_context(|| format!("invalid date {date:?}; expected YYYY-MM-DD"))?;
    let paths = Paths::new()?;
    let config = Config::load(&paths)?;
    let db = Database::open(&paths)?;
    let auth = AuthState::from_env_and_session_for(&paths, &config.account.profile);
    let login = auth.login.clone().unwrap_or_else(|| "local".to_string());
    let account_id = db.ensure_account(&config.account.profile, "ejudge", &login, None)?;
    let payload = db
        .load_standings_cache(&config.account.course, &config.account.filter)?
        .unwrap_or_default();
    let tasks = db
        .solved_on_day(account_id, date)?
        .into_iter()
        .map(|row| {
            let label = stats::problem_label(
                &payload,
                &config.account.student,
                row.contest_id,
                row.prob_id,
            );
            json!({
                "contest_id": row.contest_id,
                "contest_name": label.contest_name,
                "prob_id": row.prob_id,
                "short": label.short,
                "long": label.long,
                "in_contest": label.in_contest,
                "upsolved": label.upsolved,
                "score": row.best_score,
                "attempts": row.attempts,
                "source": row.source,
                "first_ac_at": row.first_ac_at,
            })
        })
        .filter(|task| !in_contest || task["in_contest"].as_bool() == Some(true))
        .collect::<Vec<_>>();
    Ok(json!({
        "type": "day_details",
        "date": date,
        "in_contest": in_contest,
        "tasks": tasks,
    }))
}

fn build_state() -> Result<Value> {
    let paths = Paths::new()?;
    let config = Config::load(&paths)?;
    let auth = AuthState::from_env_and_session_for(&paths, &config.account.profile);

    let db = Database::open(&paths).ok();
    let login = auth.login.clone().unwrap_or_else(|| "local".to_string());
    let account_id = db.as_ref().and_then(|db| {
        db.ensure_account(&config.account.profile, "ejudge", &login, None)
            .ok()
    });
    let standings = db.as_ref().and_then(|db| {
        db.load_standings_cache(&config.account.course, &config.account.filter)
            .ok()
            .flatten()
    });
    let personal = standings
        .as_ref()
        .and_then(|payload| stats::student_summary(payload, &config.account.student));
    let progress = standings
        .as_ref()
        .map(|payload| stats::contests_progress(payload, &config.account.student))
        .unwrap_or_default();
    let leaderboard = build_leaderboard(&standings);
    let contest_totals: HashMap<i64, usize> = progress
        .iter()
        .map(|contest| (contest.contest_id, contest.total))
        .collect();
    let contest_solved: HashMap<i64, usize> = progress
        .iter()
        .map(|contest| (contest.contest_id, contest.solved))
        .collect();
    let tasks = json!(progress);
    let data_updated_at = db.as_ref().and_then(|db| {
        db.standings_cache_fetched_at(&config.account.course, &config.account.filter)
            .ok()
            .flatten()
    });
    let today = chrono::Local::now().date_naive();
    let streak = db
        .as_ref()
        .and_then(|db| account_id.and_then(|id| db.streak(id, today).ok()));
    let activity = db
        .as_ref()
        .and_then(|db| account_id.and_then(|id| db.daily_activity(id, 30).ok()))
        .unwrap_or_default();
    let activity_all = db
        .as_ref()
        .and_then(|db| account_id.and_then(|id| db.daily_activity(id, 3650).ok()))
        .unwrap_or_default();
    let all_days = activity_all
        .first()
        .map(|item| (today - item.date).num_days() + 1)
        .unwrap_or(365)
        .clamp(90, 3650);
    let heatmaps = json!({
        "3m": build_heatmap(&activity_all, 91),
        "6m": build_heatmap(&activity_all, 182),
        "1y": build_heatmap(&activity_all, 365),
        "all": build_heatmap(&activity_all, all_days),
    });
    let heatmap = build_heatmap(&activity_all, 182);
    let raw_deadlines = db
        .as_ref()
        .and_then(|db| db.upcoming_deadlines(3650).ok())
        .unwrap_or_default();
    let deadlines = group_deadlines(&raw_deadlines, &contest_solved, &contest_totals);
    let recent_limit = config.ui.recent_runs.clamp(1, 10);
    let recent_runs = db
        .as_ref()
        .and_then(|db| account_id.and_then(|id| db.recent_runs(id, recent_limit).ok()))
        .unwrap_or_default();
    let run_count = db
        .as_ref()
        .and_then(|db| account_id.and_then(|id| db.run_count(id).ok()))
        .unwrap_or(0);

    Ok(json!({
        "type": "state",
        "v": 1,
        "generated_at": chrono::Utc::now().to_rfc3339(),
        "data_updated_at": data_updated_at,
        "daemon": { "pid": std::process::id(), "version": tgen_core::VERSION },
        "account": {
            "profile": config.account.profile,
            "course": config.account.course,
            "filter": config.account.filter,
            "student": config.account.student,
            "authenticated": auth.is_authenticated(),
            "auth_method": auth.summary(),
            "keyring": auth.has_keyring_sid,
        },
        "personal": personal,
        "tasks": tasks,
        "leaderboard": leaderboard,
        "streak": streak,
        "activity": activity,
        "heatmap": heatmap,
        "heatmaps": heatmaps,
        "deadlines": deadlines,
        "recent_runs": recent_runs,
        "run_count": run_count,
        "ui": config.ui,
        "sync": config.sync,
        "notifications": config.notifications,
    }))
}

fn build_leaderboard(standings: &Option<StandingsPayload>) -> Value {
    let Some(payload) = standings else {
        return json!([]);
    };
    stats::top_students(payload, 15)
        .into_iter()
        .map(|student| {
            json!({
                "name": student.name,
                "place": student.place,
                "score": student.score,
            })
        })
        .collect()
}

struct DeadlineGroup {
    due_at: Option<String>,
    due_raw: String,
    contest_ids: Vec<i64>,
    titles: Vec<String>,
    solved: i64,
    total: usize,
}

fn group_deadlines(
    rows: &[DeadlineRow],
    contest_solved: &HashMap<i64, usize>,
    contest_totals: &HashMap<i64, usize>,
) -> Vec<Value> {
    let mut groups: BTreeMap<String, DeadlineGroup> = BTreeMap::new();
    for row in rows {
        let total = contest_totals.get(&row.contest_id).copied().unwrap_or(0);
        let solved = contest_solved.get(&row.contest_id).copied().unwrap_or(0);
        if total > 0 && solved >= total {
            continue;
        }
        let key = row
            .due_at
            .clone()
            .unwrap_or_else(|| format!("raw:{}", row.due_raw));
        let entry = groups.entry(key).or_insert_with(|| DeadlineGroup {
            due_at: row.due_at.clone(),
            due_raw: row.due_raw.clone(),
            contest_ids: Vec::new(),
            titles: Vec::new(),
            solved: 0,
            total: 0,
        });
        if !entry.contest_ids.contains(&row.contest_id) {
            entry.contest_ids.push(row.contest_id);
            entry.solved += solved as i64;
            entry.total += total;
        }
        if !entry.titles.contains(&row.title) {
            entry.titles.push(row.title.clone());
        }
    }

    groups
        .into_values()
        .map(|group| {
            json!({
                "title": group.titles.join(" • "),
                "titles": group.titles,
                "contest_ids": group.contest_ids,
                "due_at": group.due_at,
                "due_raw": group.due_raw,
                "solved": group.solved,
                "total": group.total,
            })
        })
        .collect()
}

fn build_heatmap(activity: &[DailyActivity], days: i64) -> Value {
    let today = Local::now().date_naive();
    let start = today - Duration::days(days.saturating_sub(1));
    let grid_start = start - Duration::days(i64::from(start.weekday().num_days_from_monday()));
    let by_day: HashMap<NaiveDate, i64> = activity
        .iter()
        .map(|item| (item.date, item.solved))
        .collect();

    let mut weeks = Vec::new();
    let mut cursor = grid_start;
    let mut total = 0i64;
    let mut max = 0i64;
    while cursor <= today {
        let mut cells = Vec::new();
        for row in 0..7 {
            let date = cursor + Duration::days(row);
            let count = by_day.get(&date).copied().unwrap_or(0);
            let in_range = date >= start && date <= today;
            if in_range {
                total += count;
                max = max.max(count);
            }
            cells.push(json!({
                "date": date.to_string(),
                "count": count,
                "level": heatmap_level(count),
                "in_range": in_range,
                "is_today": date == today,
                "is_future": date > today,
            }));
        }
        weeks.push(json!({ "days": cells }));
        cursor += Duration::days(7);
    }

    json!({
        "days": days,
        "start": start.to_string(),
        "end": today.to_string(),
        "total": total,
        "max": max,
        "weeks": weeks,
    })
}

fn heatmap_level(count: i64) -> i64 {
    if count <= 0 {
        0
    } else if count >= 6 {
        4
    } else if count >= 4 {
        3
    } else if count >= 2 {
        2
    } else {
        1
    }
}

fn apply_settings(updates: &Value) -> Result<()> {
    let paths = Paths::new()?;
    let mut config = Config::load(&paths)?;
    if let Some(student) = updates.get("student").and_then(Value::as_str) {
        config.account.student = student.trim().to_string();
    }
    if let Some(course) = updates.get("course").and_then(Value::as_str)
        && !course.trim().is_empty()
    {
        config.account.course = course.trim().to_string();
    }
    if let Some(filter) = updates.get("filter").and_then(Value::as_str)
        && !filter.trim().is_empty()
    {
        config.account.filter = filter.trim().to_string();
    }
    if let Some(period) = updates.get("heatmap_period").and_then(Value::as_str)
        && ["3m", "6m", "1y", "all"].contains(&period)
    {
        config.ui.heatmap_period = period.to_string();
    }
    if let Some(limit) = updates.get("recent_runs").and_then(Value::as_u64) {
        config.ui.recent_runs = (limit as u32).clamp(1, 10);
    }
    if let Some(enabled) = updates
        .get("notifications_enabled")
        .and_then(Value::as_bool)
    {
        config.notifications.enabled = enabled;
    }
    if let Some(value) = updates.get("quiet_hours").and_then(Value::as_str) {
        let value = value.trim();
        config.notifications.quiet_hours = if value.is_empty() {
            None
        } else {
            Some(value.to_string())
        };
    }
    if let Some(minutes) = updates
        .get("refresh_interval_minutes")
        .and_then(Value::as_u64)
    {
        config.sync.refresh_interval_minutes = minutes.clamp(1, 1440);
    }
    config.save(&paths)?;
    Ok(())
}

async fn notification_loop() {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        if let Err(error) = notify_due_deadlines() {
            tracing::warn!("deadline notification failed: {error:#}");
        }
    }
}

fn notify_due_deadlines() -> Result<()> {
    let paths = Paths::new()?;
    let config = Config::load(&paths)?;
    if !config.notifications.enabled {
        return Ok(());
    }
    if in_quiet_hours(config.notifications.quiet_hours.as_deref()) {
        return Ok(());
    }
    let db = Database::open(&paths)?;
    let rows = db.pending_notifications(24)?;
    let mut groups: BTreeMap<String, Vec<tgen_core::db::DeadlineNotice>> = BTreeMap::new();
    for row in rows {
        groups.entry(row.due_at.clone()).or_default().push(row);
    }

    for (due_at, items) in groups {
        let Ok(due) = chrono::DateTime::parse_from_rfc3339(&due_at) else {
            continue;
        };
        let remaining = due.with_timezone(&chrono::Utc) - chrono::Utc::now();
        let seconds = remaining.num_seconds();
        let (level, urgency) = if seconds <= 30 * 60 {
            ("0h", "critical")
        } else if seconds <= 3 * 3600 {
            ("3h", "normal")
        } else if seconds <= 24 * 3600 {
            ("24h", "low")
        } else {
            continue;
        };
        let needs = items.iter().any(|item| match level {
            "0h" => !item.notified_0h,
            "3h" => !item.notified_3h,
            _ => !item.notified_24h,
        });
        if !needs {
            continue;
        }
        let mut titles = Vec::new();
        for item in &items {
            if !titles.contains(&item.title) {
                titles.push(item.title.clone());
            }
        }
        let body = format!("{} • осталось {}", titles.join(" • "), human_left(seconds));
        if send_notification("T-Generation: дедлайн", &body, urgency) {
            for item in &items {
                let _ = db.mark_deadline_notified(item.contest_id, &item.due_at, level);
            }
        }
    }
    Ok(())
}

fn in_quiet_hours(value: Option<&str>) -> bool {
    let Some(value) = value else {
        return false;
    };
    let Some((start, end)) = value.split_once('-') else {
        return false;
    };
    let parse = |text: &str| -> Option<u32> {
        let (hour, minute) = text.trim().split_once(':')?;
        let hour: u32 = hour.parse().ok()?;
        let minute: u32 = minute.parse().ok()?;
        (hour < 24 && minute < 60).then_some(hour * 60 + minute)
    };
    let (Some(start), Some(end)) = (parse(start), parse(end)) else {
        return false;
    };
    let now = Local::now();
    let current = now.hour() * 60 + now.minute();
    if start <= end {
        current >= start && current < end
    } else {
        current >= start || current < end
    }
}

fn human_left(seconds: i64) -> String {
    if seconds <= 0 {
        return "срок прошёл".to_string();
    }
    let days = seconds / 86400;
    let hours = (seconds % 86400) / 3600;
    let minutes = (seconds % 3600) / 60;
    if days > 0 {
        format!("{days} д {hours} ч")
    } else if hours > 0 {
        format!("{hours} ч {minutes} мин")
    } else {
        format!("{minutes} мин")
    }
}

fn send_notification(title: &str, body: &str, urgency: &str) -> bool {
    std::process::Command::new("notify-send")
        .arg("-a")
        .arg("T-Generation Tracker")
        .arg("-u")
        .arg(urgency)
        .arg(title)
        .arg(body)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(unix)]
async fn send_state<W: AsyncWriteExt + Unpin>(writer: &mut W) -> Result<()> {
    match build_state() {
        Ok(state) => {
            write_line(writer, &state).await?;
            Ok(())
        }
        Err(error) => {
            let message = format!("state failed: {error:#}");
            let _ = write_line(writer, &json!({ "type": "error", "message": message })).await;
            Err(error)
        }
    }
}

#[cfg(unix)]
async fn write_line<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    value: &Value,
) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(value).unwrap_or_default();
    line.push(b'\n');
    writer.write_all(&line).await
}

fn init_tracing() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("tgen_daemon=info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
