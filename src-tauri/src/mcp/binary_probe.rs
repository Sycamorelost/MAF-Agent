//! W2.3 本地命令探测：npx 包规格、本地缓存版本、路径解析、哈希与版本读取。
//!
//! 全部只读本机文件与本地 npm 缓存，不下载、不安装、不联网查询。

use std::path::{Path, PathBuf};
use std::time::Duration;

/// 版本探测超时。
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// 解析后的 npx 包规格。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageSpec {
    pub raw: String,
    pub name: String,
    pub version: Option<String>,
    pub pinned: bool,
}

/// 判断命令是否为 npx（含 `npx.cmd` / 绝对路径）。
fn command_is_npx(command: &str) -> bool {
    Path::new(command)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("npx"))
        .unwrap_or(false)
}

/// 从启动参数中找到 npx 包规格（第一个非 `-` 开头的参数）。
pub fn package_spec(command: &str, args: &[String]) -> Option<PackageSpec> {
    if !command_is_npx(command) {
        return None;
    }
    args.iter()
        .find(|a| !a.starts_with('-'))
        .and_then(|a| parse_spec(a))
}

/// 解析 `pkg`、`pkg@1.2.3`、`@scope/pkg@latest`。
pub fn parse_spec(raw: &str) -> Option<PackageSpec> {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with('-') {
        return None;
    }
    let at = raw.rfind('@').filter(|i| *i > 0);
    let (name, version) = match at {
        Some(i) => (&raw[..i], Some(raw[i + 1..].to_string())),
        None => (raw, None),
    };
    if name.is_empty() {
        return None;
    }
    let pinned = version.as_deref().is_some_and(is_exact_version);
    Some(PackageSpec {
        raw: raw.to_string(),
        name: name.to_string(),
        version,
        pinned,
    })
}

/// 是否为三段数字的精确版本（`latest` / `^1.2.3` / `1.2` 均不算锁定）。
fn is_exact_version(v: &str) -> bool {
    let core = v.split(['-', '+']).next().unwrap_or(v);
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// 本地 npm 缓存根目录（只读，不触发下载）。
pub fn npx_cache_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(v) = std::env::var("npm_config_cache")
        && !v.trim().is_empty()
    {
        roots.push(PathBuf::from(v.trim()));
    }
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            roots.push(PathBuf::from(local).join("npm-cache"));
        }
        if let Ok(home) = std::env::var("USERPROFILE") {
            roots.push(
                PathBuf::from(home)
                    .join("AppData")
                    .join("Local")
                    .join("npm-cache"),
            );
        }
    }
    #[cfg(not(windows))]
    if let Ok(home) = std::env::var("HOME") {
        roots.push(PathBuf::from(home).join(".npm"));
    }
    roots
}

/// 在指定缓存根下查找 `_npx/*/node_modules/<pkg>/package.json` 的版本。
pub fn cached_version_in(cache_root: &Path, package: &str) -> Option<String> {
    let mut best: Option<String> = None;
    for entry in std::fs::read_dir(cache_root.join("_npx")).ok()?.flatten() {
        let mut pkg_json = entry.path().join("node_modules");
        for seg in package.split('/') {
            pkg_json.push(seg);
        }
        let Ok(text) = std::fs::read_to_string(pkg_json.join("package.json")) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(version) = json.get("version").and_then(|v| v.as_str()) else {
            continue;
        };
        if best
            .as_deref()
            .is_none_or(|b| version_rank(version) >= version_rank(b))
        {
            best = Some(version.to_string());
        }
    }
    best
}

fn version_rank(v: &str) -> Vec<u64> {
    v.split(['-', '+'])
        .next()
        .unwrap_or(v)
        .split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect()
}

/// 把未锁定的 npx 包改成 `包名@本地缓存版本`；缓存缺失时报错，绝不联网查询。
pub fn pin_args(args: &[String], cache_roots: &[PathBuf]) -> Result<Vec<String>, String> {
    let spec = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .and_then(|a| parse_spec(a.as_str()))
        .ok_or_else(|| "该 server 没有可锁定的 npx 包".to_string())?;
    if spec.pinned {
        return Err(format!("`{}` 已是锁定版本", spec.raw));
    }
    let version = cache_roots
        .iter()
        .find_map(|root| cached_version_in(root, &spec.name))
        .ok_or_else(|| {
            format!(
                "本地 npm 缓存未找到 `{}` 的已安装版本，请先启动一次该 server 再锁定",
                spec.name
            )
        })?;
    let target = format!("{}@{}", spec.name, version);
    let mut out = args.to_vec();
    if let Some(slot) = out.iter_mut().find(|a| a.as_str() == spec.raw) {
        *slot = target;
    }
    Ok(out)
}

/// 按增强 PATH 解析命令（与运行时启动使用同一套目录）。
pub fn resolve_command(command: &str) -> Option<PathBuf> {
    if command.trim().is_empty() {
        return None;
    }
    if command.contains('\\') || command.contains('/') {
        let p = Path::new(command);
        return p.is_file().then(|| p.to_path_buf());
    }
    let path = std::ffi::OsString::from(crate::mcp::util::build_enhanced_path());
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    #[cfg(windows)]
    {
        for ext in ["exe", "cmd", "bat", "com"] {
            for dir in &dirs {
                let cand = dir.join(format!("{command}.{ext}"));
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    #[cfg(not(windows))]
    for dir in &dirs {
        let cand = dir.join(command);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

/// 计算文件 SHA-256（分块读取，避免大文件占内存）。
pub fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;

    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// 是否值得执行 `--version`（非可执行文件直接跳过，避免误触发）。
pub fn is_probable_executable(path: &Path) -> bool {
    #[cfg(windows)]
    {
        matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .as_deref(),
            Some("exe") | Some("cmd") | Some("bat") | Some("com")
        )
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
}

pub async fn probe_version(path: &Path) -> Result<String, String> {
    let args = vec!["--version".to_string()];
    let mut cmd = crate::mcp::util::build_command(&path.display().to_string(), &args)?;
    cmd.kill_on_drop(true)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let child = cmd.spawn().map_err(|e| format!("启动失败：{e}"))?;
    match tokio::time::timeout(PROBE_TIMEOUT, child.wait_with_output()).await {
        Err(_) => Err("版本探测超时（5s）".to_string()),
        Ok(Err(e)) => Err(format!("执行失败：{e}")),
        Ok(Ok(out)) => {
            let bytes = if out.stdout.is_empty() {
                &out.stderr
            } else {
                &out.stdout
            };
            let text = String::from_utf8_lossy(bytes);
            let line = text.lines().map(str::trim).find(|l| !l.is_empty());
            match line {
                Some(l) => Ok(l.to_string()),
                None => Err("无版本输出".to_string()),
            }
        }
    }
}
