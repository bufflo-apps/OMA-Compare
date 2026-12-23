use omacompare_core::{
    compare_folders, diff_text_files, sync_plan, sync_run, CompareResult, Criterion, Direction,
    SyncPlan, SyncReport, TextDiff, DEFAULT_EXCLUDES,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::Emitter;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Settings {
    language: String,
    theme: String,
    criterion: Criterion,
    excludes: String,
    left_folder: String,
    right_folder: String,
    left_file: String,
    right_file: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "en".into(),
            theme: "caramel".into(),
            criterion: Criterion::SizeDate,
            excludes: DEFAULT_EXCLUDES.join(", "),
            left_folder: String::new(),
            right_folder: String::new(),
            left_file: String::new(),
            right_file: String::new(),
        }
    }
}

fn settings_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/omacompare/settings.json")
}

#[tauri::command]
fn get_settings() -> Settings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[tauri::command]
fn save_settings(settings: Settings) -> Result<(), String> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn parse_excludes(text: &str) -> Vec<String> {
    text.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn expand_home(path: &str) -> PathBuf {
    let path = path.trim();
    if let Some(rest) = path.strip_prefix("~/") {
        let home = std::env::var("HOME").unwrap_or_default();
        PathBuf::from(home).join(rest)
    } else if path == "~" {
        PathBuf::from(std::env::var("HOME").unwrap_or_default())
    } else {
        PathBuf::from(path)
    }
}

#[tauri::command]
fn compare(
    left: String,
    right: String,
    criterion: Criterion,
    excludes: String,
) -> Result<CompareResult, String> {
    compare_folders(
        &expand_home(&left),
        &expand_home(&right),
        criterion,
        &parse_excludes(&excludes),
    )
}

#[tauri::command]
fn diff_text(left: String, right: String) -> Result<TextDiff, String> {
    diff_text_files(&expand_home(&left), &expand_home(&right))
}

#[tauri::command]
fn plan_sync(
    left: String,
    right: String,
    direction: Direction,
    criterion: Criterion,
    excludes: String,
) -> Result<SyncPlan, String> {
    sync_plan(
        &expand_home(&left),
        &expand_home(&right),
        direction,
        criterion,
        &parse_excludes(&excludes),
    )
}

#[derive(Clone, Serialize)]
struct SyncProgress {
    done: usize,
    total: usize,
    current: String,
}

#[tauri::command]
fn run_sync(
    app: tauri::AppHandle,
    left: String,
    right: String,
    direction: Direction,
    criterion: Criterion,
    excludes: String,
) -> Result<SyncReport, String> {
    sync_run(
        &expand_home(&left),
        &expand_home(&right),
        direction,
        criterion,
        &parse_excludes(&excludes),
        |done, total, current| {
            let _ = app.emit(
                "sync-progress",
                SyncProgress {
                    done,
                    total,
                    current: current.to_string(),
                },
            );
        },
    )
}

/// Folder/file picker via zenity or kdialog when available.
#[tauri::command]
fn pick_path(directory: bool, start: String) -> Result<Option<String>, String> {
    let start_path = expand_home(&start);
    let start_dir = if start_path.is_dir() {
        start_path.clone()
    } else {
        start_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()))
    };
    // zenity
    let mut zenity = std::process::Command::new("zenity");
    zenity.arg("--file-selection");
    if directory {
        zenity.arg("--directory");
    }
    zenity.arg(format!("--filename={}/", start_dir.display()));
    if let Ok(out) = zenity.output() {
        if out.status.success() {
            let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Ok(if picked.is_empty() {
                None
            } else {
                Some(picked)
            });
        }
        return Ok(None); // user cancelled
    }
    // kdialog
    let mut kdialog = std::process::Command::new("kdialog");
    if directory {
        kdialog.arg("--getexistingdirectory");
    } else {
        kdialog.arg("--getopenfilename");
    }
    kdialog.arg(&start_dir);
    if let Ok(out) = kdialog.output() {
        if out.status.success() {
            let picked = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Ok(if picked.is_empty() {
                None
            } else {
                Some(picked)
            });
        }
        return Ok(None);
    }
    Err("zenity/kdialog not found. Type the path directly, or install zenity.".into())
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    let target = expand_home(&path);
    if !Path::new(&target).exists() {
        return Err(format!("not found: {}", target.display()));
    }
    std::process::Command::new("xdg-open")
        .arg(&target)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            compare,
            diff_text,
            plan_sync,
            run_sync,
            pick_path,
            open_path
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Compare");
}
