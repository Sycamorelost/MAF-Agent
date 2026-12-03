//! 预置 npx MCP server 的缓存直启。
//!
//! npx 已在首次启动时把包装到 npm `_npx` 缓存;后续启动可直接运行包的
//! `package.json#bin`,省去 npx 与 cmd 两层常驻父进程。仅处理预置 server,
//! 缓存缺失、参数超出简单 `-y <pkg>` 形式或包元数据异常时一律回退原命令。

use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedLaunch {
    pub command: String,
    pub args: Vec<String>,
    pub package: String,
    pub version: String,
}

/// 解析预置 server 的实际启动命令;任何不确定性都返回 `None` 走 npx。
pub fn resolve(command: &str, args: &[String], is_preset: bool) -> Option<CachedLaunch> {
    if !is_preset
        || !Path::new(command)
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("npx"))
    {
        return None;
    }
    resolve_in(&default_cache_root()?, args)
}

fn default_cache_root() -> Option<PathBuf> {
    if let Some(cache) = std::env::var_os("NPM_CONFIG_CACHE") {
        return Some(PathBuf::from(cache).join("_npx"));
    }
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return Some(PathBuf::from(local).join("npm-cache").join("_npx"));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".npm").join("_npx"))
}

fn resolve_in(cache_root: &Path, args: &[String]) -> Option<CachedLaunch> {
    let (package_index, spec) = package_spec(args)?;
    let package = package_name(spec)?;
    let package_dir = package
        .split('/')
        .fold(PathBuf::from("node_modules"), |p, part| p.join(part));
    let mut candidates = Vec::new();
    for entry in std::fs::read_dir(cache_root).ok()? {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().ok()?.is_dir() {
            continue;
        }
        let manifest = entry.path().join(&package_dir).join("package.json");
        if !manifest.is_file() {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        candidates.push((modified, entry.file_name(), manifest));
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    candidates.reverse();

    for (_, _, manifest) in candidates {
        if let Some(launch) = read_launch(&manifest, package, args, package_index) {
            return Some(launch);
        }
    }
    None
}

fn package_spec(args: &[String]) -> Option<(usize, &str)> {
    for (index, arg) in args.iter().enumerate() {
        match arg.as_str() {
            "-y" | "--yes" => continue,
            _ if arg.starts_with('-') => return None,
            _ => return Some((index, arg)),
        }
    }
    None
}

/// 去掉 `pkg@version` 后缀;作用域包的第一个 @ 不属于版本分隔符。
fn package_name(spec: &str) -> Option<&str> {
    let name = if spec.starts_with('@') {
        let slash = spec.find('/')?;
        match spec[slash + 1..].find('@') {
            Some(offset) => &spec[..slash + 1 + offset],
            None => spec,
        }
    } else {
        spec.split('@').next().unwrap_or_default()
    };
    let valid = if name.starts_with('@') {
        let mut parts = name.split('/');
        parts.next().is_some_and(|p| p.len() > 1)
            && parts.next().is_some_and(|p| !p.is_empty())
            && parts.next().is_none()
    } else {
        !name.is_empty() && !name.contains('/') && !name.contains('\\')
    };
    (valid && name != "." && name != "..").then_some(name)
}

fn read_launch(
    manifest: &Path,
    package: &str,
    args: &[String],
    package_index: usize,
) -> Option<CachedLaunch> {
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(manifest).ok()?).ok()?;
    let bin = json.get("bin")?;
    let relative = match bin {
        serde_json::Value::String(path) => path.as_str(),
        serde_json::Value::Object(map) => {
            let unscoped = package.rsplit('/').next().unwrap_or(package);
            map.get(unscoped)
                .and_then(|v| v.as_str())
                .or_else(|| map.values().find_map(|v| v.as_str()))?
        }
        _ => return None,
    };
    let relative = Path::new(relative);
    if relative.is_absolute()
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    let script = manifest.parent()?.join(relative);
    if !script.is_file() {
        return None;
    }
    let mut launch_args = vec![script.display().to_string()];
    launch_args.extend(args[package_index + 1..].iter().cloned());
    Some(CachedLaunch {
        command: "node".into(),
        args: launch_args,
        package: package.into(),
        version: json
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maf-npx-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn install(root: &Path, cache: &str, package: &str, manifest: &str) {
        let dir = root.join(cache).join("node_modules").join(package);
        std::fs::create_dir_all(dir.join("dist")).unwrap();
        std::fs::write(dir.join("package.json"), manifest).unwrap();
        std::fs::write(dir.join("dist/server.js"), "// stub").unwrap();
    }

    #[test]
    fn resolves_scoped_package_and_preserves_server_args() {
        let root = temp_dir("scoped");
        install(
            &root,
            "abc",
            "@modelcontextprotocol/server-filesystem",
            r#"{"version":"2026.1.0","bin":{"server-filesystem":"dist/server.js"}}"#,
        );
        let args = vec![
            "-y".into(),
            "@modelcontextprotocol/server-filesystem".into(),
            "C:/".into(),
        ];
        let launch = resolve_in(&root, &args).unwrap();
        assert_eq!(launch.command, "node");
        assert!(launch.args[0].ends_with("server.js"));
        assert_eq!(launch.args[1], "C:/");
        assert_eq!(launch.version, "2026.1.0");
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn strips_version_suffix_from_unscoped_package() {
        let root = temp_dir("version");
        install(
            &root,
            "def",
            "agent-search-mcp",
            r#"{"version":"1.2.3","bin":"dist/server.js"}"#,
        );
        let args = vec!["-y".into(), "agent-search-mcp@latest".into()];
        let launch = resolve_in(&root, &args).unwrap();
        assert_eq!(launch.package, "agent-search-mcp");
        assert_eq!(launch.version, "1.2.3");
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn missing_or_unsafe_metadata_falls_back_to_npx() {
        let root = temp_dir("fallback");
        assert!(resolve_in(&root, &["-y".into(), "missing".into()]).is_none());
        assert!(resolve_in(&root, &["--package".into(), "x".into()]).is_none());
        install(&root, "bad", "unsafe-pkg", r#"{"bin":"../outside.js"}"#);
        assert!(resolve_in(&root, &["-y".into(), "unsafe-pkg".into()]).is_none());
        assert!(resolve("node", &["server.js".into()], true).is_none());
        assert!(resolve("npx", &["-y".into(), "pkg".into()], false).is_none());
        std::fs::remove_dir_all(root).ok();
    }
}
