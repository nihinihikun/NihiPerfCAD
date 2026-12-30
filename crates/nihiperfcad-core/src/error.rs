use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// アプリ全体で使用する構造化エラー型（握りつぶし防止・UIコピー対応）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppError {
    pub code: String,
    pub title: String,
    pub detail: String,
    pub path: Option<PathBuf>,
    pub line: Option<usize>,
    pub hint: Option<String>,
}

impl AppError {
    pub fn new(
        code: impl Into<String>,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            title: title.into(),
            detail: detail.into(),
            path: None,
            line: None,
            hint: None,
        }
    }

    pub fn with_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }

    pub fn with_line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn io(
        code: impl Into<String>,
        title: impl Into<String>,
        path: &Path,
        err: &std::io::Error,
    ) -> Self {
        Self::new(code, title, err.to_string())
            .with_path(path.to_path_buf())
            .with_hint(
                "ファイルの存在，アクセス権限，および他アプリによるロックを確認してください．",
            )
    }

    /// クリップボードコピー用の詳細エラーテキストを生成する
    pub fn to_copy_text(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!("[{}] {}\n", self.code, self.title));
        s.push_str(&format!("詳細: {}\n", self.detail));
        if let Some(path) = &self.path {
            s.push_str(&format!("対象パス: {}\n", path.display()));
        }
        if let Some(line) = self.line {
            s.push_str(&format!("行番号: {}\n", line));
        }
        if let Some(hint) = &self.hint {
            s.push_str(&format!("対処ヒント: {}\n", hint));
        }
        s
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.code, self.title, self.detail)?;
        if let Some(path) = &self.path {
            write!(f, " ({})", path.display())?;
        }
        if let Some(line) = self.line {
            write!(f, " [line {}]", line)?;
        }
        Ok(())
    }
}

impl std::error::Error for AppError {}

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub category: String,
    pub message: String,
    pub detail: Option<String>,
}

impl LogEntry {
    pub fn format_line(&self) -> String {
        match &self.detail {
            Some(d) if !d.is_empty() => format!(
                "[{}] [{}] [{}] {} | {}",
                self.timestamp,
                self.level.as_str(),
                self.category,
                self.message,
                d.replace('\n', " ")
            ),
            _ => format!(
                "[{}] [{}] [{}] {}",
                self.timestamp,
                self.level.as_str(),
                self.category,
                self.message
            ),
        }
    }
}

/// 実行ログをメモリおよび logs/nihiperfcad.log へ記録するロガー（簡易ローテーション付き）
#[derive(Debug, Clone)]
pub struct AppLogger {
    log_file: Option<PathBuf>,
    entries: Vec<LogEntry>,
    max_entries: usize,
    max_file_bytes: u64,
}

impl Default for AppLogger {
    fn default() -> Self {
        Self::new(None)
    }
}

impl AppLogger {
    pub fn new(log_file: Option<PathBuf>) -> Self {
        Self {
            log_file,
            entries: Vec::new(),
            max_entries: 1000,
            max_file_bytes: 1024 * 1024, // 1MB ローテーション
        }
    }

    pub fn set_log_file(&mut self, log_file: PathBuf) {
        self.log_file = Some(log_file);
    }

    pub fn log_file_path(&self) -> Option<&Path> {
        self.log_file.as_deref()
    }

    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    pub fn warning_and_error_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| matches!(e.level, LogLevel::Warn | LogLevel::Error))
            .count()
    }

    pub fn log(
        &mut self,
        level: LogLevel,
        category: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) {
        let now: DateTime<Local> = Local::now();
        let entry = LogEntry {
            timestamp: now.format("%Y-%m-%d %H:%M:%S").to_string(),
            level,
            category: category.into(),
            message: message.into(),
            detail,
        };
        let line = entry.format_line();
        self.entries.push(entry);
        if self.entries.len() > self.max_entries {
            let drain = self.entries.len() - self.max_entries;
            self.entries.drain(0..drain);
        }
        self.append_to_file(&line);
    }

    pub fn info(&mut self, category: impl Into<String>, message: impl Into<String>) {
        self.log(LogLevel::Info, category, message, None);
    }

    pub fn warn(
        &mut self,
        category: impl Into<String>,
        message: impl Into<String>,
        detail: Option<String>,
    ) {
        self.log(LogLevel::Warn, category, message, detail);
    }

    pub fn error(&mut self, category: impl Into<String>, err: &AppError) {
        self.log(
            LogLevel::Error,
            category,
            format!("[{}] {}", err.code, err.title),
            Some(err.to_copy_text()),
        );
    }

    pub fn export_all_text(&self) -> String {
        self.entries
            .iter()
            .map(LogEntry::format_line)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn append_to_file(&self, line: &str) {
        let Some(path) = &self.log_file else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        // サイズ超過時の世代ローテーション (.log -> .log.1 -> .log.2)
        if let Ok(meta) = fs::metadata(path)
            && meta.len() >= self.max_file_bytes
        {
            let rot2 = PathBuf::from(format!("{}.2", path.display()));
            let rot1 = PathBuf::from(format!("{}.1", path.display()));
            let _ = fs::remove_file(&rot2);
            let _ = fs::rename(&rot1, &rot2);
            let _ = fs::rename(path, &rot1);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{line}");
        }
    }
}
