#![windows_subsystem = "windows"]

use chrono::Local;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn now_str() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn now_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!("{ms}-{}", std::process::id())
}

fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB {
        return format!("{bytes} B");
    }
    if b < KB * KB {
        return format!("{:.1} KB", b / KB);
    }
    if b < KB * KB * KB {
        return format!("{:.1} MB", b / (KB * KB));
    }
    format!("{:.2} GB", b / (KB * KB * KB))
}

fn app_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("SmartFileSorterRs")
}

fn config_path() -> PathBuf {
    app_dir().join("config.json")
}
fn log_path() -> PathBuf {
    app_dir().join("operations.jsonl")
}

fn ensure_app_dir() -> std::io::Result<()> {
    fs::create_dir_all(app_dir())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Rule {
    id: String,
    name: String,
    enabled: bool,
    extensions: Vec<String>,
    name_contains: String,
    min_size_kb: u64,
    max_size_kb: u64,
    target: String,
}

impl Rule {
    fn matches(&self, path: &Path) -> bool {
        if !self.enabled {
            return false;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let lower = name.to_lowercase();
        // skip partial downloads
        if lower.ends_with(".tmp")
            || lower.ends_with(".crdownload")
            || lower.ends_with(".part")
            || lower.ends_with(".partial")
            || lower.ends_with(".opdownload")
        {
            return false;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        let meta = match fs::metadata(path) {
            Ok(m) if m.is_file() => m,
            _ => return false,
        };
        let size_kb = meta.len() / 1024;

        let has_any_condition = !self.extensions.is_empty()
            || !self.name_contains.trim().is_empty()
            || self.min_size_kb > 0
            || self.max_size_kb > 0;
        if !has_any_condition {
            return false;
        }

        let ext_ok = if self.extensions.is_empty() {
            true
        } else {
            self.extensions.iter().any(|e| e == &ext)
        };
        let name_ok = if self.name_contains.trim().is_empty() {
            true
        } else {
            lower.contains(&self.name_contains.trim().to_lowercase())
        };
        let min_ok = size_kb >= self.min_size_kb;
        let max_ok = self.max_size_kb == 0 || size_kb <= self.max_size_kb;
        ext_ok && name_ok && min_ok && max_ok
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Config {
    folder: String,
    watch_enabled: bool,
    rules: Vec<Rule>,
}

impl Default for Config {
    fn default() -> Self {
        let downloads = dirs::download_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            folder: downloads.to_string_lossy().to_string(),
            watch_enabled: false,
            rules: default_rules(),
        }
    }
}

fn default_rules() -> Vec<Rule> {
    vec![
        Rule {
            id: "docs".into(),
            name: "Documents".into(),
            enabled: true,
            extensions: vec![
                "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "rtf", "csv", "odt",
                "ods", "md",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            name_contains: String::new(),
            min_size_kb: 0,
            max_size_kb: 0,
            target: "Documents".into(),
        },
        Rule {
            id: "images".into(),
            name: "Images".into(),
            enabled: true,
            extensions: vec![
                "jpg", "jpeg", "png", "gif", "bmp", "webp", "svg", "heic", "tiff", "ico",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            name_contains: String::new(),
            min_size_kb: 0,
            max_size_kb: 0,
            target: "Images".into(),
        },
        Rule {
            id: "archives".into(),
            name: "Archives".into(),
            enabled: true,
            extensions: vec!["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso"]
                .into_iter()
                .map(String::from)
                .collect(),
            name_contains: String::new(),
            min_size_kb: 0,
            max_size_kb: 0,
            target: "Archives".into(),
        },
        Rule {
            id: "installers".into(),
            name: "Installers".into(),
            enabled: true,
            extensions: vec!["exe", "msi", "msix"]
                .into_iter()
                .map(String::from)
                .collect(),
            name_contains: String::new(),
            min_size_kb: 0,
            max_size_kb: 0,
            target: "Installers".into(),
        },
        Rule {
            id: "torrents".into(),
            name: "Torrents".into(),
            enabled: true,
            extensions: vec!["torrent"].into_iter().map(String::from).collect(),
            name_contains: String::new(),
            min_size_kb: 0,
            max_size_kb: 0,
            target: "Torrents".into(),
        },
        Rule {
            id: "video".into(),
            name: "Video".into(),
            enabled: true,
            extensions: vec!["mp4", "mkv", "avi", "mov", "wmv", "webm"]
                .into_iter()
                .map(String::from)
                .collect(),
            name_contains: String::new(),
            min_size_kb: 0,
            max_size_kb: 0,
            target: "Video".into(),
        },
        Rule {
            id: "audio".into(),
            name: "Audio".into(),
            enabled: true,
            extensions: vec!["mp3", "wav", "flac", "aac", "ogg", "m4a"]
                .into_iter()
                .map(String::from)
                .collect(),
            name_contains: String::new(),
            min_size_kb: 0,
            max_size_kb: 0,
            target: "Audio".into(),
        },
    ]
}

fn load_config() -> Config {
    let _ = ensure_app_dir();
    let path = config_path();
    if let Ok(data) = fs::read_to_string(&path)
        && let Ok(cfg) = serde_json::from_str::<Config>(&data)
        && !cfg.rules.is_empty()
    {
        return cfg;
    }
    Config::default()
}

fn save_config(cfg: &Config) -> Result<(), String> {
    ensure_app_dir().map_err(|e| e.to_string())?;
    let data = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(config_path(), data).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LogEntry {
    id: String,
    batch_id: String,
    time: String,
    action: String, // move | undo
    status: String, // done | error
    rule: String,
    source: String,
    target: String,
    name: String,
    #[serde(default)]
    undone: bool,
    #[serde(default)]
    error: String,
}

fn append_log(entry: &LogEntry) -> Result<(), String> {
    ensure_app_dir().map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
        .map_err(|e| e.to_string())?;
    let line = serde_json::to_string(entry).map_err(|e| e.to_string())?;
    writeln!(f, "{line}").map_err(|e| e.to_string())
}

fn read_log() -> Vec<LogEntry> {
    let path = log_path();
    let f = match fs::File::open(&path) {
        Ok(f) => f,
        Err(_) => return Vec::new(),
    };
    let reader = BufReader::new(f);
    let mut out = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }
        if let Ok(e) = serde_json::from_str::<LogEntry>(&line) {
            out.push(e);
        }
    }
    out
}

fn write_log_all(entries: &[LogEntry]) -> Result<(), String> {
    ensure_app_dir().map_err(|e| e.to_string())?;
    let mut f = fs::File::create(log_path()).map_err(|e| e.to_string())?;
    for e in entries {
        let line = serde_json::to_string(e).map_err(|e| e.to_string())?;
        writeln!(f, "{line}").map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct PlanItem {
    source: PathBuf,
    target: PathBuf,
    name: String,
    size: u64,
    rule_name: String,
}

fn unique_target_path(target: &Path) -> PathBuf {
    if !target.exists() {
        return target.to_path_buf();
    }
    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string();
    let ext = target
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{s}"))
        .unwrap_or_default();
    let parent = target
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    for i in 1..10000 {
        let cand = parent.join(format!("{stem} ({i}){ext}"));
        if !cand.exists() {
            return cand;
        }
    }
    parent.join(format!("{stem}-{}{ext}", now_id()))
}

fn is_self_path(path: &Path) -> bool {
    if let Ok(exe) = std::env::current_exe()
        && let (Ok(a), Ok(b)) = (path.canonicalize(), exe.canonicalize())
        && a == b
    {
        return true;
    }
    false
}

fn scan_folder(cfg: &Config) -> Result<Vec<PlanItem>, String> {
    let folder = PathBuf::from(cfg.folder.trim());
    if !folder.exists() {
        return Err(format!("Folder not found: {}", folder.display()));
    }
    let mut out = Vec::new();
    let entries = fs::read_dir(&folder).map_err(|e| format!("Could not read folder: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if !meta.is_file() {
            continue;
        }
        if is_self_path(&path) {
            continue;
        }
        let rule = match cfg.rules.iter().find(|r| r.matches(&path)) {
            Some(r) => r.clone(),
            None => continue,
        };
        let target_dir = folder.join(&rule.target);
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_string();
        let target = unique_target_path(&target_dir.join(&name));
        out.push(PlanItem {
            source: path,
            target,
            name,
            size: meta.len(),
            rule_name: rule.name,
        });
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

fn move_items(items: &[PlanItem]) -> (Vec<LogEntry>, Vec<String>) {
    let mut moved = Vec::new();
    let mut errors = Vec::new();
    let batch_id = now_id();
    for item in items {
        if !item.source.exists() {
            errors.push(format!("Not found: {}", item.source.display()));
            continue;
        }
        if let Some(parent) = item.target.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            errors.push(format!("{}: {e}", item.name));
            continue;
        }
        let final_target = unique_target_path(&item.target);
        match fs::rename(&item.source, &final_target).or_else(|_| {
            fs::copy(&item.source, &final_target).and_then(|_| fs::remove_file(&item.source))
        }) {
            Ok(_) => {
                let entry = LogEntry {
                    id: now_id() + "-" + &moved.len().to_string(),
                    batch_id: batch_id.clone(),
                    time: now_str(),
                    action: "move".into(),
                    status: "done".into(),
                    rule: item.rule_name.clone(),
                    source: item.source.to_string_lossy().to_string(),
                    target: final_target.to_string_lossy().to_string(),
                    name: item.name.clone(),
                    undone: false,
                    error: String::new(),
                };
                let _ = append_log(&entry);
                moved.push(entry);
            }
            Err(e) => {
                let entry = LogEntry {
                    id: now_id() + "-err-" + &errors.len().to_string(),
                    batch_id: batch_id.clone(),
                    time: now_str(),
                    action: "move".into(),
                    status: "error".into(),
                    rule: item.rule_name.clone(),
                    source: item.source.to_string_lossy().to_string(),
                    target: item.target.to_string_lossy().to_string(),
                    name: item.name.clone(),
                    undone: false,
                    error: e.to_string(),
                };
                let _ = append_log(&entry);
                errors.push(format!("{}: {e}", item.name));
            }
        }
    }
    (moved, errors)
}

fn undo_last_batch() -> (usize, Vec<String>) {
    let mut log = read_log();
    let batch_id = match log
        .iter()
        .rev()
        .find(|e| e.action == "move" && e.status == "done" && !e.undone)
    {
        Some(e) => e.batch_id.clone(),
        None => return (0, vec!["Nothing to undo".into()]),
    };
    let ids: Vec<String> = log
        .iter()
        .filter(|e| e.batch_id == batch_id && e.action == "move" && e.status == "done" && !e.undone)
        .map(|e| e.id.clone())
        .collect();
    undo_entries(&mut log, &ids)
}

fn undo_entries(log: &mut [LogEntry], ids: &[String]) -> (usize, Vec<String>) {
    let idset: BTreeSet<String> = ids.iter().cloned().collect();
    let mut undone_count = 0usize;
    let mut errors = Vec::new();
    // collect targets first
    let targets: Vec<(usize, PathBuf, PathBuf, String, String, String)> = log
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            idset.contains(&e.id) && e.action == "move" && e.status == "done" && !e.undone
        })
        .map(|(i, e)| {
            (
                i,
                PathBuf::from(&e.target),
                PathBuf::from(&e.source),
                e.name.clone(),
                e.rule.clone(),
                e.id.clone(),
            )
        })
        .collect();

    for (idx, current, original, name, rule, ref_id) in targets.into_iter().rev() {
        if !current.exists() {
            errors.push(format!("File not found for undo: {}", current.display()));
            continue;
        }
        if let Some(parent) = original.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            errors.push(format!("{name}: {e}"));
            continue;
        }
        let dest = if original.exists() {
            unique_target_path(&original)
        } else {
            original.clone()
        };
        match fs::rename(&current, &dest)
            .or_else(|_| fs::copy(&current, &dest).and_then(|_| fs::remove_file(&current)))
        {
            Ok(_) => {
                log[idx].undone = true;
                let _ = append_log(&LogEntry {
                    id: now_id() + "-undo",
                    batch_id: log[idx].batch_id.clone(),
                    time: now_str(),
                    action: "undo".into(),
                    status: "done".into(),
                    rule,
                    source: current.to_string_lossy().to_string(),
                    target: dest.to_string_lossy().to_string(),
                    name,
                    undone: false,
                    error: ref_id,
                });
                undone_count += 1;
            }
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    let _ = write_log_all(log);
    (undone_count, errors)
}

#[derive(Clone)]
struct PreviewRow {
    item: PlanItem,
    selected: bool,
}

#[derive(Clone)]
struct RuleDraft {
    id: String,
    name: String,
    enabled: bool,
    extensions: String,
    name_contains: String,
    min_size_kb: String,
    max_size_kb: String,
    target: String,
}

impl RuleDraft {
    fn from_rule(r: &Rule) -> Self {
        Self {
            id: r.id.clone(),
            name: r.name.clone(),
            enabled: r.enabled,
            extensions: r.extensions.join(", "),
            name_contains: r.name_contains.clone(),
            min_size_kb: r.min_size_kb.to_string(),
            max_size_kb: r.max_size_kb.to_string(),
            target: r.target.clone(),
        }
    }
    fn new() -> Self {
        Self {
            id: now_id(),
            name: "New rule".into(),
            enabled: true,
            extensions: String::new(),
            name_contains: String::new(),
            min_size_kb: "0".into(),
            max_size_kb: "0".into(),
            target: "Sorted".into(),
        }
    }
    fn into_rule(self) -> Rule {
        let exts = self
            .extensions
            .replace(';', ",")
            .split(',')
            .map(|s| s.trim().trim_start_matches('.').to_lowercase())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        Rule {
            id: self.id,
            name: if self.name.trim().is_empty() {
                "Rule".into()
            } else {
                self.name.trim().into()
            },
            enabled: self.enabled,
            extensions: exts,
            name_contains: self.name_contains.trim().into(),
            min_size_kb: self.min_size_kb.trim().parse().unwrap_or(0),
            max_size_kb: self.max_size_kb.trim().parse().unwrap_or(0),
            target: {
                let t = self.target.trim().replace('\\', "/");
                let t = t.trim_matches('/').to_string();
                if t.is_empty() { "Sorted".into() } else { t }
            },
        }
    }
}

struct SorterApp {
    cfg: Config,
    preview: Vec<PreviewRow>,
    log: Vec<LogEntry>,
    status: String,
    selected_rule: Option<usize>,
    editing_rule: Option<RuleDraft>,
    editing_rule_index: Option<usize>, // None = new
    watch_running: Arc<AtomicBool>,
    watch_folder: Arc<Mutex<String>>,
    watch_rx: mpsc::Receiver<String>,
    _watch_tx: mpsc::Sender<String>,
    last_watch_scan: std::time::Instant,
    _show_log: bool,
    hidden_to_tray: bool,
    // tray
    _tray_icon: Option<tray_icon::TrayIcon>,
    tray_rx: Option<mpsc::Receiver<TrayMsg>>,
}

#[derive(Debug, Clone)]
enum TrayMsg {
    Show,
    Exit,
    Scan,
    ToggleWatch,
}

impl SorterApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = load_config();
        let (tx, rx) = mpsc::channel::<String>();
        let watch_running = Arc::new(AtomicBool::new(cfg.watch_enabled));
        let watch_folder = Arc::new(Mutex::new(cfg.folder.clone()));

        // spawn watcher thread (polling)
        spawn_watcher(watch_running.clone(), watch_folder.clone(), tx.clone());

        // setup tray
        let (tray_tx, tray_rx) = mpsc::channel::<TrayMsg>();
        let tray_icon = create_tray(tray_tx).ok();

        let mut app = Self {
            cfg,
            preview: Vec::new(),
            log: read_log(),
            status: "Ready".into(),
            selected_rule: None,
            editing_rule: None,
            editing_rule_index: None,
            watch_running,
            watch_folder,
            _watch_tx: tx,
            watch_rx: rx,
            last_watch_scan: std::time::Instant::now(),
            _show_log: true,
            hidden_to_tray: false,
            _tray_icon: tray_icon,
            tray_rx: Some(tray_rx),
        };
        // initial scan
        app.scan();
        app
    }

    fn save(&mut self) {
        if let Err(e) = save_config(&self.cfg) {
            self.status = format!("Config save error: {e}");
        }
        if let Ok(mut f) = self.watch_folder.lock() {
            *f = self.cfg.folder.clone();
        }
        self.watch_running
            .store(self.cfg.watch_enabled, Ordering::Relaxed);
    }

    fn scan(&mut self) {
        match scan_folder(&self.cfg) {
            Ok(items) => {
                let count = items.len();
                self.preview = items
                    .into_iter()
                    .map(|item| PreviewRow {
                        item,
                        selected: true,
                    })
                    .collect();
                self.status = format!("Files to sort: {count}");
            }
            Err(e) => {
                self.status = e.clone();
                self.preview.clear();
            }
        }
    }

    fn move_selected(&mut self) {
        let items: Vec<PlanItem> = self
            .preview
            .iter()
            .filter(|r| r.selected)
            .map(|r| r.item.clone())
            .collect();
        if items.is_empty() {
            self.status = "No files selected to move".into();
            return;
        }
        let (moved, errors) = move_items(&items);
        let moved_sources: BTreeSet<String> = moved.iter().map(|e| e.source.clone()).collect();
        self.preview
            .retain(|r| !moved_sources.contains(&r.item.source.to_string_lossy().to_string()));
        self.log = read_log();
        self.status = if errors.is_empty() {
            format!("Moved files: {}", moved.len())
        } else {
            format!(
                "Moved: {}, errors: {}. {}",
                moved.len(),
                errors.len(),
                errors.first().cloned().unwrap_or_default()
            )
        };
    }

    fn move_all(&mut self) {
        for r in &mut self.preview {
            r.selected = true;
        }
        self.move_selected();
    }

    fn undo_last(&mut self) {
        let (n, errors) = undo_last_batch();
        self.log = read_log();
        self.status = if n > 0 {
            if errors.is_empty() {
                format!("Undone: {n}")
            } else {
                format!("Undone: {n}, errors: {}", errors.len())
            }
        } else {
            errors
                .first()
                .cloned()
                .unwrap_or_else(|| "Nothing to undo".into())
        };
        self.scan();
    }

    fn poll_watch(&mut self) {
        let mut got = false;
        while let Ok(_msg) = self.watch_rx.try_recv() {
            got = true;
        }
        // also periodic scan when watch enabled
        if self.cfg.watch_enabled && self.last_watch_scan.elapsed() > Duration::from_secs(3) {
            self.last_watch_scan = std::time::Instant::now();
            // auto-move matching files
            if let Ok(items) = scan_folder(&self.cfg)
                && !items.is_empty()
            {
                let (moved, errors) = move_items(&items);
                if !moved.is_empty() || !errors.is_empty() {
                    self.log = read_log();
                    self.status = if errors.is_empty() {
                        format!("Auto-sorted: {} moved", moved.len())
                    } else {
                        format!(
                            "Auto-sorted: {} moved, {} errors",
                            moved.len(),
                            errors.len()
                        )
                    };
                    self.scan();
                }
            }
        }
        if got && self.cfg.watch_enabled {
            // trigger a scan soon
            self.last_watch_scan = std::time::Instant::now() - Duration::from_secs(5);
        }
    }

    fn poll_tray(&mut self, ctx: &egui::Context) {
        // collect messages first
        let mut msgs = Vec::new();
        if let Some(rx) = &self.tray_rx {
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
        }
        for m in msgs {
            match m {
                TrayMsg::Show => {
                    self.hidden_to_tray = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayMsg::Exit => {
                    self.save();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                TrayMsg::Scan => {
                    self.scan();
                }
                TrayMsg::ToggleWatch => {
                    self.cfg.watch_enabled = !self.cfg.watch_enabled;
                    self.save();
                }
            }
        }
    }
}

fn spawn_watcher(running: Arc<AtomicBool>, folder: Arc<Mutex<String>>, tx: mpsc::Sender<String>) {
    thread::spawn(move || {
        let mut seen: HashMap<String, (u64, i32)> = HashMap::new();
        loop {
            thread::sleep(Duration::from_secs(2));
            if !running.load(Ordering::Relaxed) {
                seen.clear();
                continue;
            }
            let folder_path = {
                let f = folder.lock().ok();
                f.map(|s| s.clone()).unwrap_or_default()
            };
            if folder_path.trim().is_empty() {
                continue;
            }
            let dir = PathBuf::from(folder_path);
            let entries = match fs::read_dir(&dir) {
                Ok(e) => e,
                Err(_) => continue,
            };
            let mut current: HashMap<String, u64> = HashMap::new();
            for e in entries.flatten() {
                let p = e.path();
                if let Ok(m) = e.metadata()
                    && m.is_file()
                {
                    let size = m.len();
                    current.insert(p.to_string_lossy().to_string(), size);
                }
            }
            // detect stable files (size unchanged across 2 polls)
            for (path, size) in &current {
                let entry = seen.entry(path.clone()).or_insert((*size, 0));
                if entry.0 == *size {
                    entry.1 += 1;
                    if entry.1 == 2 {
                        let _ = tx.send(path.clone());
                    }
                } else {
                    *entry = (*size, 0);
                }
            }
            // remove gone
            seen.retain(|k, _| current.contains_key(k));
        }
    });
}

fn create_tray(tx: mpsc::Sender<TrayMsg>) -> Result<tray_icon::TrayIcon, String> {
    use muda::{Menu, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    let menu = Menu::new();
    let show = MenuItem::new("Show", true, None);
    let scan = MenuItem::new("Scan", true, None);
    let toggle = MenuItem::new("Toggle watch", true, None);
    let exit = MenuItem::new("Quit", true, None);
    let _ = menu.append(&show);
    let _ = menu.append(&scan);
    let _ = menu.append(&toggle);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&exit);

    let show_id = show.id().clone();
    let scan_id = scan.id().clone();
    let toggle_id = toggle.id().clone();
    let exit_id = exit.id().clone();

    // simple icon (16x16 RGBA blue)
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let i = (y * 16 + x) * 4;
            let border = x == 0 || y == 0 || x == 15 || y == 15;
            if border {
                rgba[i] = 30;
                rgba[i + 1] = 90;
                rgba[i + 2] = 180;
                rgba[i + 3] = 255;
            } else {
                rgba[i] = 60;
                rgba[i + 1] = 130;
                rgba[i + 2] = 240;
                rgba[i + 3] = 255;
            }
            if (5..=6).contains(&y) && (4..=11).contains(&x) {
                rgba[i] = 255;
                rgba[i + 1] = 255;
                rgba[i + 2] = 255;
                rgba[i + 3] = 255;
            }
            if (8..=9).contains(&y) && (4..=11).contains(&x) {
                rgba[i] = 255;
                rgba[i + 1] = 255;
                rgba[i + 2] = 255;
                rgba[i + 3] = 255;
            }
            if (11..=12).contains(&y) && (4..=9).contains(&x) {
                rgba[i] = 255;
                rgba[i + 1] = 220;
                rgba[i + 2] = 80;
                rgba[i + 3] = 255;
            }
        }
    }
    let icon = Icon::from_rgba(rgba, 16, 16).map_err(|e| e.to_string())?;

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Sift — Smart File Sorter")
        .with_icon(icon)
        .build()
        .map_err(|e| e.to_string())?;

    // menu event thread
    let rx = muda::MenuEvent::receiver().clone();
    thread::spawn(move || {
        loop {
            if let Ok(ev) = rx.recv() {
                if ev.id == show_id {
                    let _ = tx.send(TrayMsg::Show);
                } else if ev.id == scan_id {
                    let _ = tx.send(TrayMsg::Scan);
                } else if ev.id == toggle_id {
                    let _ = tx.send(TrayMsg::ToggleWatch);
                } else if ev.id == exit_id {
                    let _ = tx.send(TrayMsg::Exit);
                }
            }
        }
    });

    Ok(tray)
}

impl eframe::App for SorterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_watch();
        self.poll_tray(ctx);

        // handle close -> hide to tray
        if ctx.input(|i| i.viewport().close_requested()) {
            if self._tray_icon.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hidden_to_tray = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                self.save();
            } else {
                self.save();
            }
        }

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("SIFT")
                        .color(egui::Color32::from_rgb(0xdd, 0x6a, 0x1f))
                        .strong()
                        .size(18.0),
                );
                ui.label(
                    egui::RichText::new("  smart file sorter")
                        .color(egui::Color32::from_rgb(0xa1, 0xa1, 0xa1))
                        .size(13.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let watch = self.cfg.watch_enabled;
                    let (dot, color) = if watch {
                        ("● watching", egui::Color32::from_rgb(0x3c, 0xa3, 0x70))
                    } else {
                        ("○ idle", egui::Color32::from_rgb(0xa1, 0xa1, 0xa1))
                    };
                    ui.label(egui::RichText::new(dot).color(color).small());
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Folder").color(egui::Color32::from_rgb(0xa1, 0xa1, 0xa1)),
                );
                let resp =
                    ui.add(egui::TextEdit::singleline(&mut self.cfg.folder).desired_width(460.0));
                if resp.changed()
                    && let Ok(mut f) = self.watch_folder.lock()
                {
                    *f = self.cfg.folder.clone();
                }
                if ui.button("Browse...").clicked()
                    && let Some(p) = rfd::FileDialog::new().pick_folder()
                {
                    self.cfg.folder = p.to_string_lossy().to_string();
                    self.save();
                }
                if ui.button("Open").clicked() {
                    let _ = std::process::Command::new("explorer")
                        .arg(&self.cfg.folder)
                        .spawn();
                }
                let mut watch = self.cfg.watch_enabled;
                if ui.checkbox(&mut watch, "Watch folder").changed() {
                    self.cfg.watch_enabled = watch;
                    self.save();
                    self.status = if watch {
                        "Watching enabled".into()
                    } else {
                        "Watching disabled".into()
                    };
                }
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui.button("Scan (preview)").clicked() {
                    self.scan();
                }
                let primary = egui::Button::new(
                    egui::RichText::new("Move selected")
                        .color(egui::Color32::WHITE)
                        .strong(),
                )
                .fill(egui::Color32::from_rgb(0xdd, 0x6a, 0x1f));
                if ui.add(primary).clicked() {
                    self.move_selected();
                    self.save();
                }
                if ui.button("Move all").clicked() {
                    self.move_all();
                    self.save();
                }
                if ui.button("Undo last").clicked() {
                    self.undo_last();
                }
                if ui.button("Open settings folder").clicked() {
                    let _ = ensure_app_dir();
                    let _ = std::process::Command::new("explorer")
                        .arg(app_dir())
                        .spawn();
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(&self.status)
                        .color(egui::Color32::from_rgb(0xa1, 0xa1, 0xa1)),
                );
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(format!("Config: {}", config_path().display()));
                ui.separator();
                ui.label("Closing the window minimizes to tray (when available).");
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.columns(2, |cols| {
                // Rules
                cols[0].heading("Rules");
                cols[0].horizontal(|ui| {
                    if ui.button("Add").clicked() {
                        self.editing_rule = Some(RuleDraft::new());
                        self.editing_rule_index = None;
                    }
                    if ui.button("Edit").clicked()
                        && let Some(i) = self.selected_rule
                        && let Some(r) = self.cfg.rules.get(i)
                    {
                        self.editing_rule = Some(RuleDraft::from_rule(r));
                        self.editing_rule_index = Some(i);
                    }
                    if ui.button("Delete").clicked()
                        && let Some(i) = self.selected_rule
                        && i < self.cfg.rules.len()
                    {
                        self.cfg.rules.remove(i);
                        self.selected_rule = None;
                        self.save();
                    }
                    if ui.button("Enable/Disable").clicked()
                        && let Some(i) = self.selected_rule
                        && let Some(r) = self.cfg.rules.get_mut(i)
                    {
                        r.enabled = !r.enabled;
                        self.save();
                    }
                });
                cols[0].horizontal(|ui| {
                    if ui.button("Up").clicked()
                        && let Some(i) = self.selected_rule
                        && i > 0
                    {
                        self.cfg.rules.swap(i, i - 1);
                        self.selected_rule = Some(i - 1);
                        self.save();
                    }
                    if ui.button("Down").clicked()
                        && let Some(i) = self.selected_rule
                        && i + 1 < self.cfg.rules.len()
                    {
                        self.cfg.rules.swap(i, i + 1);
                        self.selected_rule = Some(i + 1);
                        self.save();
                    }
                    if ui.button("Reset defaults").clicked() {
                        self.cfg.rules = default_rules();
                        self.selected_rule = None;
                        self.save();
                    }
                });

                let mut to_select: Option<usize> = self.selected_rule;
                egui::ScrollArea::vertical()
                    .id_salt("rules")
                    .max_height(260.0)
                    .show(&mut cols[0], |ui| {
                        for (i, r) in self.cfg.rules.iter().enumerate() {
                            let label = format!(
                                "{} [{}] -> {}{}",
                                if r.enabled { "[x]" } else { "[ ]" },
                                r.name,
                                r.target,
                                if r.extensions.is_empty() {
                                    String::new()
                                } else {
                                    format!("  ({})", r.extensions.join(","))
                                }
                            );
                            let sel = self.selected_rule == Some(i);
                            if ui.selectable_label(sel, label).clicked() {
                                to_select = Some(i);
                            }
                            ui.small(format!(
                                "   name contains: '{}', size KB: {}..{}",
                                r.name_contains,
                                r.min_size_kb,
                                if r.max_size_kb == 0 {
                                    "∞".into()
                                } else {
                                    r.max_size_kb.to_string()
                                }
                            ));
                        }
                    });
                self.selected_rule = to_select;

                // Preview
                cols[1].heading("Move preview");
                cols[1].label("Select files, then click Move selected.");
                egui::ScrollArea::vertical()
                    .id_salt("preview")
                    .max_height(300.0)
                    .show(&mut cols[1], |ui| {
                        for row in &mut self.preview {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut row.selected, "");
                                ui.label(&row.item.name);
                                ui.small(format!("({})", human_size(row.item.size)));
                                ui.small("=>");
                                ui.small(format!(
                                    "[{}] {}",
                                    row.item.rule_name,
                                    row.item.target.display()
                                ));
                            });
                        }
                        if self.preview.is_empty() {
                            ui.label("No files to sort.");
                        }
                    });
            });

            ui.separator();
            ui.horizontal(|ui| {
                ui.heading("Activity log");
                if ui.button("Refresh").clicked() {
                    self.log = read_log();
                }
                if ui.button("Undo last").clicked() {
                    self.undo_last();
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("log")
                .max_height(220.0)
                .show(ui, |ui| {
                    let show_n = 200usize;
                    let start = self.log.len().saturating_sub(show_n);
                    for e in self.log[start..].iter().rev() {
                        let status = if e.undone {
                            "undone"
                        } else if e.status == "done" {
                            "ok"
                        } else {
                            "error"
                        };
                        ui.horizontal(|ui| {
                            ui.small(&e.time);
                            ui.small(if e.action == "move" { "moved" } else { "undo" });
                            ui.small(&e.name);
                            ui.small(format!("[{}]", e.rule));
                            ui.small("->");
                            ui.small(&e.target);
                            ui.small(status);
                        });
                    }
                    if self.log.is_empty() {
                        ui.label("Log is empty.");
                    }
                });
        });

        // Rule editor window
        if let Some(mut draft) = self.editing_rule.clone() {
            let mut open = true;
            let mut save_clicked = false;
            let mut cancel_clicked = false;
            egui::Window::new("Rule")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::Grid::new("rule_grid")
                        .num_columns(2)
                        .spacing([10.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Name:");
                            ui.text_edit_singleline(&mut draft.name);
                            ui.end_row();
                            ui.label("Extensions (comma-separated):");
                            ui.text_edit_singleline(&mut draft.extensions);
                            ui.end_row();
                            ui.label("Name contains:");
                            ui.text_edit_singleline(&mut draft.name_contains);
                            ui.end_row();
                            ui.label("Min size (KB, 0 = none):");
                            ui.text_edit_singleline(&mut draft.min_size_kb);
                            ui.end_row();
                            ui.label("Max size (KB, 0 = none):");
                            ui.text_edit_singleline(&mut draft.max_size_kb);
                            ui.end_row();
                            ui.label("Target folder:");
                            ui.text_edit_singleline(&mut draft.target);
                            ui.end_row();
                        });
                    ui.checkbox(&mut draft.enabled, "Rule enabled");
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            save_clicked = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel_clicked = true;
                        }
                    });
                });
            if save_clicked {
                let rule = draft.into_rule();
                if let Some(i) = self.editing_rule_index {
                    if i < self.cfg.rules.len() {
                        self.cfg.rules[i] = rule;
                    }
                } else {
                    self.cfg.rules.push(rule);
                }
                self.editing_rule = None;
                self.editing_rule_index = None;
                self.save();
            } else if cancel_clicked || !open {
                self.editing_rule = None;
                self.editing_rule_index = None;
            } else {
                self.editing_rule = Some(draft);
            }
        }

        // periodic repaint for watcher/tray
        ctx.request_repaint_after(Duration::from_secs(2));
    }
}

fn apply_anclav_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    // Anclav Carbon palette
    let bg = egui::Color32::from_rgb(0x14, 0x14, 0x14);
    let bg_deep = egui::Color32::from_rgb(0x08, 0x08, 0x08);
    let field = egui::Color32::from_rgb(0x1e, 0x1e, 0x1e);
    let popup = egui::Color32::from_rgb(0x1b, 0x1b, 0x1b);
    let hover = egui::Color32::from_rgb(0x26, 0x26, 0x26);
    let border = egui::Color32::from_rgb(0x38, 0x38, 0x38);
    let border_subtle = egui::Color32::from_rgb(0x26, 0x26, 0x26);
    let fg = egui::Color32::from_rgb(0xed, 0xed, 0xed);
    let fg_muted = egui::Color32::from_rgb(0xa1, 0xa1, 0xa1);
    let accent = egui::Color32::from_rgb(0xdd, 0x6a, 0x1f);
    let accent_hover = egui::Color32::from_rgb(0xe8, 0x7a, 0x30);
    let accent_active = egui::Color32::from_rgb(0xc4, 0x5a, 0x14);
    let _ = (accent_hover,);

    v.override_text_color = Some(fg);
    v.panel_fill = bg;
    v.window_fill = popup;
    v.extreme_bg_color = bg_deep;
    v.faint_bg_color = field;
    v.code_bg_color = bg_deep;

    v.widgets.noninteractive.bg_fill = bg;
    v.widgets.noninteractive.weak_bg_fill = bg;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, border_subtle);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, fg_muted);
    v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);

    v.widgets.inactive.bg_fill = field;
    v.widgets.inactive.weak_bg_fill = field;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, border);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, fg);
    v.widgets.inactive.corner_radius = egui::CornerRadius::same(6);

    v.widgets.hovered.bg_fill = hover;
    v.widgets.hovered.weak_bg_fill = hover;
    v.widgets.hovered.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x55, 0x55, 0x55));
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, fg);
    v.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
    v.widgets.hovered.expansion = 1.0;

    v.widgets.active.bg_fill = accent_active;
    v.widgets.active.weak_bg_fill = accent_active;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, accent);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
    v.widgets.active.corner_radius = egui::CornerRadius::same(6);

    v.widgets.open.bg_fill = hover;
    v.widgets.open.weak_bg_fill = hover;
    v.widgets.open.bg_stroke = egui::Stroke::new(1.0_f32, border);
    v.widgets.open.fg_stroke = egui::Stroke::new(1.0_f32, fg);
    v.widgets.open.corner_radius = egui::CornerRadius::same(6);

    v.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(0xdd, 0x6a, 0x1f, 45);
    v.selection.stroke = egui::Stroke::new(1.0_f32, accent);

    v.hyperlink_color = accent;
    v.warn_fg_color = egui::Color32::from_rgb(0xf5, 0xa6, 0x23);
    v.error_fg_color = egui::Color32::from_rgb(0xcf, 0x4a, 0x44);

    v.window_corner_radius = egui::CornerRadius::same(10);
    v.window_stroke = egui::Stroke::new(1.0_f32, border_subtle);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: egui::Color32::from_black_alpha(80),
    };
    v.popup_shadow = v.window_shadow;
    v.striped = false;
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(12);
    style.spacing.indent = 16.0;
    ctx.set_style(style);
}

fn main() -> eframe::Result<()> {
    let _ = ensure_app_dir();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([980.0, 640.0])
            .with_title("Sift"),
        ..Default::default()
    };
    eframe::run_native(
        "Sift",
        options,
        Box::new(|cc| {
            apply_anclav_theme(&cc.egui_ctx);
            Ok(Box::new(SorterApp::new(cc)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("sfsrs_test_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn rule_matches_extension() {
        let dir = temp_dir("ext");
        let file = dir.join("photo.JPG");
        fs::write(&file, b"123").unwrap();
        let rule = Rule {
            id: "r1".into(),
            name: "Images".into(),
            enabled: true,
            extensions: vec!["jpg".into(), "png".into()],
            name_contains: String::new(),
            min_size_kb: 0,
            max_size_kb: 0,
            target: "Images".into(),
        };
        assert!(rule.matches(&file));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rule_respects_size_and_name() {
        let dir = temp_dir("size");
        let file = dir.join("report_2026.pdf");
        fs::write(&file, vec![0u8; 2048]).unwrap(); // 2 KB
        let rule = Rule {
            id: "r2".into(),
            name: "BigDocs".into(),
            enabled: true,
            extensions: vec!["pdf".into()],
            name_contains: "report".into(),
            min_size_kb: 1,
            max_size_kb: 10,
            target: "Docs".into(),
        };
        assert!(rule.matches(&file));
        let rule_too_big = Rule {
            max_size_kb: 1,
            ..rule.clone()
        };
        assert!(!rule_too_big.matches(&file));
        let rule_wrong_name = Rule {
            name_contains: "invoice".into(),
            ..rule.clone()
        };
        assert!(!rule_wrong_name.matches(&file));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_and_move_and_undo() {
        let dir = temp_dir("flow");
        let src_file = dir.join("song.mp3");
        fs::write(&src_file, b"sound").unwrap();
        let cfg = Config {
            folder: dir.to_string_lossy().to_string(),
            watch_enabled: false,
            rules: vec![Rule {
                id: "a".into(),
                name: "Audio".into(),
                enabled: true,
                extensions: vec!["mp3".into()],
                name_contains: String::new(),
                min_size_kb: 0,
                max_size_kb: 0,
                target: "Audio".into(),
            }],
        };
        let plan = scan_folder(&cfg).unwrap();
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0].name, "song.mp3");

        let (moved, errors) = move_items(&plan);
        assert!(errors.is_empty());
        assert_eq!(moved.len(), 1);
        assert!(!src_file.exists());
        assert!(dir.join("Audio").join("song.mp3").exists());

        // undo
        let mut log = read_log();
        let ids: Vec<String> = moved.iter().map(|e| e.id.clone()).collect();
        let (n, undo_errs) = undo_entries(&mut log, &ids);
        assert_eq!(n, 1);
        assert!(undo_errs.is_empty());
        assert!(src_file.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unique_target_path_adds_suffix() {
        let dir = temp_dir("uniq");
        let p = dir.join("file.txt");
        fs::write(&p, b"a").unwrap();
        let p2 = unique_target_path(&p);
        assert_ne!(p2, p);
        assert!(
            p2.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("file (1)")
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
