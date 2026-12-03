//! M4 ProjectProfile —— 项目画像探测(只读,无网络,无执行)。
//!
//! 只做:读 manifest/lockfile/配置文件,产出结构化画像。
//! 不做:安装依赖、执行脚本、猜测缺失项为「可用」。

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    /// 应用目录(相对 root)
    pub dir: String,
    /// 显示名
    pub name: String,
    /// 包管理器(pnpm/npm/yarn/bun/cargo/pip/poetry/go/unknown)
    pub manager: String,
    /// 可用脚本(仅真实存在的)
    pub scripts: BTreeMap<String, String>,
    /// 探测到的框架
    pub frameworks: Vec<String>,
    /// 推断端口(仅从脚本/配置里显式出现时)
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectProfile {
    pub root: String,
    pub package_manager: String,
    pub lockfile: Option<String>,
    pub is_monorepo: bool,
    pub apps: Vec<AppInfo>,
    /// 缺失项显式列出,不假装可用
    pub missing: Vec<String>,
    pub has_agents_md: bool,
    pub has_claude_md: bool,
    pub has_skills_dir: bool,
    /// .env 只记录变量名,不读值
    pub env_keys: Vec<String>,
    pub env_sample: Option<String>,
    /// 画像生成时间(ms)与缓存键
    pub generated_at_ms: i64,
    pub cache_key: String,
}

// ============ 缓存(manifest 路径 + mtime + size) ============

static PROFILE_CACHE: std::sync::LazyLock<Mutex<HashMap<String, (String, ProjectProfile)>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 计算 root 下所有 manifest 的指纹(mtime+size),用作缓存键。
fn manifest_fingerprint(root: &Path, names: &[&str]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for name in names {
        let p = root.join(name);
        if let Ok(meta) = std::fs::metadata(&p) {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis())
                .unwrap_or(0);
            parts.push(format!("{name}:{}:{mtime}", meta.len()));
        }
    }
    parts.join("|")
}

// ============ 探测主入口 ============

const MANIFESTS: &[&str] = &[
    "package.json",
    "pnpm-lock.yaml",
    "package-lock.json",
    "yarn.lock",
    "bun.lockb",
    "pnpm-workspace.yaml",
    "Cargo.toml",
    "pyproject.toml",
    "requirements.txt",
    "go.mod",
    "vite.config.ts",
    "vite.config.js",
    "next.config.js",
    "next.config.mjs",
];

/// 生成项目画像(带缓存)。
#[tauri::command]
pub fn dev_project_profile(root: String) -> Result<ProjectProfile, String> {
    let root_path = PathBuf::from(&root);
    if !root_path.is_dir() {
        return Err(format!("目录不存在: {root}"));
    }
    let fp = manifest_fingerprint(&root_path, MANIFESTS);
    let cache_key = format!("{root}#{fp}");

    if let Ok(cache) = PROFILE_CACHE.lock()
        && let Some((k, p)) = cache.get(&root)
        && *k == cache_key
    {
        return Ok(p.clone());
    }

    let profile = build_profile(&root_path, &cache_key)?;

    if let Ok(mut cache) = PROFILE_CACHE.lock() {
        cache.insert(root.clone(), (cache_key, profile.clone()));
    }
    Ok(profile)
}

fn build_profile(root: &Path, cache_key: &str) -> Result<ProjectProfile, String> {
    let mut apps: Vec<AppInfo> = Vec::new();
    let mut missing: Vec<String> = Vec::new();

    // 根应用
    if let Some(app) = detect_app(root, ".") {
        apps.push(app);
    }

    // monorepo:workspace 配置 + 一级子目录 package.json
    let monorepo_root = root.join("pnpm-workspace.yaml").is_file() || {
        let pkg = root.join("package.json");
        std::fs::read_to_string(&pkg)
            .map(|s| s.contains("\"workspaces\""))
            .unwrap_or(false)
    };

    if monorepo_root {
        for sub in [
            "packages", "apps", "web", "client", "server", "frontend", "backend",
        ] {
            let dir = root.join(sub);
            if !dir.is_dir() {
                continue;
            }
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for e in entries.flatten() {
                    let p = e.path();
                    if !p.is_dir() {
                        continue;
                    }
                    if (p.join("package.json").is_file() || p.join("Cargo.toml").is_file())
                        && let Some(app) =
                            detect_app(&p, &format!("{sub}/{}", e.file_name().to_string_lossy()))
                    {
                        apps.push(app);
                    }
                }
            }
        }
    }

    // 包管理器判定
    let (package_manager, lockfile) = detect_manager(root);

    // 收集根脚本用于 missing 判定
    let root_scripts: BTreeMap<String, String> = apps
        .iter()
        .find(|a| a.dir == ".")
        .map(|a| a.scripts.clone())
        .unwrap_or_default();

    for need in ["dev", "build", "test", "lint"] {
        let has = apps.iter().any(|a| a.scripts.contains_key(need));
        if !has {
            missing.push(format!("缺少 `{need}` 脚本"));
        }
    }
    if root_scripts.is_empty() && apps.iter().all(|a| a.scripts.is_empty()) {
        missing.push("未发现任何脚本定义".into());
    }

    // 环境变量键名(只读键,不读值)
    let mut env_keys = Vec::new();
    let mut env_sample = None;
    for cand in [".env", ".env.local", ".env.example"] {
        let p = root.join(cand);
        if let Ok(text) = std::fs::read_to_string(&p) {
            if env_sample.is_none() {
                env_sample = Some(cand.to_string());
            }
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((k, _)) = line.split_once('=') {
                    let k = k.trim();
                    if !k.is_empty() && !env_keys.iter().any(|x| x == k) {
                        env_keys.push(k.to_string());
                    }
                }
            }
        }
    }

    Ok(ProjectProfile {
        root: root.to_string_lossy().to_string(),
        package_manager,
        lockfile,
        is_monorepo: monorepo_root,
        apps,
        missing,
        has_agents_md: root.join("AGENTS.md").is_file(),
        has_claude_md: root.join("CLAUDE.md").is_file(),
        has_skills_dir: root.join(".myagent").join("skills").is_dir(),
        env_keys,
        env_sample,
        generated_at_ms: now_ms(),
        cache_key: cache_key.to_string(),
    })
}

fn detect_manager(root: &Path) -> (String, Option<String>) {
    let cands = [
        ("pnpm-lock.yaml", "pnpm"),
        ("bun.lockb", "bun"),
        ("yarn.lock", "yarn"),
        ("package-lock.json", "npm"),
        ("Cargo.lock", "cargo"),
        ("poetry.lock", "poetry"),
        ("uv.lock", "uv"),
        ("go.sum", "go"),
    ];
    for (file, mgr) in cands {
        if root.join(file).is_file() {
            return (mgr.to_string(), Some(file.to_string()));
        }
    }
    // 无 lockfile 时按 manifest 推断
    if root.join("package.json").is_file() {
        return ("npm".to_string(), None);
    }
    if root.join("Cargo.toml").is_file() {
        return ("cargo".to_string(), None);
    }
    if root.join("pyproject.toml").is_file() {
        return ("pip".to_string(), None);
    }
    if root.join("go.mod").is_file() {
        return ("go".to_string(), None);
    }
    ("unknown".to_string(), None)
}

fn detect_app(dir: &Path, rel: &str) -> Option<AppInfo> {
    let pkg_path = dir.join("package.json");
    let cargo_path = dir.join("Cargo.toml");

    if pkg_path.is_file() {
        let raw = std::fs::read_to_string(&pkg_path).ok()?;
        let json: serde_json::Value = serde_json::from_str(&raw).ok()?;
        let name = json
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                dir.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            });

        let mut scripts = BTreeMap::new();
        if let Some(obj) = json.get("scripts").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    // 只保留真实存在的脚本,不补默认值
                    scripts.insert(k.clone(), s.to_string());
                }
            }
        }

        let mut frameworks = Vec::new();
        let mut all_deps: Vec<&str> = Vec::new();
        for key in ["dependencies", "devDependencies"] {
            if let Some(obj) = json.get(key).and_then(|v| v.as_object()) {
                for k in obj.keys() {
                    all_deps.push(k.as_str());
                }
            }
        }
        for (dep, label) in [
            ("react", "React"),
            ("vue", "Vue"),
            ("svelte", "Svelte"),
            ("next", "Next.js"),
            ("nuxt", "Nuxt"),
            ("vite", "Vite"),
            ("@vitejs/plugin-react", "Vite+React"),
            ("express", "Express"),
            ("fastify", "Fastify"),
            ("koa", "Koa"),
            ("@nestjs/core", "NestJS"),
            ("electron", "Electron"),
            ("@tauri-apps/api", "Tauri"),
        ] {
            if all_deps.contains(&dep) {
                frameworks.push(label.to_string());
            }
        }

        // 端口:只从 scripts 中显式的 --port 数字提取
        let mut port = None;
        for s in scripts.values() {
            if let Some(idx) = s.find("--port") {
                let rest = &s[idx + 6..];
                let num: String = rest
                    .chars()
                    .skip_while(|c| !c.is_ascii_digit())
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(p) = num.parse::<u16>() {
                    port = Some(p);
                    break;
                }
            }
        }
        let manager = if dir.join("pnpm-lock.yaml").is_file() {
            "pnpm"
        } else if dir.join("yarn.lock").is_file() {
            "yarn"
        } else if dir.join("bun.lockb").is_file() {
            "bun"
        } else {
            "npm"
        };

        return Some(AppInfo {
            dir: rel.to_string(),
            name,
            manager: manager.to_string(),
            scripts,
            frameworks,
            port,
        });
    }

    if cargo_path.is_file() {
        let raw = std::fs::read_to_string(&cargo_path).ok()?;
        let mut name = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        for line in raw.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("name") {
                let rest = rest.trim_start().trim_start_matches('=').trim();
                let v = rest.trim_matches('"');
                if !v.is_empty() {
                    name = v.to_string();
                    break;
                }
            }
        }
        return Some(AppInfo {
            dir: rel.to_string(),
            name,
            manager: "cargo".to_string(),
            scripts: BTreeMap::new(),
            frameworks: vec!["Rust".to_string()],
            port: None,
        });
    }

    None
}

/// 清空画像缓存(用户手动修正后强制刷新)。
#[tauri::command]
pub fn dev_project_profile_clear_cache(root: Option<String>) -> Result<(), String> {
    let mut cache = PROFILE_CACHE.lock().map_err(|e| e.to_string())?;
    match root {
        Some(r) => {
            cache.remove(&r);
        }
        None => cache.clear(),
    }
    Ok(())
}
