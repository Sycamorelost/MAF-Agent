//! 运行目录与解释器准备：工作区路径校验、runner 落盘、配置生成。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use super::Language;
use super::RawRequest;
use super::runners::{PY_RUNNER, R_RUNNER};

#[derive(Debug)]
pub(super) struct Plan {
    pub(super) language: Language,
    pub(super) program: String,
    pub(super) argv: Vec<String>,
    pub(super) work_dir: PathBuf,
    pub(super) script_label: String,
    pub(super) seed: u64,
    pub(super) timeout_secs: u64,
    pub(super) max_output_chars: usize,
}

/// 建运行目录、校验脚本与输入、生成 runner 与 config。
pub(super) fn prepare(root: &Path, raw: RawRequest) -> Result<Plan, String> {
    let work_dir = root.join(".math_run").join(run_stamp());
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| format!("创建运行目录失败 `{}`: {e}", work_dir.display()))?;
    let (script, script_label) = match (&raw.script_path, &raw.code) {
        (Some(p), _) => {
            let abs = crate::fs::paths::ensure_within(root, Path::new(p))?;
            if !abs.is_file() {
                return Err(format!("脚本不存在或不是文件：{p}"));
            }
            (abs, p.clone())
        }
        (None, Some(code)) => {
            let name = if raw.language == Language::Python {
                "script.py"
            } else {
                "script.R"
            };
            let abs = work_dir.join(name);
            std::fs::write(&abs, code)
                .map_err(|e| format!("写入内联脚本失败 `{}`: {e}", abs.display()))?;
            (abs, "(内联代码)".to_string())
        }
        _ => unreachable!("parse_request 已保证脚本来源唯一"),
    };
    // 输入只读校验：必须在工作区内且存在；不复制、不改写。
    let mut inputs = Vec::with_capacity(raw.inputs.len());
    for item in &raw.inputs {
        let abs = crate::fs::paths::ensure_within(root, Path::new(item))?;
        if !abs.exists() {
            return Err(format!("输入文件不存在：{item}"));
        }
        inputs.push(abs.display().to_string());
    }
    let config_path = work_dir.join("config.json");
    let config = json!({
        "script": script.display().to_string(),
        "out_dir": work_dir.display().to_string(),
        "seed": raw.seed,
        "inputs": inputs,
    });
    std::fs::write(
        &config_path,
        serde_json::to_vec_pretty(&config).unwrap_or_default(),
    )
    .map_err(|e| format!("写入运行配置失败 `{}`: {e}", config_path.display()))?;

    let (program, argv) = match raw.language {
        Language::Python => {
            let runner = work_dir.join("runner.py");
            std::fs::write(&runner, PY_RUNNER)
                .map_err(|e| format!("写入 Python runner 失败: {e}"))?;
            let (program, launcher) = find_python().ok_or_else(|| {
                "未找到 Python 解释器（python/python3/py），请先安装后再用 math_run".to_string()
            })?;
            let mut argv = Vec::new();
            if launcher {
                argv.push("-3".to_string());
            }
            argv.extend([
                runner.display().to_string(),
                config_path.display().to_string(),
            ]);
            (program, argv)
        }
        Language::R => {
            let runner = work_dir.join("runner.R");
            std::fs::write(&runner, R_RUNNER).map_err(|e| format!("写入 R runner 失败: {e}"))?;
            let program = find_in_path(&["Rscript.exe", "Rscript"])
                .ok_or_else(|| "未找到 Rscript，请先安装 R 后再用 math_run".to_string())?;
            (
                program,
                vec![
                    "--vanilla".to_string(),
                    runner.display().to_string(),
                    config_path.display().to_string(),
                ],
            )
        }
    };
    Ok(Plan {
        language: raw.language,
        program,
        argv,
        work_dir,
        script_label,
        seed: raw.seed,
        timeout_secs: raw.timeout_secs,
        max_output_chars: raw.max_output_chars,
    })
}

fn run_stamp() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let uuid = uuid::Uuid::new_v4().simple().to_string();
    format!("run-{millis}-{}", &uuid[..6])
}

/// PATH 查找：跳过 Windows 应用商店的 python.exe 占位符（执行会拉起商店）。
fn find_in_path(names: &[&str]) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        if dir.to_string_lossy().contains("WindowsApps") {
            continue;
        }
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate.display().to_string());
            }
        }
    }
    None
}

/// 返回 (解释器路径, 是否为 py 启动器)；`py` 需要补 `-3` 免得多版本猜测。
pub(super) fn find_python() -> Option<(String, bool)> {
    if let Some(p) = find_in_path(&["python.exe", "python", "python3.exe", "python3"]) {
        return Some((p, false));
    }
    find_in_path(&["py.exe", "py"]).map(|p| (p, true))
}
