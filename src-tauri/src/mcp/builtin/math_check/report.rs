//! `math_check action=manifest`：写/校验 model_manifest.json。

use std::path::Path;

use serde_json::Value;

use super::string_list;
use crate::modeling::{count_errors, manifest, render_issues};

pub(super) fn manifest_action(args: &Value, root: &Path) -> (String, bool) {
    let verify_only = args.get("verify").and_then(Value::as_bool).unwrap_or(false);
    if verify_only {
        return match manifest::verify(root) {
            Ok(issues) => {
                let errors = count_errors(&issues);
                let mut out = format!(
                    "[math_check] action=manifest mode=verify status={}\n",
                    if errors == 0 { "ok" } else { "failed" }
                );
                if issues.is_empty() {
                    out.push_str("全部文件哈希与清单一致：结果可复现\n");
                } else {
                    out.push_str(&render_issues(&issues));
                    out.push('\n');
                }
                (out, errors == 0)
            }
            Err(e) => (
                format!("[math_check] action=manifest mode=verify status=failed\n[error] {e}"),
                false,
            ),
        };
    }
    let build = manifest::Build {
        scripts: string_list(args, "scripts"),
        inputs: string_list(args, "inputs"),
        outputs: string_list(args, "outputs"),
        dependencies: string_list(args, "dependencies"),
        seed: args.get("seed").and_then(Value::as_u64).unwrap_or(0),
        run_command: args
            .get("run_command")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    };
    match manifest::write(root, &build) {
        Ok((path, value)) => {
            let scripts = value
                .get("scripts")
                .and_then(Value::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            let inputs = value
                .get("inputs")
                .and_then(Value::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            let outputs = value
                .get("outputs")
                .and_then(Value::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            (
                format!(
                    "[math_check] action=manifest status=ok\n[path] {}\n[seed] {}\n[run_command] {}\nscripts={scripts} inputs={inputs} outputs={outputs}\n重跑后请用 verify=true 复核哈希",
                    path.display(),
                    build.seed,
                    build.run_command.trim()
                ),
                true,
            )
        }
        Err(e) => (
            format!("[math_check] action=manifest status=failed\n[error] {e}"),
            false,
        ),
    }
}
