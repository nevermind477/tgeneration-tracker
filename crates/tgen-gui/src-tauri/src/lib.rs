use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json};
use tauri::Manager;
use tgen_core::config::Config;
use tgen_core::paths::Paths;

#[tauri::command]
async fn get_state() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let status = run_tgen(&["status", "--json"])?;
        let activity = run_tgen(&["activity", "--json", "--days", "3650"])?;
        let deadlines = run_tgen(&["deadlines", "--json", "--days", "3650"])?;
        let tasks = run_tgen(&["tasks", "--json"])?;
        let submissions =
            run_tgen(&["submissions", "--json"]).unwrap_or_else(|_| json!({"runs": []}));
        let auth = run_tgen(&["auth", "status", "--json"]).unwrap_or_else(|_| json!({}));
        let doctor = run_tgen(&["doctor", "--json"]).unwrap_or_else(|_| json!({}));
        Ok(json!({
            "doctor": doctor,
            "ok": true,
            "status": status,
            "activity": activity,
            "deadlines": deadlines,
            "tasks": tasks,
            "submissions": submissions,
            "auth": auth,
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn auth_login(contest: i64, login: String, password: String) -> Result<Value, String> {
    if contest <= 0 {
        return Err("укажи contest id".to_string());
    }
    if login.trim().is_empty() || password.is_empty() {
        return Err("укажи логин и пароль ejudge".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let contest_text = contest.to_string();
        run_tgen_text(
            &[
                "auth",
                "login",
                "--contest",
                &contest_text,
                "--login",
                login.trim(),
            ],
            &[("TGEN_EJUDGE_PASSWORD", &password)],
        )?;
        run_tgen(&["sync", "--json"])?;
        run_tgen(&["auth", "status", "--json"])
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn auth_api_key(contest: Option<i64>, token: String) -> Result<Value, String> {
    if token.trim().is_empty() {
        return Err("пустой API key".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let contest_text = contest.map(|value| value.to_string());
        let mut args = vec!["auth", "api-key"];
        if let Some(contest_text) = contest_text.as_deref() {
            args.extend(["--contest", contest_text]);
        }
        run_tgen_text(&args, &[("TGEN_EJUDGE_API_KEY", token.trim())])?;
        run_tgen(&["sync", "--json"])?;
        run_tgen(&["auth", "status", "--json"])
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn auth_logout() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        run_tgen_text(&["auth", "logout"], &[])?;
        run_tgen(&["auth", "status", "--json"])
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn show_run(contest: i64, run_id: i64, source: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let contest_text = contest.to_string();
        let run_text = run_id.to_string();
        let mut args = vec!["show", &run_text, "--contest", &contest_text, "--json"];
        if source {
            args.push("--source");
        }
        run_tgen(&args)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn submit_solution(
    contest: i64,
    prob_id: i64,
    lang: i64,
    file: String,
    yes: bool,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let contest_text = contest.to_string();
        let prob_text = prob_id.to_string();
        let lang_text = lang.to_string();
        let mut args = vec![
            "submit",
            &file,
            "--contest",
            &contest_text,
            "--prob-id",
            &prob_text,
            "--lang",
            &lang_text,
            "--json",
        ];
        if yes {
            args.push("--yes");
        }
        let output = run_tgen_text(&args, &[])?;
        Ok(json!({ "ok": true, "output": output }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn day_details(date: String, in_contest: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut args = vec!["day", "--json", "--date", &date];
        if in_contest {
            args.push("--in-contest");
        }
        run_tgen(&args)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn sync_runs() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| run_tgen(&["sync", "--json"]))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
fn save_settings(settings: Value) -> Result<Value, String> {
    let paths = Paths::new().map_err(|error| error.to_string())?;
    let mut config = Config::load(&paths).map_err(|error| error.to_string())?;
    if let Some(value) = settings.get("student").and_then(Value::as_str) {
        config.account.student = value.trim().to_string();
    }
    if let Some(value) = settings.get("course").and_then(Value::as_str)
        && !value.trim().is_empty()
    {
        config.account.course = value.trim().to_string();
    }
    if let Some(value) = settings.get("filter").and_then(Value::as_str)
        && !value.trim().is_empty()
    {
        config.account.filter = value.trim().to_string();
    }
    if let Some(value) = settings.get("heatmap_period").and_then(Value::as_str)
        && ["3m", "6m", "1y", "all"].contains(&value)
    {
        config.ui.heatmap_period = value.to_string();
    }
    if let Some(value) = settings.get("recent_runs").and_then(Value::as_u64) {
        config.ui.recent_runs = (value as u32).clamp(1, 10);
    }
    if let Some(value) = settings
        .get("refresh_interval_minutes")
        .and_then(Value::as_u64)
    {
        config.sync.refresh_interval_minutes = value.clamp(1, 1440);
    }
    if let Some(value) = settings
        .get("notifications_enabled")
        .and_then(Value::as_bool)
    {
        config.notifications.enabled = value;
    }
    if let Some(value) = settings.get("quiet_hours").and_then(Value::as_str) {
        let value = value.trim();
        config.notifications.quiet_hours = if value.is_empty() {
            None
        } else {
            Some(value.to_string())
        };
    }
    config.save(&paths).map_err(|error| error.to_string())?;
    Ok(json!({ "ok": true }))
}

#[tauri::command]
fn theme() -> Value {
    let home = std::env::var("HOME").unwrap_or_default();
    let candidates = [
        format!("{home}/.local/state/omarchy/current/theme/colors.toml"),
        format!("{home}/.config/omarchy/current/theme/colors.toml"),
    ];
    for path in candidates {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let mut colors = BTreeMap::new();
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('#') || line.is_empty() {
                    continue;
                }
                let Some((key, value)) = line.split_once('=') else {
                    continue;
                };
                let value = value.trim().trim_matches('"');
                if value.starts_with('#') {
                    colors.insert(key.trim().to_string(), value.to_string());
                }
            }
            return json!({ "colors": colors, "source": path });
        }
    }
    json!({ "colors": {}, "source": "" })
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only http(s) URLs are allowed".to_string());
    }
    #[cfg(target_os = "linux")]
    let status = Command::new("xdg-open").arg(&url).status();
    #[cfg(target_os = "macos")]
    let status = Command::new("open").arg(&url).status();
    #[cfg(target_os = "windows")]
    let status = Command::new("cmd").args(["/C", "start", "", &url]).status();
    status
        .map_err(|error| error.to_string())
        .and_then(|status| {
            if status.success() {
                Ok(())
            } else {
                Err("browser command failed".to_string())
            }
        })
}

fn run_tgen_text(args: &[&str], envs: &[(&str, &str)]) -> Result<String, String> {
    let output = Command::new(tgen_bin())
        .args(args)
        .envs(envs.iter().copied())
        .output()
        .map_err(|error| format!("cannot run tgen: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn run_tgen(args: &[&str]) -> Result<Value, String> {
    let output = Command::new(tgen_bin())
        .args(args)
        .output()
        .map_err(|error| format!("cannot run tgen: {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    serde_json::from_slice(&output.stdout).map_err(|error| format!("invalid tgen json: {error}"))
}

fn tgen_bin() -> PathBuf {
    if let Ok(explicit) = std::env::var("TGEN_CLI_PATH") {
        return PathBuf::from(explicit);
    }
    if let Some(bundled) = bundled_cli() {
        return bundled;
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("tgen");
        if sibling.exists() {
            return sibling;
        }
    }
    let data_home = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    if let Ok(data_home) = data_home {
        let installed = data_home.join("tgen/bin/tgen");
        if installed.exists() {
            return installed;
        }
    }
    PathBuf::from("tgen")
}

fn bundled_cli() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let base = exe.parent()?;
    let triple = target_triple();
    let extension = if cfg!(windows) { ".exe" } else { "" };
    let candidates = [
        base.join(format!("tgen-bundle-cli-{triple}{extension}")),
        base.join(format!("tgen-bundle-cli{extension}")),
        base.join(format!("tgen-{triple}{extension}")),
        base.join("tgen"),
        base.join("bin")
            .join(format!("tgen-bundle-cli-{triple}{extension}")),
        base.join("bin").join("tgen"),
        base.join("../bin")
            .join(format!("tgen-{triple}{extension}")),
        base.join("../bin").join("tgen"),
    ];
    candidates.into_iter().find(|path| path.exists())
}

fn target_triple() -> String {
    let arch = std::env::consts::ARCH;
    let os = std::env::consts::OS;
    match (arch, os) {
        ("x86_64", "linux") => "x86_64-unknown-linux-gnu".to_string(),
        ("aarch64", "linux") => "aarch64-unknown-linux-gnu".to_string(),
        ("x86_64", "macos") => "x86_64-apple-darwin".to_string(),
        ("aarch64", "macos") => "aarch64-apple-darwin".to_string(),
        ("x86_64", "windows") => "x86_64-pc-windows-msvc".to_string(),
        ("aarch64", "windows") => "aarch64-pc-windows-msvc".to_string(),
        _ => format!("{arch}-{os}"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("T-Generation Tracker");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            auth_login,
            auth_api_key,
            auth_logout,
            day_details,
            show_run,
            submit_solution,
            sync_runs,
            save_settings,
            theme,
            open_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
