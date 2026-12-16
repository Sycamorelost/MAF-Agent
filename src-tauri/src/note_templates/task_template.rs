//! P1-2 / B11:任务模板。
//!
//! 复用 `note_templates` 的存储与变量渲染引擎,只做两件纯事:
//! - `parse_body`:模板 body(每行一条 todo) → 渲染后条目列表;
//! - `to_body`:当前会话 todo 列表 → 可保存为模板的 body(每行 `- [ ] 内容`)。
//!
//! body 约定(宽松解析,不强制 markdown 语法):
//! - 支持 `- [ ] 内容`、`- [x] 内容`、`- 内容`、`* 内容`、纯文本行;
//! - 空行跳过;渲染沿用 `note_templates::render`(变量 `{{date}}` / `{{project}}` 等)。

use super::render::{render, RenderContext};

/// 把模板 body 解析为已渲染的 todo 条目列表。
/// 空行 / 纯勾选框行返回空 Vec;条目已 trim,且跳过空内容行。
pub fn parse_body(body: &str, ctx: &RenderContext) -> Vec<String> {
    let mut out = Vec::new();
    for raw in body.split('\n') {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        // 去掉 markdown 任务列表前缀:`- [ ] xxx`、`- [x] xxx`、`- xxx`、`* xxx`
        let stripped = line
            .strip_prefix("- [ ]")
            .or_else(|| line.strip_prefix("- [x]"))
            .or_else(|| line.strip_prefix("- [X]"))
            .or_else(|| line.strip_prefix("- "))
            .or_else(|| line.strip_prefix("* "))
            .unwrap_or(line)
            .trim();
        // 兜底:只留下标记符但没有正文(`-` / `*` / `- [ ]`)的行跳过
        if stripped.is_empty() || stripped == "-" || stripped == "*" {
            continue;
        }
        let rendered = render(stripped, ctx).trim().to_string();
        if !rendered.is_empty() {
            out.push(rendered);
        }
    }
    out
}

/// 把当前会话 todo 列表反向导出为模板 body(每行 `- [ ] 内容`)。
/// 用于"从当前清单保存为模板";顺序即展示顺序。
pub fn to_body(items: &[String]) -> String {
    items
        .iter()
        .map(|s| format!("- [ ] {}", s.trim()))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn ctx() -> RenderContext {
        let now = chrono::Local
            .with_ymd_and_hms(2026, 12, 14, 9, 30, 0)
            .unwrap()
            .fixed_offset()
            .with_timezone(&chrono::Local);
        let mut c = RenderContext::new(now);
        c.project = "myAgent".into();
        c
    }

    #[test]
    fn parse_body_strips_prefixes_and_renders() {
        let body = "- [ ] 规划今日重点({{date:MM-DD}})\n- [x] 已完成项被当作条目\n- 纯横线项\n* 星号项\n纯文本项\n\n   \n- [ ]   \n";
        let items = parse_body(body, &ctx());
        assert_eq!(items.len(), 5);
        assert_eq!(items[0], "规划今日重点(12-14)");
        assert_eq!(items[1], "已完成项被当作条目");
        assert_eq!(items[2], "纯横线项");
        assert_eq!(items[3], "星号项");
        assert_eq!(items[4], "纯文本项");
    }

    #[test]
    fn parse_body_empty_and_all_blank() {
        assert!(parse_body("", &ctx()).is_empty());
        assert!(parse_body("\n\n  \n", &ctx()).is_empty());
        assert!(parse_body("- [ ]\n- [x]\n- \n", &ctx()).is_empty());
    }

    #[test]
    fn to_body_roundtrip() {
        let items = vec!["规划".to_string(), "执行".to_string()];
        let body = to_body(&items);
        let parsed = parse_body(&body, &ctx());
        assert_eq!(parsed, items);
    }
}
