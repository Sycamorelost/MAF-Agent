//! W2.6 崩溃日志(本地、自动脱敏)。
//!
//! 安装 panic hook:记录时间、位置、payload 与 backtrace 到 `<数据目录>/logs/crash.log`,
//! 随后调用原 hook 保持既有行为。所有文本落盘前经 [`crate::fs::secret_scan::redact`]
//! 脱敏,不写入任何密钥原文。

use std::io::Write;
use std::path::{Path, PathBuf};

/// 崩溃日志文件名(落在传入的日志目录下)。
pub const CRASH_FILE: &str = "crash.log";

/// 安装 panic hook;`log_dir` 通常是 `<数据目录>/logs`。
pub fn install(log_dir: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = payload_text(info.payload());
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".into());
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        if let Err(e) = write_crash(&log_dir, &payload, &location, &backtrace) {
            log::warn!("写入崩溃日志失败: {e}");
        }
        previous(info);
    }));
}

/// 提取 panic payload 的可读文本。
pub fn payload_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "非字符串 panic payload".into()
    }
}

/// 追加一条崩溃记录并返回文件路径;内容经脱敏处理。
pub fn write_crash(
    dir: &Path,
    payload: &str,
    location: &str,
    backtrace: &str,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("创建日志目录失败: {e}"))?;
    let raw = format!(
        "time: {}\nlocation: {location}\npayload: {payload}\nbacktrace:\n{backtrace}\n",
        chrono::Local::now().to_rfc3339()
    );
    let (text, _) = crate::fs::secret_scan::redact(&raw);
    let path = dir.join(CRASH_FILE);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("打开崩溃日志失败: {e}"))?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("写入崩溃日志失败: {e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ma-crash-{name}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn payload_text_reads_both_string_forms() {
        let owned: String = "boom".into();
        assert_eq!(payload_text(&owned), "boom");
        let borrowed = "bang";
        assert_eq!(payload_text(&borrowed), "bang");
        assert_eq!(payload_text(&42u8), "非字符串 panic payload");
    }

    #[test]
    fn write_crash_redacts_secrets() {
        let dir = temp("redact");
        let secret = "sk-abcdefghijklmnopqrstuvwxyz0123";
        let path = write_crash(
            &dir,
            &format!("panic with {secret}"),
            "src/main.rs:10:5",
            "backtrace token=abcdef123456",
        )
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("src/main.rs:10:5"), "{text}");
        assert!(text.contains("panic with sk-a***"), "{text}");
        assert!(text.contains("token=***"), "{text}");
        assert!(!text.contains(secret), "{text}");
        assert!(!text.contains("abcdef123456"), "{text}");
    }

    #[test]
    fn write_crash_appends() {
        let dir = temp("append");
        write_crash(&dir, "first", "a:1:1", "bt").unwrap();
        let path = write_crash(&dir, "second", "b:2:2", "bt").unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("first") && text.contains("second"), "{text}");
    }
}
