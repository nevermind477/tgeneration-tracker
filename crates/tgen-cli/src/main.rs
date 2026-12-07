use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use chrono::{Local, Utc};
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

    /// Print the resolved config.
    Config,
}

#[derive(Debug, Subcommand)]
enum AuthCommand {
    /// Show auth state without printing secrets.
    Status,
    /// Log in to ejudge and optionally store a SID session.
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
    /// Remove the stored session.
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
        Command::Deadlines { days } => deadlines(&course, days, cli.json).await,
        Command::Tasks { contest } => tasks(&course, &filter, contest, cli.json).await,
        Command::Submissions { contest } => {
            submissions(&paths, &config, &course, &filter, contest, cli.json).await
        }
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
        Command::Auth { command } => auth_command(&paths, command, cli.json).await,
        Command::Config => print_config(&paths, &config, cli.json),
    }
}

async fn doctor(paths: &Paths, config: &Config, json_output: bool) -> Result<()> {
    let auth_state = AuthState::from_env_and_session(paths);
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

    let student_name = student.unwrap_or_else(|| config.account.student.clone());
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
        "total_participants": payload.standings.len(),
        "contests": payload.contests.len(),
        "student": summary.clone(),
        "top": top,
        "history": {
            "source": if AuthState::from_env_and_session(paths).is_authenticated() {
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

async fn deadlines(course: &str, days: i64, json_output: bool) -> Result<()> {
    let client = AlgoCoursesClient::new()?;
    let deadlines = client
        .deadlines(course)
        .await
        .with_context(|| format!("fetch deadlines for {course}"))?;
    let now = Utc::now();
    let horizon = now + chrono::Duration::days(days.max(0));

    let mut upcoming: Vec<_> = deadlines
        .into_iter()
        .filter(|deadline| deadline.due_at.is_some_and(|due| due <= horizon))
        .collect();
    upcoming.sort_by_key(|deadline| deadline.due_at);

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

async fn tasks(course: &str, filter: &str, contest: Option<i64>, json_output: bool) -> Result<()> {
    let client = AlgoCoursesClient::new()?;
    let payload = client.standings(course, filter).await?;
    let contests: Vec<_> = payload
        .contests
        .into_iter()
        .filter(|item| contest.is_none_or(|id| item.contest_id == id))
        .collect();

    if json_output {
        print_json(&contests)?;
        return Ok(());
    }

    for item in contests {
        println!(
            "{} — {} ({} задач, task_number={})",
            item.contest_id,
            item.name,
            item.problems.len(),
            item.task_number
        );
        for problem in item.problems {
            println!("  {}. {}", problem.short, problem.long);
        }
    }
    Ok(())
}

async fn submissions(
    paths: &Paths,
    _config: &Config,
    course: &str,
    filter: &str,
    contest: Option<i64>,
    json_output: bool,
) -> Result<()> {
    let contest_id = resolve_contest(course, filter, contest).await?;
    let client = ejudge_client(paths, contest_id)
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
    _config: &Config,
    course: &str,
    filter: &str,
    contest: Option<i64>,
    run_id: i64,
    source: bool,
    json_output: bool,
) -> Result<()> {
    let contest_id = resolve_contest(course, filter, contest).await?;
    let client = ejudge_client(paths, contest_id)
        .context("ejudge auth required: run `tgen auth login` or set TGEN_EJUDGE_API_KEY")?;
    let result = client.run_status(run_id, source).await?;

    if json_output {
        print_json(&result)?;
        return Ok(());
    }

    println!("run {run_id} (contest {contest_id})");
    println!("{}", serde_json::to_string_pretty(&result)?);
    if source {
        println!("\nисточник: ejudge view-source пока не реализован в этой версии");
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn submit(
    paths: &Paths,
    _config: &Config,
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

    let client = ejudge_client(paths, contest_id)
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

async fn auth_command(paths: &Paths, command: AuthCommand, json_output: bool) -> Result<()> {
    match command {
        AuthCommand::Status => {
            let state = AuthState::from_env_and_session(paths);
            let report = json!({
                "authenticated": state.is_authenticated(),
                "method": state.summary(),
                "login": state.login,
                "has_password": state.has_password,
                "has_api_key": state.has_api_key,
                "has_session": state.has_session,
                "session_path": auth::session_path(paths),
            });
            if json_output {
                print_json(&report)?;
            } else {
                println!("auth: {}", state.summary());
                println!("authenticated: {}", state.is_authenticated());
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
                auth::save_session_insecure(paths, &session)?;
                println!(
                    "warning: SID сохранён в {} (0600). Для продакшена используй keyring/API key.",
                    auth::session_path(paths).display()
                );
            } else {
                println!(
                    "SID не сохранён. Используй --insecure-store или сохрани API key в keyring (Phase 2)."
                );
            }
            Ok(())
        }
        AuthCommand::Logout => {
            let removed = auth::clear_session(paths)?;
            println!(
                "{}",
                if removed {
                    "session удалена"
                } else {
                    "session не найдена"
                }
            );
            Ok(())
        }
    }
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

fn ejudge_client(paths: &Paths, contest_id: i64) -> Result<EjudgeClient> {
    if let Ok(token) = std::env::var(auth::ENV_API_KEY)
        && !token.is_empty()
    {
        return Ok(EjudgeClient::with_bearer(contest_id, token)?);
    }
    if let Some(session) = auth::load_session(paths)? {
        return Ok(EjudgeClient::with_sid(contest_id, session.sid)?);
    }
    if let (Ok(login), Ok(password)) = (
        std::env::var(auth::ENV_LOGIN),
        std::env::var(auth::ENV_PASSWORD),
    ) {
        let login = login.to_string();
        let password = password.to_string();
        // Login is async; callers cannot use this sync helper for it. Return a
        // clear instruction instead of silently failing.
        let _ = (login, password);
        bail!(
            "есть TGEN_EJUDGE_LOGIN/PASSWORD, но нужен SID: выполни `tgen auth login --contest {contest_id} --insecure-store`"
        );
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
