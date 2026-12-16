//! W2.3 本地 MCP 二进制登记。
//!
//! 只记录本机已安装命令的解析路径、版本、SHA-256，以及 `npx` 包版本是否锁定；
//! **不下载、不安装、不改变启动方式**，也不阻断任何工具调用。
//! 检测需要用户显式触发（设置页「重新检测」），断网可用。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::binary_probe::{
    cached_version_in, is_probable_executable, package_spec, probe_version, resolve_command,
    sha256_file,
};
pub use super::binary_probe::{npx_cache_roots, pin_args};
use crate::mcp::config::McpServerConfig;

/// 登记文件（存放在 data 目录）。
pub const REGISTRY_FILE: &str = "mcp-binaries.json";
/// 写入 `logs/mcp-audit.jsonl` 的事件名。
pub const AUDIT_EVENT: &str = "binary";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinaryStatus {
    /// 路径可解析、哈希可读。
    #[default]
    Ok,
    /// 命令不在 PATH 中（不会自动下载）。
    Missing,
    /// 路径存在但无法读取计算哈希。
    Unreadable,
    /// 与上次登记相比哈希变化。
    HashChanged,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinaryEntry {
    pub server: String,
    pub command: String,
    /// 解析到的完整路径。
    #[serde(default)]
    pub path: String,
    /// 命令自身版本（`--version` 首行）。
    #[serde(default)]
    pub version: String,
    /// 版本读取失败原因。
    #[serde(default)]
    pub version_error: String,
    #[serde(default)]
    pub sha256: String,
    /// 变化前的哈希。
    #[serde(default)]
    pub previous_sha256: String,
    #[serde(default)]
    pub hash_changed: bool,
    #[serde(default)]
    pub status: BinaryStatus,
    /// npx 包名（仅 npx 启动时有值）。
    #[serde(default)]
    pub package: String,
    /// npx 参数里的原始包规格，如 `agent-search-mcp@latest`。
    #[serde(default)]
    pub package_spec: String,
    /// 从本地 npm 缓存读到的包版本（不联网）。
    #[serde(default)]
    pub package_version: String,
    /// 是否已写死精确版本。
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RegistryBook {
    #[serde(default)]
    pub servers: BTreeMap<String, BinaryEntry>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct BinaryRegistryView {
    pub servers: Vec<BinaryEntry>,
}

fn registry_path(data_dir: &Path) -> PathBuf {
    data_dir.join(REGISTRY_FILE)
}

fn load_book(data_dir: &Path) -> RegistryBook {
    std::fs::read_to_string(registry_path(data_dir))
        .ok()
        .and_then(|s| serde_json::from_str::<RegistryBook>(&s).ok())
        .unwrap_or_default()
}

fn save_book(data_dir: &Path, book: &RegistryBook) {
    let path = registry_path(data_dir);
    let result = (|| -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(book).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())
    })();
    if let Err(e) = result {
        crate::diagnostics::record_failure("binary_registry", &format!("保存登记失败：{e}"));
    }
}

async fn scan_one(
    server: &str,
    command: &str,
    args: &[String],
    prev: Option<&BinaryEntry>,
) -> BinaryEntry {
    let mut entry = BinaryEntry {
        server: server.to_string(),
        command: command.to_string(),
        status: BinaryStatus::Missing,
        ..Default::default()
    };

    if let Some(spec) = package_spec(command, args) {
        entry.package = spec.name.clone();
        entry.package_spec = spec.raw.clone();
        entry.pinned = spec.pinned;
        entry.package_version = npx_cache_roots()
            .iter()
            .find_map(|root| cached_version_in(root, &spec.name))
            .unwrap_or_default();
    }

    let Some(path) = resolve_command(command) else {
        if let Some(p) = prev {
            entry.previous_sha256 = p.sha256.clone();
        }
        entry.message = format!("未找到命令 `{command}`；不会自动下载，请先手动安装。");
        entry.updated_at = chrono::Local::now().to_rfc3339();
        return entry;
    };
    entry.path = path.display().to_string();

    match sha256_file(&path) {
        Ok(hash) => {
            if let Some(p) = prev
                && !p.sha256.is_empty()
                && p.sha256 != hash
            {
                entry.hash_changed = true;
                entry.previous_sha256 = p.sha256.clone();
                entry.status = BinaryStatus::HashChanged;
            } else {
                entry.status = BinaryStatus::Ok;
            }
            entry.sha256 = hash;
        }
        Err(e) => {
            entry.status = BinaryStatus::Unreadable;
            entry.message = format!("无法读取文件计算哈希：{e}");
            entry.updated_at = chrono::Local::now().to_rfc3339();
            return entry;
        }
    }

    if is_probable_executable(&path) {
        match probe_version(&path).await {
            Ok(v) => entry.version = v,
            Err(e) => entry.version_error = e,
        }
    } else {
        entry.version_error = "不是可执行文件，跳过版本探测".to_string();
    }

    if entry.hash_changed {
        entry.message = "二进制哈希与上次登记不同，请确认是否由你主动升级。".to_string();
    } else if !entry.package.is_empty() && !entry.pinned {
        entry.message = if entry.package_version.is_empty() {
            format!(
                "npx 包 `{}` 未锁定版本，且本地缓存暂无已安装版本。",
                entry.package
            )
        } else {
            format!(
                "npx 包 `{}` 未锁定版本（本地缓存 {}），可一键锁定。",
                entry.package, entry.package_version
            )
        };
    }
    entry.updated_at = chrono::Local::now().to_rfc3339();
    entry
}

/// 扫描全部 stdio server，更新登记并返回当前视图。
pub async fn scan(data_dir: &Path, servers: &[McpServerConfig]) -> BinaryRegistryView {
    let mut book = load_book(data_dir);
    let mut out: Vec<BinaryEntry> = Vec::new();
    for cfg in servers.iter().filter(|s| !s.is_http()) {
        let prev = book.servers.get(&cfg.name);
        let entry = scan_one(&cfg.name, &cfg.command, &cfg.args, prev).await;
        if entry.status != BinaryStatus::Ok {
            let detail = format!(
                "{}；路径={}；版本={}；{}",
                match entry.status {
                    BinaryStatus::Missing => "未找到命令",
                    BinaryStatus::Unreadable => "无法读取二进制",
                    BinaryStatus::HashChanged => "哈希变化",
                    BinaryStatus::Ok => "正常",
                },
                entry.path,
                entry.version,
                entry.message
            );
            crate::mcp::audit(data_dir, AUDIT_EVENT, &cfg.name, "", &detail);
        }
        book.servers.insert(cfg.name.clone(), entry.clone());
        out.push(entry);
    }
    let names: std::collections::HashSet<&str> = servers.iter().map(|s| s.name.as_str()).collect();
    book.servers.retain(|name, _| names.contains(name.as_str()));
    save_book(data_dir, &book);
    out.sort_by(|a, b| a.server.cmp(&b.server));
    BinaryRegistryView { servers: out }
}

/// 读取已落盘的登记视图（不扫描、不执行任何命令）。
pub fn view(data_dir: &Path) -> BinaryRegistryView {
    let book = load_book(data_dir);
    let mut servers: Vec<BinaryEntry> = book.servers.into_values().collect();
    servers.sort_by(|a, b| a.server.cmp(&b.server));
    BinaryRegistryView { servers }
}

#[cfg(test)]
#[path = "binary_registry_tests.rs"]
mod tests;
