use std::path::Path;

use serde_json::Value;

use super::{CommandSpec, Kind, Runner};

/// auto 固定优先级 npm → Cargo → pytest → Go；同目录同一 runner 不重复。
pub(super) fn detected_runners(cwd: &Path) -> Vec<Runner> {
    let mut found = Vec::with_capacity(4);
    if cwd.join("package.json").is_file() {
        found.push(Runner::Npm);
    }
    if cwd.join("Cargo.toml").is_file() {
        found.push(Runner::Cargo);
    }
    if is_pytest_project(cwd) {
        found.push(Runner::Pytest);
    }
    if cwd.join("go.mod").is_file() {
        found.push(Runner::Go);
    }
    found
}

pub(super) fn select_runner(cwd: &Path, requested: Runner) -> Result<Runner, String> {
    if requested != Runner::Auto {
        return Ok(requested);
    }
    detected_runners(cwd).first().copied().ok_or_else(|| {
        format!(
            "无法识别 `{}` 的项目类型。支持 runner:npm(package.json scripts)、cargo(Cargo.toml)、\
         pytest(pyproject.toml/setup.py/requirements.txt 且含 Python 文件)、go(go.mod)；\
         也可用 runner 显式指定",
            cwd.display()
        )
    })
}

fn is_pytest_project(cwd: &Path) -> bool {
    ["pyproject.toml", "setup.py", "requirements.txt"]
        .iter()
        .any(|name| cwd.join(name).is_file())
        && has_python_file(cwd, 2)
}

/// 只扫描根目录及浅层源码，避免为探测而遍历完整依赖树。
fn has_python_file(dir: &Path, depth: usize) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("py") {
            return true;
        }
        if depth == 0 || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || matches!(name.as_ref(), "node_modules" | "target") {
            continue;
        }
        if has_python_file(&path, depth - 1) {
            return true;
        }
    }
    false
}

pub(super) fn command_for(
    cwd: &Path,
    runner: Runner,
    kind: Kind,
    extra: &[String],
) -> Result<CommandSpec, String> {
    debug_assert!(runner != Runner::Auto && kind != Kind::Auto);
    let (program, mut argv) = match runner {
        Runner::Npm => {
            let scripts = npm_scripts(cwd)?;
            let script = kind.as_str();
            if !scripts.iter().any(|s| s == script) {
                let available = ["test", "check", "build"]
                    .into_iter()
                    .filter(|s| scripts.iter().any(|item| item == s))
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(format!(
                    "package.json 缺少 scripts.{script}，无法执行 npm {script}；当前可用的受支持脚本:{}",
                    if available.is_empty() {
                        "(无)".into()
                    } else {
                        available
                    }
                ));
            }
            let argv = if kind == Kind::Test {
                vec!["test".into()]
            } else {
                vec!["run".into(), script.into()]
            };
            (if cfg!(windows) { "npm.cmd" } else { "npm" }, argv)
        }
        Runner::Cargo => {
            require_manifest(cwd, "Cargo.toml", "cargo")?;
            ("cargo", vec![kind.as_str().into()])
        }
        Runner::Pytest => {
            if !is_pytest_project(cwd) {
                return Err("runner=pytest 需要 pyproject.toml/setup.py/requirements.txt，且目录中含 .py 文件".into());
            }
            if kind != Kind::Test {
                return Err(format!(
                    "pytest 仅支持 kind=test(python -m pytest -q)；kind={} 不适用",
                    kind.as_str()
                ));
            }
            ("python", vec!["-m".into(), "pytest".into(), "-q".into()])
        }
        Runner::Go => {
            require_manifest(cwd, "go.mod", "go")?;
            let sub = match kind {
                Kind::Test => "test",
                Kind::Check => "vet",
                Kind::Build => "build",
                Kind::Auto => unreachable!("kind 已解析"),
            };
            ("go", vec![sub.into(), "./...".into()])
        }
        Runner::Auto => unreachable!("runner 已解析"),
    };
    argv.extend_from_slice(extra);
    Ok(CommandSpec {
        runner,
        kind,
        program,
        argv,
    })
}

fn require_manifest(cwd: &Path, name: &str, runner: &str) -> Result<(), String> {
    if cwd.join(name).is_file() {
        Ok(())
    } else {
        Err(format!(
            "runner={runner} 需要 `{name}`，但 `{}` 中不存在该文件",
            cwd.display()
        ))
    }
}

fn npm_scripts(cwd: &Path) -> Result<Vec<String>, String> {
    let path = cwd.join("package.json");
    if !path.is_file() {
        return Err(format!(
            "runner=npm 需要 package.json，但 `{}` 中不存在该文件",
            cwd.display()
        ));
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("读取 `{}` 失败:{e}", path.display()))?;
    let package: Value =
        serde_json::from_str(&text).map_err(|e| format!("解析 `{}` 失败:{e}", path.display()))?;
    match package.get("scripts") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Object(scripts)) => Ok(scripts.keys().cloned().collect()),
        Some(_) => Err(format!("`{}` 的 scripts 必须是对象", path.display())),
    }
}
