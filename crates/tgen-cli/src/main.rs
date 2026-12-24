use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::{Local, NaiveDate, Utc};
use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::json;
use tgen_core::algocourses::AlgoCoursesClient;
use tgen_core::auth::{self, AuthState, Session};
use tgen_core::config::Config;
use tgen_core::db::Database;
use tgen_core::ejudge::EjudgeClient;
use tgen_core::paths::Paths;
use tgen_core::stats;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Parser)]
#[command(
    name = "tgen",
    version = tgen_core::VERSION,
    about = "T-Generation Tracker: rating, deadlines and submissions for algocourses/ejudge",
    long_about = "Cross-platform CLI for T-Generation / AlgoCourses.\n\
                  Public ratings work anonymously; ejudge auth adds run history and submissions."
)]
struct Cli {
    /// Machine-readable JSON output.
    #[arg(long, global = true)]
    json: bool,

    /// Course/parallel id, e.g. c2026.
    #[arg(long, global = true)]
    course: Option<String>,

    /// Standings filter tag, defaults to the course id.
    #[arg(long, global = true)]
    filter: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Diagnose paths, config, auth and database.
    Doctor,

    /// Show your place, score and streak source.
    Status {
        /// Student name; defaults to config.account.student.
        #[arg(long)]
        student: Option<String>,
    },

    /// Upcoming deadlines parsed from the course page.
    Deadlines {
        /// How many days ahead to show.
        #[arg(long, default_value_t = 14)]
        days: i64,
        /// Print an ICS calendar instead of a table.
        #[arg(long)]
        ics: bool,
    },

    /// List contests and problems.
    Tasks {
        /// Only this contest id.
        #[arg(long)]
        contest: Option<i64>,
    },

    /// List ejudge runs (requires auth).
    Submissions {
        /// Contest id; defaults to the latest public contest.
        #[arg(long)]
        contest: Option<i64>,
    },

    /// Synchronize ejudge runs into local SQLite (requires auth).
    Sync {
        /// Only this contest id.
        #[arg(long)]
        contest: Option<i64>,
    },

    /// Show solved tasks for one local calendar day.
    Day {
        /// Date in local time (YYYY-MM-DD).
        date: String,
        /// Only tasks solved in contest (exclude upsolving).
        #[arg(long)]
        in_contest: bool,
    },

    /// Show daily activity from local SQLite.
    Activity {
        /// How many days back to include.
        #[arg(long, default_value_t = 30)]
        days: u32,
    },

    /// Show current/max streak from local SQLite.
    Streak,

    /// Show one ejudge run (requires auth).
    Show {
        run_id: i64,
        /// Contest id.
        #[arg(long)]
        contest: Option<i64>,
        /// Include source if ejudge allows it (not implemented yet).
        #[arg(long)]
        source: bool,
    },

    /// Submit a solution through ejudge (requires auth).
    Submit {
        /// Source file, or '-' for stdin.
        file: PathBuf,
        /// Problem id in ejudge (numeric).
        #[arg(long)]
        prob_id: Option<i64>,
        /// Problem letter for dry-run/display, e.g. A.
        #[arg(long)]
        task: Option<String>,
        /// ejudge language id.
        #[arg(long)]
        lang: Option<i64>,
        /// Contest id.
        #[arg(long)]
        contest: Option<i64>,
        /// Do not ask for confirmation.
        #[arg(long)]
        yes: bool,
    },

    /// Authentication commands.
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },

    /// Background daemon helpers.
    Daemon {
        #[command(subcommand)]
        command: DaemonCommand,
    },

    /// Weekly report from local SQLite.
    Weekly,

    /// Print the resolved config.
    Config,

    /// Import solved tasks (dated + baseline) from the v1 SQLite database.
    ImportV1 {
        /// Path to v1 tracker.db.
        #[arg(long)]
        db: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum DaemonCommand {
    /// Start tgen-daemon if it is not already running.
    Ensure,
    /// Print daemon state (requires a running daemon).
    Status,
}

#[derive(Debug, Subcommand)]
enum AuthCommand {
    /// Show auth state without printing secrets.
    Status,
    /// Log in to ejudge and store the SID+EJSID session.
    Login {
        /// Contest id (required unless TGEN_EJUDGE_CONTEST is set).
        #[arg(long)]
        contest: Option<i64>,
        /// Login; defaults to TGEN_EJUDGE_LOGIN.
        #[arg(long)]
        login: Option<String>,
        /// Store SID in a 0600 file instead of the OS keyring (not secure).
        #[arg(long)]
        insecure_store: bool,
    },
    /// Store an ejudge API key in the OS keyring.
    ApiKey {
        /// API key. Prefer the hidden prompt, since argv leaks into shell history.
        #[arg(long)]
        token: Option<String>,
        /// Scope the key to a contest id (recommended).
        #[arg(long)]
        contest: Option<i64>,
        /// Delete the stored API key.
        #[arg(long)]
        delete: bool,
    },
    /// Create an ejudge API key from a SID session and store it.
    CreateApiKey {
        /// Contest id (required unless TGEN_EJUDGE_CONTEST is set).
        #[arg(long)]
        contest: Option<i64>,
        /// Duration: 30d, 1y, 3600s, or 0 for indefinite.
        #[arg(long, default_value = "30d")]
        duration: String,
        /// Print the token (not the one-time secret).
        #[arg(long)]
        show: bool,
    },
    /// Remove stored sessions and keys.
    Logout,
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
    let paths = Paths::new().context("resolve XDG paths")?;
    let config = Config::load(&paths).context("load config")?;
    let course = cli
        .course
        .clone()
        .unwrap_or_else(|| config.account.course.clone());
    let filter = cli
        .filter
        .clone()
        .unwrap_or_else(|| config.account.filter.clone());

    match cli.command {
        Command::Doctor => doctor(&paths, &config, cli.json).await,
        Command::Status { student } => {
            status(&paths, &config, &course, &filter, student, cli.json).await
        }
        Command::Deadlines { days, ics } => deadlines(&course, days, ics, cli.json).await,
        Command::Tasks { contest } => tasks(&config, &course, &filter, contest, cli.json).await,
        Command::Submissions { contest } => {
            submissions(&paths, &config, &course, &filter, contest, cli.json).await
        }
        Command::Sync { contest } => {
            sync(&paths, &config, &course, &filter, contest, cli.json).await
        }
        Command::Day { date, in_contest } => {
            day(
                &paths, &config, &course, &filter, date, in_contest, cli.json,
            )
            .await
        }
        Command::Activity { days } => activity(&paths, &config, days, cli.json),
        Command::Streak => streak(&paths, &config, cli.json),
        Command::Show {
            run_id,
            contest,
            source,
        } => {
            show(
                &paths, &config, &course, &filter, contest, run_id, source, cli.json,
            )
            .await
        }
        Command::Submit {
            file,
            prob_id,
            task,
            lang,
            contest,
            yes,
        } => {
            submit(
                &paths, &config, &course, &filter, contest, file, prob_id, task, lang, yes,
                cli.json,
            )
            .await
        }
        Command::Auth { command } => auth_command(&paths, &config, command, cli.json).await,
        Command::Daemon { command } => daemon_command(&paths, command, cli.json).await,
        Command::Weekly => weekly(&paths, &config, cli.json),
        Command::Config => print_config(&paths, &config, cli.json),
        Command::ImportV1 { db } => import_v1(&paths, &config, db, cli.json),
    }
}

async fn doctor(paths: &Paths, config: &Config, json_output: bool) -> Result<()> {
    let auth_state = AuthState::from_env_and_session_for(paths, &config.account.profile);
    let db_path = paths.database_file();
    let schema = if db_path.exists() {
        Database::open(paths)
            .ok()
            .and_then(|db| db.schema_version().ok())
    } else {
        None
    };

    let report = json!({
        "ok": true,
        "version": tgen_core::VERSION,
        "paths": {
            "config": paths.config_file(),
            "data": paths.data_dir,
            "cache": paths.cache_dir,
            "state": paths.state_dir,
            "runtime": paths.runtime_dir,
            "database": db_path,
            "session": auth::session_path(paths),
        },
        "config": config,
        "auth": {
            "authenticated": auth_state.is_authenticated(),
            "method": auth_state.summary(),
            "has_password": auth_state.has_password,
            "has_api_key": auth_state.has_api_key,
            "has_session": auth_state.has_session,
            "has_keyring_sid": auth_state.has_keyring_sid,
            "keyring_available": auth::keyring_available(),
        },
        "database": { "exists": db_path.exists(), "schema_version": schema },
        "course": config.account.course,
        "filter": config.account.filter,
    });

    if json_output {
        print_json(&report)?;
    } else {
        println!("tgen {}", tgen_core::VERSION);
        println!("config:   {}", paths.config_file().display());
        println!("data:     {}", paths.data_dir.display());
        println!("database: {} (schema: {:?})", db_path.display(), schema);
        println!("session:  {}", auth::session_path(paths).display());
        println!("auth:     {}", auth_state.summary());
        println!("keyring:  {}", auth::keyring_available());
        println!(
            "course:   {} / {}",
            config.account.course, config.account.filter
        );
        println!("status:   ok");
    }
    Ok(())
}

async fn status(
    paths: &Paths,
    config: &Config,
    course: &str,
    filter: &str,
    student: Option<String>,
    json_output: bool,
) -> Result<()> {
    let client = AlgoCoursesClient::new()?;
    let payload = client
        .standings(course, filter)
        .await
        .with_context(|| format!("fetch standings {course}/{filter}"))?;

    let fetched_at = Utc::now().to_rfc3339();
    let student_name = student.unwrap_or_else(|| config.account.student.clone());
    if let Ok(db) = Database::open(paths) {
        let _ = db.save_standings_cache(course, filter, &payload);
        let profile = config.account.profile.as_str();
        let login = AuthState::from_env_and_session_for(paths, profile)
            .login
            .unwrap_or_else(|| "local".to_string());
        if let Ok(account_id) = db.ensure_account(profile, "ejudge", &login, None)
            && !config.account.student.trim().is_empty()
        {
            let _ =
                db.observe_standings(account_id, &payload, &config.account.student, Local::now());
        }
    }

    let summary = if student_name.trim().is_empty() {
        None
    } else {
        stats::student_summary(&payload, &student_name)
    };

    let top = stats::top_students(&payload, 5)
        .into_iter()
        .map(|student| {
            json!({
                "name": student.name,
                "place": student.place,
                "score": student.score,
            })
        })
        .collect::<Vec<_>>();

    let report = json!({
        "ok": true,
        "course": course,
        "filter": payload.selected_filter,
        "fetched_at": fetched_at,
        "total_participants": payload.standings.len(),
        "contests": payload.contests.len(),
        "student": summary.clone(),
        "top": top,
        "history": {
            "source": if AuthState::from_env_and_session_for(paths, &config.account.profile).is_authenticated() {
                "ejudge runs available"
            } else {
                "anonymous: set up auth for run history"
            }
        }
    });

    if json_output {
        print_json(&report)?;
        return Ok(());
    }

    println!(
        "{} / {} — {} участников, {} контестов",
        course,
        payload.selected_filter,
        payload.standings.len(),
        payload.contests.len()
    );
    if let Some(summary) = summary {
        println!(
            "{}: место {} ({}–{}), {} б., всего {} участников",
            summary.name,
            summary.place,
            summary.rank_min.unwrap_or_default(),
            summary.rank_max.unwrap_or_default(),
            summary.score,
            summary.total_participants
        );
    } else if student_name.trim().is_empty() {
        println!("ученик не задан: добавь [account] student в config.toml");
    } else {
        println!("ученик «{student_name}» не найден в таблице");
    }
    println!("топ-5:");
    for (index, student) in top.iter().enumerate() {
        println!(
            "  {}. {} — {} ({})",
            index + 1,
            student["name"].as_str().unwrap_or("?"),
            student["score"],
            student["place"].as_str().unwrap_or("?")
        );
    }
    Ok(())
}

async fn deadlines(course: &str, days: i64, ics: bool, json_output: bool) -> Result<()> {
    let client = AlgoCoursesClient::new()?;
    let deadlines = client
        .deadlines(course)
        .await
        .with_context(|| format!("fetch deadlines for {course}"))?;
    let now = Utc::now();
    let horizon = now + chrono::Duration::days(days.max(0));

    let mut upcoming: Vec<_> = deadlines
        .into_iter()
        .filter(|deadline| {
            deadline
                .due_at
                .is_some_and(|due| due >= now && due <= horizon)
        })
        .collect();
    upcoming.sort_by_key(|deadline| deadline.due_at);

    if ics {
        print_ics(&upcoming, course)?;
        return Ok(());
    }

    if json_output {
        print_json(&upcoming)?;
        return Ok(());
    }

    if upcoming.is_empty() {
        println!("нет дедлайнов в ближайшие {days} дней");
        return Ok(());
    }

    println!("{:<8} {:<18} тема", "контест", "дедлайн");
    for deadline in upcoming {
        let due = deadline
            .due_at
            .map(|value| {
                value
                    .with_timezone(&Local)
                    .format("%d.%m.%Y %H:%M")
                    .to_string()
            })
            .unwrap_or_else(|| deadline.due_raw.clone());
        println!("{:<8} {:<18} {}", deadline.contest_id, due, deadline.title);
    }
    Ok(())
}

async fn tasks(
    config: &Config,
    course: &str,
    filter: &str,
    contest: Option<i64>,
    json_output: bool,
) -> Result<()> {
    let client = AlgoCoursesClient::new()?;
    let payload = client.standings(course, filter).await?;
    let mut contests = stats::contests_progress(&payload, &config.account.student);
    if let Some(contest_id) = contest {
        contests.retain(|item| item.contest_id == contest_id);
    }

    if json_output {
        print_json(&contests)?;
        return Ok(());
    }

    for item in contests {
        println!(
            "{} — {} ({}/{} задач, task_number={})",
            item.contest_id, item.name, item.solved, item.total, item.task_number
        );
        for problem in item.problems {
            let status = if problem.in_contest {
                format!("решено {}", problem.score)
            } else if problem.upsolved {
                format!("дорешено {}", problem.score)
            } else {
                "—".to_string()
            };
            println!("  {}. {} [{}]", problem.short, problem.long, status);
        }
    }
    Ok(())
}

async fn submissions(
    paths: &Paths,
    config: &Config,
    course: &str,
    filter: &str,
    contest: Option<i64>,
    json_output: bool,
) -> Result<()> {
    let contest_id = resolve_contest(course, filter, contest).await?;
    let client = ejudge_client(paths, &config.account.profile, contest_id)
        .await
        .context("ejudge auth required: run `tgen auth login` or set TGEN_EJUDGE_API_KEY")?;
    let runs = client.list_runs(None).await?;

    if json_output {
        print_json(&json!({ "contest_id": contest_id, "runs": runs }))?;
        return Ok(());
    }

    if runs.is_empty() {
        println!("посылок нет");
        return Ok(());
    }

    println!("{:<10} {:<6} {:<12} score", "run_id", "prob", "verdict");
    for run in runs {
        println!(
            "{:<10} {:<6} {:<12} {}",
            run.run_id,
            run.prob_id,
            run.verdict(),
            run.score
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".into())
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn show(
    paths: &Paths,
    config: &Config,
    course: &str,
    filter: &str,
    contest: Option<i64>,
    run_id: i64,
    source: bool,
    json_output: bool,
) -> Result<()> {
    let contest_id = resolve_contest(course, filter, contest).await?;
    let client = ejudge_client(paths, &config.account.profile, contest_id)
        .await
        .context("ejudge auth required: run `tgen auth login` or set TGEN_EJUDGE_API_KEY")?;
    let result = client.run_status(run_id, source).await?;

    if json_output {
        let report = if source {
            let source_text = client.view_source(run_id).await.ok();
            json!({ "status": result, "source": source_text })
        } else {
            result
        };
        print_json(&report)?;
        return Ok(());
    }

    println!("run {run_id} (contest {contest_id})");
    println!("{}", serde_json::to_string_pretty(&result)?);
    if source {
        match client.view_source(run_id).await {
            Ok(text) => {
                println!("\n--- source ---\n{text}");
            }
            Err(error) => println!("\nисточник недоступен: {error}"),
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn submit(
    paths: &Paths,
    config: &Config,
    course: &str,
    filter: &str,
    contest: Option<i64>,
    file: PathBuf,
    prob_id: Option<i64>,
    task: Option<String>,
    lang: Option<i64>,
    yes: bool,
    json_output: bool,
) -> Result<()> {
    let contest_id = resolve_contest(course, filter, contest).await?;
    let stdin_input = file.to_string_lossy() == "-";
    let source = if stdin_input {
        let mut buffer = Vec::new();
        use std::io::Read;
        std::io::stdin().read_to_end(&mut buffer)?;
        buffer
    } else {
        auth::validate_source(&file)?;
        std::fs::read(&file)?
    };
    let filename = if stdin_input {
        "stdin.cpp".to_string()
    } else {
        file.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("solution.cpp")
            .to_string()
    };

    let Some(prob_id) = prob_id else {
        bail!(
            "укажи --prob-id <N>; --task {} используется только для dry-run",
            task.as_deref().unwrap_or("<A>")
        );
    };
    let Some(lang_id) = lang else {
        bail!("укажи --lang <id> (id языка ejudge)");
    };

    if !yes {
        let report = json!({
            "ok": true,
            "dry_run": true,
            "contest_id": contest_id,
            "prob_id": prob_id,
            "lang_id": lang_id,
            "task": task,
            "file": filename,
            "bytes": source.len(),
            "message": "добавь --yes, чтобы отправить",
        });
        if json_output {
            print_json(&report)?;
        } else {
            println!(
                "dry-run: contest={contest_id} prob_id={prob_id} lang_id={lang_id} file={filename} bytes={}",
                source.len()
            );
            println!("добавь --yes, чтобы отправить");
        }
        return Ok(());
    }

    let client = ejudge_client(paths, &config.account.profile, contest_id)
        .await
        .context("ejudge auth required: run `tgen auth login` or set TGEN_EJUDGE_API_KEY")?;

    let outcome = client
        .submit(prob_id, lang_id, &filename, source)
        .await
        .context("submit to ejudge")?;
    let report = json!({
        "ok": outcome.is_success(),
        "dry_run": false,
        "contest_id": contest_id,
        "prob_id": prob_id,
        "lang_id": lang_id,
        "http_status": outcome.http_status,
        "location": outcome.location,
    });
    if json_output {
        print_json(&report)?;
    } else if outcome.is_success() {
        println!("отправлено: HTTP {}", outcome.http_status);
    } else {
        println!(
            "возможная ошибка отправки: HTTP {} — проверь ejudge",
            outcome.http_status
        );
    }
    Ok(())
}

async fn sync(
    paths: &Paths,
    config: &Config,
    course: &str,
    filter: &str,
    contest: Option<i64>,
    json_output: bool,
) -> Result<()> {
    let profile = config.account.profile.as_str();
    let db = Database::open(paths)?;
    let auth_state = AuthState::from_env_and_session_for(paths, profile);
    let login = auth_state
        .login
        .clone()
        .unwrap_or_else(|| "api-key".to_string());
    let account_id = db.ensure_account(profile, "ejudge", &login, None)?;

    let mut public_errors: Vec<serde_json::Value> = Vec::new();
    let mut contest_ids = Vec::new();

    let client = AlgoCoursesClient::new()?;
    match client.standings(course, filter).await {
        Ok(payload) => {
            db.save_standings_cache(course, filter, &payload)?;
            if !config.account.student.trim().is_empty() {
                db.observe_standings(account_id, &payload, &config.account.student, Local::now())?;
            }
            contest_ids = payload
                .contests
                .into_iter()
                .map(|contest| contest.contest_id)
                .collect();
            contest_ids.sort_unstable();
        }
        Err(error) => {
            if contest.is_none() {
                public_errors.push(json!({ "source": "standings", "error": error.to_string() }));
            }
        }
    }

    if let Some(contest) = contest {
        contest_ids = vec![contest];
    }

    match client.deadlines(course).await {
        Ok(deadlines) => {
            let saved = db.save_deadlines(course, &deadlines)?;
            if !json_output {
                println!("deadlines: {saved} saved");
            }
        }
        Err(error) => {
            public_errors.push(json!({ "source": "deadlines", "error": error.to_string() }));
            if !json_output {
                eprintln!("warning: deadlines not synced: {error}");
            }
        }
    }

    if !auth_state.is_authenticated() {
        let report = json!({
            "ok": true,
            "auth_required": true,
            "account_id": account_id,
            "profile": profile,
            "contests": contest_ids,
            "runs": 0,
            "errors": public_errors,
            "message": "public standings/deadlines synced; ejudge auth is required for runs",
        });
        if json_output {
            print_json(&report)?;
        } else {
            println!("public standings/deadlines synced");
            println!(
                "ejudge auth required for runs: tgen auth login --contest 25010 \
                 или TGEN_EJUDGE_API_KEY"
            );
        }
        return Ok(());
    }

    if contest_ids.is_empty() {
        bail!("в таблице нет контестов; укажи --contest");
    }

    let mut total = 0usize;
    let mut per_contest = Vec::new();
    let mut errors = public_errors;
    for contest_id in contest_ids {
        let client = match ejudge_client_for_sync(paths, profile, contest_id).await {
            Ok(client) => client,
            Err(error) => {
                errors.push(json!({ "contest_id": contest_id, "error": error.to_string() }));
                if !json_output {
                    eprintln!("contest {contest_id}: auth error: {error}");
                }
                continue;
            }
        };
        match client.list_runs(None).await {
            Ok(runs) => {
                let count = db.upsert_runs(account_id, contest_id, &runs)?;
                total += count;
                per_contest.push(json!({ "contest_id": contest_id, "runs": count }));
                if !json_output {
                    println!("contest {contest_id}: {count} runs");
                }
            }
            Err(error) => {
                errors.push(json!({ "contest_id": contest_id, "error": error.to_string() }));
                if !json_output {
                    eprintln!("contest {contest_id}: {error}");
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    let today = Local::now().date_naive();
    let streak = db.streak(account_id, today)?;
    let report = json!({
        "ok": true,
        "auth_required": false,
        "account_id": account_id,
        "profile": profile,
        "contests": per_contest,
        "runs": total,
        "errors": errors,
        "streak": streak,
    });

    if json_output {
        print_json(&report)?;
    } else {
        println!(
            "synced {total} runs into {}",
            paths.database_file().display()
        );
        println!(
            "streak: current={}, max={}, active_days={}",
            streak.current, streak.max, streak.active_days
        );
        if !errors.is_empty() {
            eprintln!("{} contest(s) failed; see --json", errors.len());
        }
    }
    Ok(())
}

async fn day(
    paths: &Paths,
    config: &Config,
    course: &str,
    filter: &str,
    date: String,
    in_contest: bool,
    json_output: bool,
) -> Result<()> {
    let date = NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .with_context(|| format!("invalid date {date:?}; expected YYYY-MM-DD"))?;
    let profile = config.account.profile.as_str();
    let login = AuthState::from_env_and_session_for(paths, profile)
        .login
        .unwrap_or_else(|| "local".to_string());
    let db = Database::open(paths)?;
    let account_id = db.ensure_account(profile, "ejudge", &login, None)?;
    let payload = match db.load_standings_cache(course, filter)? {
        Some(payload) => payload,
        None => AlgoCoursesClient::new()?.standings(course, filter).await?,
    };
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

    if json_output {
        print_json(&json!({
            "ok": true,
            "date": date,
            "in_contest": in_contest,
            "tasks": tasks,
        }))?;
        return Ok(());
    }

    println!("{date}: {} задач", tasks.len());
    for task in tasks {
        let status = if task["in_contest"].as_bool() == Some(true) {
            "в туре"
        } else if task["upsolved"].as_bool() == Some(true) {
            "дорешка"
        } else {
            "—"
        };
        println!(
            "  {} • {}. {} • {} • {}",
            task["contest_name"].as_str().unwrap_or("?"),
            task["short"].as_str().unwrap_or("?"),
            task["long"].as_str().unwrap_or(""),
            status,
            task["score"].as_i64().unwrap_or(0),
        );
    }
    Ok(())
}

fn activity(paths: &Paths, config: &Config, days: u32, json_output: bool) -> Result<()> {
    let profile = config.account.profile.as_str();
    let auth_state = AuthState::from_env_and_session_for(paths, profile);
    let login = auth_state
        .login
        .clone()
        .unwrap_or_else(|| "local".to_string());
    let db = Database::open(paths)?;
    let account_id = db.ensure_account(profile, "ejudge", &login, None)?;
    let activity = db.daily_activity(account_id, days)?;
    let today = Local::now().date_naive();
    let streak = db.streak(account_id, today)?;

    if json_output {
        print_json(&json!({
            "ok": true,
            "account_id": account_id,
            "days": days,
            "activity": activity,
            "streak": streak,
        }))?;
        return Ok(());
    }

    println!(
        "streak: current={}, max={}, active_days={}, tracked_solved={}, total_solved={}",
        streak.current, streak.max, streak.active_days, streak.tracked_solved, streak.total_solved
    );
    if activity.is_empty() {
        println!("нет данных: выполни `tgen sync`");
        return Ok(());
    }
    for day in activity {
        let bar = "█".repeat(day.solved.min(40) as usize);
        println!(
            "{}  {:>2} solved  {:>2} attempts  {}",
            day.date, day.solved, day.attempts, bar
        );
    }
    Ok(())
}

fn streak(paths: &Paths, config: &Config, json_output: bool) -> Result<()> {
    let profile = config.account.profile.as_str();
    let auth_state = AuthState::from_env_and_session_for(paths, profile);
    let login = auth_state
        .login
        .clone()
        .unwrap_or_else(|| "local".to_string());
    let db = Database::open(paths)?;
    let account_id = db.ensure_account(profile, "ejudge", &login, None)?;
    let today = Local::now().date_naive();
    let streak = db.streak(account_id, today)?;

    if json_output {
        print_json(&json!({ "ok": true, "account_id": account_id, "streak": streak }))?;
    } else {
        println!(
            "current={}, max={}, active_days={}, tracked_solved={}, total_solved={}, last_active={}",
            streak.current,
            streak.max,
            streak.active_days,
            streak.tracked_solved,
            streak.total_solved,
            streak
                .last_active
                .map(|date| date.to_string())
                .unwrap_or_else(|| "-".to_string())
        );
    }
    Ok(())
}

async fn auth_command(
    paths: &Paths,
    config: &Config,
    command: AuthCommand,
    json_output: bool,
) -> Result<()> {
    let profile = config.account.profile.as_str();
    match command {
        AuthCommand::Status => {
            let state = AuthState::from_env_and_session_for(paths, profile);
            let keyring_api_key = auth::keyring_load(profile, auth::KIND_API_KEY)
                .ok()
                .flatten()
                .is_some();
            let keyring_session = auth::load_keyring_session(profile, None)
                .ok()
                .flatten()
                .is_some();
            let report = json!({
                "authenticated": state.is_authenticated(),
                "method": state.summary(),
                "login": state.login,
                "has_password": state.has_password,
                "has_api_key": state.has_api_key,
                "has_session": state.has_session,
                "has_keyring_sid": state.has_keyring_sid,
                "keyring_available": auth::keyring_available(),
                "keyring_api_key": keyring_api_key,
                "keyring_sid": keyring_session,
                "keyring_session": keyring_session,
                "session_path": auth::session_path(paths),
            });
            if json_output {
                print_json(&report)?;
            } else {
                println!("auth: {}", state.summary());
                println!("authenticated: {}", state.is_authenticated());
                println!("keyring: {}", auth::keyring_available());
                println!("keyring api key: {keyring_api_key}");
                println!("keyring sid: {keyring_session}");
                println!("session: {}", auth::session_path(paths).display());
            }
            Ok(())
        }
        AuthCommand::Login {
            contest,
            login,
            insecure_store,
        } => {
            let contest_id = contest
                .or_else(|| {
                    std::env::var(auth::ENV_CONTEST)
                        .ok()
                        .and_then(|value| value.parse().ok())
                })
                .context("укажи --contest <id> или TGEN_EJUDGE_CONTEST")?;
            let login = login
                .or_else(|| std::env::var(auth::ENV_LOGIN).ok())
                .context("укажи --login или TGEN_EJUDGE_LOGIN")?;
            let password = match std::env::var(auth::ENV_PASSWORD) {
                Ok(value) if !value.is_empty() => value,
                _ => rpassword::prompt_password("ejudge password: ")?,
            };

            let client = EjudgeClient::new(contest_id)?;
            let result = client.login_json(&login, &password).await?;
            let display = result
                .user_name
                .clone()
                .unwrap_or_else(|| result.user_login.clone());
            println!(
                "ok: {} (user_id={}, contest={})",
                display, result.user_id, result.contest_id
            );

            if insecure_store {
                let session = Session::from_login(&result);
                // A keyring session would win over the file in ejudge_client;
                // remove it so the explicitly requested file store is used.
                let _ = auth::delete_keyring_session(profile);
                auth::save_session_insecure(paths, &session)?;
                println!(
                    "warning: SID сохранён в {} (0600). Для продакшена используй keyring/API key.",
                    auth::session_path(paths).display()
                );
            } else if auth::keyring_available() {
                let session = Session::from_login(&result);
                match auth::store_keyring_session(profile, &session) {
                    Ok(()) => println!("SID сохранён в keyring (profile {profile})"),
                    Err(error) => eprintln!(
                        "warning: не удалось сохранить SID в keyring: {error}. \
                         Используй --insecure-store только если доверяешь машине."
                    ),
                }
            } else {
                println!(
                    "keyring недоступен. SID не сохранён. \
                     Задай TGEN_EJUDGE_API_KEY или используй --insecure-store."
                );
            }
            Ok(())
        }
        AuthCommand::ApiKey {
            token,
            contest,
            delete,
        } => {
            if delete {
                let removed = auth::delete_keyring_api_keys(profile)?;
                println!(
                    "{}",
                    if removed {
                        "API key удалён из keyring"
                    } else {
                        "API key не найден в keyring"
                    }
                );
                return Ok(());
            }
            if !auth::keyring_available() {
                bail!(
                    "keyring недоступен; задай TGEN_EJUDGE_API_KEY в окружении \
                     или используй --insecure-store для SID"
                );
            }
            let token = match token {
                Some(token) => token,
                None => std::env::var(auth::ENV_API_KEY)
                    .ok()
                    .filter(|value| !value.is_empty())
                    .map_or_else(|| rpassword::prompt_password("ejudge API key: "), Ok)?,
            };
            let token = token.trim();
            if token.is_empty() {
                bail!("пустой API key");
            }
            auth::store_keyring_api_key(profile, contest, token)?;
            println!("API key сохранён в keyring (profile {profile})");
            Ok(())
        }
        AuthCommand::CreateApiKey {
            contest,
            duration,
            show,
        } => {
            let contest_id = contest
                .or_else(|| {
                    std::env::var(auth::ENV_CONTEST)
                        .ok()
                        .and_then(|value| value.parse().ok())
                })
                .context("укажи --contest <id> или TGEN_EJUDGE_CONTEST")?;
            let duration = parse_duration(&duration)?;
            let session = auth::load_keyring_session(profile, Some(contest_id))?
                .or(auth::load_session(paths)?)
                .context(
                    "нужна SID-сессия: выполни `tgen auth login --contest <id>` \
                     (API key нельзя создать с помощью другого API key)",
                )?;
            if !auth::keyring_available() {
                bail!(
                    "keyring недоступен; сначала настрой Secret Service/Keychain, \
                     иначе созданный ключ будет негде хранить"
                );
            }
            let client =
                EjudgeClient::with_session(contest_id, session.sid.clone(), session.ejsid.clone())?;
            let created = client.create_api_key(duration).await?;
            auth::store_keyring_api_key(profile, Some(contest_id), &created.token)?;
            println!(
                "API key создан и сохранён в keyring (profile {profile}, contest {contest_id})"
            );
            if show {
                println!("token: {}", created.token);
            } else {
                let prefix: String = created.token.chars().take(6).collect();
                println!("token: {prefix}… (скрыт, используй --show)");
            }
            println!("secret показан ejudge только один раз и не сохранён");
            Ok(())
        }
        AuthCommand::Logout => {
            let removed_file = auth::clear_session(paths)?;
            let removed_key = auth::delete_keyring_api_keys(profile)?;
            let removed_sid = auth::delete_keyring_session(profile)?;
            println!(
                "file session: {}, api key: {}, sid: {}",
                if removed_file { "removed" } else { "none" },
                if removed_key { "removed" } else { "none" },
                if removed_sid { "removed" } else { "none" }
            );
            Ok(())
        }
    }
}

async fn daemon_command(paths: &Paths, command: DaemonCommand, _json_output: bool) -> Result<()> {
    #[cfg(unix)]
    {
        match command {
            DaemonCommand::Ensure => {
                let socket = paths.socket_file();
                if tokio::net::UnixStream::connect(&socket).await.is_ok() {
                    println!("daemon already running: {}", socket.display());
                    return Ok(());
                }
                if ensure_systemd(paths)? {
                    println!("daemon enabled via systemd: {}", socket.display());
                    return Ok(());
                }
                let exe = std::env::current_exe()?;
                let sibling = exe.parent().map(|dir| dir.join("tgen-daemon"));
                let daemon = sibling
                    .filter(|path| path.exists())
                    .unwrap_or_else(|| std::path::PathBuf::from("tgen-daemon"));
                let mut detached = std::process::Command::new("setsid");
                detached
                    .arg("-f")
                    .arg(&daemon)
                    .arg("run")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                if detached.spawn().is_err() {
                    std::process::Command::new(&daemon)
                        .arg("run")
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                        .with_context(|| format!("start {}", daemon.display()))?;
                }
                for _ in 0..20 {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    if tokio::net::UnixStream::connect(&socket).await.is_ok() {
                        println!("daemon started: {}", socket.display());
                        return Ok(());
                    }
                }
                bail!("daemon did not start; check tgen-daemon manually")
            }
            DaemonCommand::Status => {
                let exe = std::env::current_exe()?;
                let sibling = exe.parent().map(|dir| dir.join("tgen-daemon"));
                let daemon = sibling
                    .filter(|path| path.exists())
                    .unwrap_or_else(|| std::path::PathBuf::from("tgen-daemon"));
                let status = std::process::Command::new(&daemon)
                    .arg("status")
                    .status()
                    .with_context(|| format!("run {}", daemon.display()))?;
                if !status.success() {
                    bail!("daemon status failed");
                }
                Ok(())
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (paths, command);
        bail!("daemon is Unix-only in the current build")
    }
}

#[cfg(target_os = "linux")]
fn ensure_systemd(paths: &Paths) -> Result<bool> {
    let socket = paths.socket_file();
    let system_running = std::process::Command::new("systemctl")
        .args(["--user", "is-system-running"])
        .output();
    if !matches!(system_running, Ok(output) if output.status.success()) {
        return Ok(false);
    }
    let exe = std::env::current_exe()?;
    let daemon = exe
        .parent()
        .map(|dir| dir.join("tgen-daemon"))
        .filter(|path| path.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("tgen-daemon"));
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            std::env::var("HOME")
                .map(std::path::PathBuf::from)
                .expect("HOME must be set")
                .join(".config")
        });
    let unit_dir = config_home.join("systemd/user");
    std::fs::create_dir_all(&unit_dir)?;
    let unit_path = unit_dir.join("tgen-daemon.service");
    let unit = format!(
        "[Unit]
Description=T-Generation Tracker daemon
Documentation=https://github.com/nevermind477/tgeneration-tracker

[Service]
Type=simple
ExecStart={} run
Restart=on-failure
RestartSec=5

[Install]
WantedBy=default.target
",
        daemon.display()
    );
    let needs_write = std::fs::read_to_string(&unit_path)
        .map(|existing| existing != unit)
        .unwrap_or(true);
    if needs_write {
        std::fs::write(&unit_path, unit)?;
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .status();
    }
    let enable = std::process::Command::new("systemctl")
        .args(["--user", "enable", "--now", "tgen-daemon.service"])
        .status()?;
    if !enable.success() {
        return Ok(false);
    }
    for _ in 0..20 {
        if socket.exists() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    let _ = std::process::Command::new("systemctl")
        .args(["--user", "restart", "tgen-daemon.service"])
        .status();
    for _ in 0..20 {
        if socket.exists() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Ok(false)
}

#[cfg(not(target_os = "linux"))]
fn ensure_systemd(_paths: &Paths) -> Result<bool> {
    Ok(false)
}

fn import_v1(
    paths: &Paths,
    config: &Config,
    v1_db: Option<PathBuf>,
    json_output: bool,
) -> Result<()> {
    let profile = config.account.profile.as_str();
    let db = Database::open(paths)?;
    let account_id = db.ensure_account(profile, "ejudge", "v1-import", None)?;
    let path = v1_db.unwrap_or_else(|| {
        std::path::PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".to_string()))
            .join(".local/share/tgeneration-tracker/tracker.db")
    });
    let imported = db
        .import_v1_solved_tasks(account_id, &path)
        .with_context(|| format!("import {}", path.display()))?;
    if json_output {
        print_json(&json!({
            "ok": true,
            "source": path,
            "imported": imported,
            "account_id": account_id,
        }))?;
    } else {
        println!(
            "imported {imported} solved tasks (dated + baseline) from {}",
            path.display()
        );
        println!("run `tgen status` or restart the daemon to refresh the heatmap");
    }
    Ok(())
}

fn print_ics(deadlines: &[tgen_core::algocourses::Deadline], course: &str) -> Result<()> {
    println!("BEGIN:VCALENDAR");
    println!("VERSION:2.0");
    println!("PRODID:-//tgen//T-Generation Tracker//RU");
    println!("CALSCALE:GREGORIAN");
    let stamp = Utc::now().format("%Y%m%dT%H%M%SZ");
    for deadline in deadlines {
        let Some(due) = deadline.due_at else { continue };
        let uid = format!(
            "tgen-{course}-{}-{}@tgen",
            deadline.contest_id,
            due.timestamp()
        );
        let summary = ics_escape(&deadline.title);
        let description = format!(
            "{} • контест {}",
            ics_escape(&deadline.due_raw),
            deadline.contest_id
        );
        println!("BEGIN:VEVENT");
        println!("UID:{uid}");
        println!("DTSTAMP:{stamp}");
        println!("DTSTART:{}", due.format("%Y%m%dT%H%M%SZ"));
        println!("SUMMARY:{summary}");
        println!("DESCRIPTION:{description}");
        println!("END:VEVENT");
    }
    println!("END:VCALENDAR");
    Ok(())
}

fn ics_escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace('\n', "\\n")
}

fn weekly(paths: &Paths, config: &Config, json_output: bool) -> Result<()> {
    let profile = config.account.profile.as_str();
    let db = Database::open(paths)?;
    let account_id = db.ensure_account(profile, "ejudge", "local", None)?;
    let today = Local::now().date_naive();
    let activity = db.daily_activity(account_id, 7)?;
    let streak = db.streak(account_id, today)?;
    let deadlines = db.upcoming_deadlines(7)?;
    let runs = db.recent_runs(account_id, 5)?;
    let solved: i64 = activity.iter().map(|day| day.solved).sum();
    let attempts: i64 = activity.iter().map(|day| day.attempts).sum();

    if json_output {
        print_json(&json!({
            "ok": true,
            "week": { "solved": solved, "attempts": attempts, "activity": activity },
            "streak": streak,
            "deadlines": deadlines,
            "recent_runs": runs,
        }))?;
        return Ok(());
    }

    println!("# Недельный отчёт T-Generation");
    println!();
    println!("- решено: {solved}");
    println!("- попыток: {attempts}");
    println!("- активных дней: {}", streak.active_days);
    println!("- streak: {} (max {})", streak.current, streak.max);
    println!();
    println!("## Дедлайны");
    if deadlines.is_empty() {
        println!("нет дедлайнов в ближайшие 7 дней");
    } else {
        for deadline in deadlines {
            println!(
                "- {} — {} ({})",
                deadline.due_at.as_deref().unwrap_or(&deadline.due_raw),
                deadline.title,
                deadline.contest_id
            );
        }
    }
    println!();
    println!("## Последние посылки");
    if runs.is_empty() {
        println!("нет данных — выполни `tgen sync`");
    } else {
        for run in runs {
            println!(
                "- run {} • contest {} • prob {} • {}",
                run.run_id, run.contest_id, run.prob_id, run.verdict
            );
        }
    }
    Ok(())
}

fn print_config(paths: &Paths, config: &Config, json_output: bool) -> Result<()> {
    if json_output {
        print_json(&json!({
            "config_path": paths.config_file(),
            "config": config,
        }))?;
    } else {
        println!("# {}", paths.config_file().display());
        print!("{}", toml::to_string_pretty(config)?);
    }
    Ok(())
}

async fn ejudge_client_for_sync(
    paths: &Paths,
    profile: &str,
    contest_id: i64,
) -> Result<EjudgeClient> {
    // For multi-contest sync, login/password is the only reliable path when
    // API keys are contest-scoped. Prefer it over a single generic key.
    if let (Ok(login), Ok(password)) = (
        std::env::var(auth::ENV_LOGIN),
        std::env::var(auth::ENV_PASSWORD),
    ) {
        let client = EjudgeClient::new(contest_id)?;
        let result = client.login_json(&login, &password).await?;
        return Ok(EjudgeClient::with_session(
            contest_id,
            result.sid,
            result.ejsid,
        )?);
    }
    ejudge_client(paths, profile, contest_id).await
}

async fn ejudge_client(paths: &Paths, profile: &str, contest_id: i64) -> Result<EjudgeClient> {
    if let Ok(token) = std::env::var(auth::ENV_API_KEY)
        && !token.is_empty()
    {
        return Ok(EjudgeClient::with_bearer(contest_id, token)?);
    }
    if let (Ok(login), Ok(password)) = (
        std::env::var(auth::ENV_LOGIN),
        std::env::var(auth::ENV_PASSWORD),
    ) {
        let client = EjudgeClient::new(contest_id)?;
        let result = client.login_json(&login, &password).await?;
        return Ok(EjudgeClient::with_session(
            contest_id,
            result.sid,
            result.ejsid,
        )?);
    }
    if let Some(token) = auth::load_keyring_api_key(profile, contest_id)? {
        return Ok(EjudgeClient::with_bearer(contest_id, token)?);
    }
    if let Some(session) = auth::load_keyring_session(profile, Some(contest_id))? {
        return Ok(EjudgeClient::with_session(
            contest_id,
            session.sid,
            session.ejsid,
        )?);
    }
    if let Some(session) = auth::load_session(paths)? {
        return Ok(EjudgeClient::with_session(
            contest_id,
            session.sid,
            session.ejsid,
        )?);
    }
    bail!("нет ejudge auth")
}

async fn resolve_contest(course: &str, filter: &str, contest: Option<i64>) -> Result<i64> {
    if let Some(contest) = contest {
        return Ok(contest);
    }
    let client = AlgoCoursesClient::new()?;
    let payload = client.standings(course, filter).await?;
    payload
        .contests
        .iter()
        .map(|contest| contest.contest_id)
        .max()
        .context("в таблице нет контестов; укажи --contest")
}

fn parse_duration(raw: &str) -> Result<i64> {
    let raw = raw.trim().to_ascii_lowercase();
    if raw == "0" || raw == "forever" || raw == "indefinite" {
        return Ok(0);
    }
    let (number, unit) = raw.split_at(
        raw.find(|ch: char| !ch.is_ascii_digit())
            .unwrap_or(raw.len()),
    );
    let value: i64 = number
        .parse()
        .with_context(|| format!("invalid duration: {raw}"))?;
    let multiplier = match unit {
        "" | "s" => 1,
        "m" => 60,
        "h" => 3_600,
        "d" => 86_400,
        "w" => 604_800,
        "y" => 31_536_000,
        _ => bail!("unknown duration unit {unit:?}; use s, m, h, d, w, y or 0"),
    };
    value
        .checked_mul(multiplier)
        .context("duration is too large")
}

fn print_json<T: Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("tgen=info,reqwest=warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
