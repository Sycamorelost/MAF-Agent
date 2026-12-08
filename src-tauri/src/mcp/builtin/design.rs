//! `design_check`:静态设计审计 + 可选渲染采集,一次调用返回可执行的修复清单。
//!
//! 静态层复用 `ui::design_audit`(与前端 designTokens 同口径);
//! 渲染层复用 `ui::preview_probe`(隐藏 WebView,需本机 dev server 地址)。

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub(super) fn handles(name: &str) -> bool {
    name == "design_check"
}

/// 审计目录限定在工作区内:该工具免审批,不能当作任意目录的读取通道。
fn scope_dir(workspace: &Path, raw: &str) -> Result<PathBuf, String> {
    let abs = crate::fs::paths::resolve(workspace, raw, true)
        .map_err(|e| format!("目录不可用 `{raw}`:{e}"))?;
    if !abs.is_dir() {
        return Err(format!("`{raw}` 不是目录"));
    }
    if crate::fs::paths::rel_of(workspace, &abs).is_err() {
        return Err(format!(
            "`{raw}` 不在当前工作区内;design_check 只审计工作区目录"
        ));
    }
    Ok(abs)
}

pub(super) async fn exec(args: &Value, session_id: Option<&str>) -> (String, bool) {
    let workspace = match crate::fs::paths::resolve_workspace_root(session_id) {
        Ok(root) => root,
        Err(e) => return (format!("design_check 失败:无法定位工作区({e})"), false),
    };
    let root = match args.get("path").and_then(Value::as_str).map(str::trim) {
        Some(p) if !p.is_empty() => match scope_dir(&workspace, p) {
            Ok(dir) => dir,
            Err(e) => return (format!("design_check 失败:{e}"), false),
        },
        _ => workspace,
    };

    let report = crate::ui::design_audit::audit_dir(&root);
    let total = report
        .summary
        .get("total")
        .copied()
        .unwrap_or(report.violations.len());
    let mut parts = vec![format!(
        "[design_check] root={} css_files={} violations={} shown={} truncated={}",
        report.root,
        report.files_scanned,
        total,
        report.violations.len(),
        report.truncated
    )];
    if !report.violations.is_empty() {
        parts.push("[violations] 文件:行 类型=值 → 修复建议".into());
        for v in report.violations.iter().take(40) {
            parts.push(format!(
                "- {}:{} {}={} → {} | `{}`",
                v.file, v.line, v.kind, v.value, v.hint, v.snippet
            ));
        }
        parts.push(
            "修复顺序:先换令牌(颜色/字号/间距/圆角),再处理结构问题;不要为了清零而删样式。".into(),
        );
    }
    if !report.missing_states.is_empty() {
        parts.push("[states] 静态关键词未命中(仅提示,以真实页面四态为准)".into());
        for s in &report.missing_states {
            parts.push(format!("- {s}"));
        }
    }

    if let Some(url) = args
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let capture = args
            .get("capture")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match crate::ui::preview_probe::probe(url, capture, session_id).await {
            Ok(probe) => {
                parts.push("--- 渲染采集 ---".into());
                parts.push(probe.to_text());
            }
            Err(e) => parts.push(format!("[probe-error] {e}(静态结果仍可用)")),
        }
    } else {
        parts.push(
            "[probe] 未提供 url:只做了静态审计;启动 dev server 后传 url 可拿到 console 错误、三档视口溢出与 a11y"
                .into(),
        );
    }

    parts.push(format!(
        "[summary] {}",
        serde_json::to_string(&json!({
            "total": total,
            "shown": report.violations.len(),
            "truncated": report.truncated,
            "by_kind": report.summary,
            "missing_states": report.missing_states.len(),
        }))
        .unwrap_or_default()
    ));
    (parts.join("\n"), true)
}
