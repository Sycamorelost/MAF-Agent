//! W2.6 诊断包(本地、自动脱敏)。
//!
//! 只收集白名单内容:manifest、三份脱敏设置与 `logs/` 下文本日志(单文件取尾部 ≤512KB)。
//! 绝不包含 `secrets/`、`*.bin`、MCP 配置、附件或会话正文;所有文本落包前经
//! [`super::secret_scan::redact`] 脱敏,返回值只暴露路径/大小/文件数/脱敏次数。

use chrono::{DateTime, Local};
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};

/// 单个日志文件最多保留的尾部字节数。
pub const MAX_LOG_BYTES: usize = 512 * 1024;
/// 允许进包的白名单设置文件(都在数据目录顶层)。
pub const INCLUDED_SETTINGS: [&str; 3] = [
    "backup-settings.json",
    "encryption-settings.json",
    "memory-settings.json",
];
/// 允许进包的日志扩展名。
const LOG_EXTS: [&str; 3] = ["log", "jsonl", "txt"];

/// 诊断包结果(IPC 返回,不含任何文件内容)。
#[derive(Debug, Clone, Serialize)]
pub struct BundleReport {
    /// zip 绝对路径。
    pub path: String,
    /// zip 文件名。
    pub name: String,
    /// zip 字节数。
    pub bytes: u64,
    /// 包内文件数。
    pub files: usize,
    /// 脱敏替换次数。
    pub redactions: usize,
}

/// 诊断包目录:`<数据目录>/diagnostics`。
pub fn bundle_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("diagnostics")
}

fn read_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn log_tail(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let start = bytes.len().saturating_sub(MAX_LOG_BYTES);
    Some(String::from_utf8_lossy(&bytes[start..]).into_owned())
}

/// 收集 `logs/` 顶层的文本日志,按文件名排序,返回 `(zip 内相对名, 内容)`。
fn log_entries(data_dir: &Path) -> Vec<(String, String)> {
    let dir = data_dir.join("logs");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
        let ext = Path::new(&name)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if is_file && LOG_EXTS.contains(&ext.as_str()) {
            names.push(name);
        }
    }
    names.sort();
    names
        .into_iter()
        .filter_map(|name| log_tail(&dir.join(&name)).map(|text| (format!("logs/{name}"), text)))
        .collect()
}

/// 生成诊断包;任何文本进包前都会脱敏。
pub fn create_in(
    data_dir: &Path,
    manifest: &serde_json::Value,
    now: DateTime<Local>,
) -> Result<BundleReport, String> {
    let dir = bundle_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建诊断包目录失败: {e}"))?;
    let short = uuid::Uuid::new_v4().simple().to_string();
    let name = format!(
        "diagnostics-{}-{}.zip",
        now.format("%Y%m%d-%H%M%S"),
        &short[..6]
    );
    let path = dir.join(&name);
    let file = std::fs::File::create(&path).map_err(|e| format!("创建诊断包失败: {e}"))?;
    let mut zw = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut files = 0usize;
    let mut redactions = 0usize;

    let raw_manifest = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("序列化诊断 manifest 失败: {e}"))?;
    let mut push = |zw: &mut zip::ZipWriter<std::fs::File>,
                    inner: &str,
                    text: String,
                    files: &mut usize|
     -> Result<(), String> {
        let (clean, n) = super::secret_scan::redact(&text);
        redactions += n;
        zw.start_file(inner, opts)
            .map_err(|e| format!("写入 `{inner}` 失败: {e}"))?;
        zw.write_all(clean.as_bytes())
            .map_err(|e| format!("写入 `{inner}` 失败: {e}"))?;
        *files += 1;
        Ok(())
    };

    push(&mut zw, "manifest.json", raw_manifest, &mut files)?;
    for name in INCLUDED_SETTINGS {
        if let Some(text) = read_text(&data_dir.join(name)) {
            push(&mut zw, name, text, &mut files)?;
        }
    }
    for (inner, text) in log_entries(data_dir) {
        push(&mut zw, &inner, text, &mut files)?;
    }

    zw.finish().map_err(|e| format!("完成诊断包失败: {e}"))?;
    let bytes = std::fs::metadata(&path)
        .map_err(|e| format!("读取诊断包大小失败: {e}"))?
        .len();
    Ok(BundleReport {
        path: path.to_string_lossy().into_owned(),
        name,
        bytes,
        files,
        redactions,
    })
}

#[cfg(test)]
#[path = "diagnostics_bundle/tests.rs"]
mod tests;
