//! 代码地图与符号检索：只解析参数，路径与提取逻辑由 fs::symbols 负责。

use serde_json::Value;

pub(super) fn handles(name: &str) -> bool {
    matches!(name, "code_map" | "code_search" | "impact_analyze")
}

pub(super) fn exec(name: &str, args: &Value, session_id: Option<&str>) -> (String, bool) {
    match name {
        "code_map" => {
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if path.is_empty() {
                return ("缺少 path 参数".into(), false);
            }
            let depth = match args.get("depth") {
                None | Some(Value::Null) => 2,
                Some(value) => match value.as_u64().filter(|n| *n <= 32) {
                    Some(n) => n as usize,
                    None => return ("depth 必须是 0 到 32 的非负整数".into(), false),
                },
            };
            match crate::fs::symbols::code_map(path, depth, session_id) {
                Ok(map) => (map, true),
                Err(e) => (format!("代码地图生成失败:{e}"), false),
            }
        }
        "code_search" => {
            let query = args
                .get("query")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if query.is_empty() {
                return ("缺少 query 参数".into(), false);
            }
            let kind = match args.get("kind") {
                None | Some(Value::Null) => None,
                Some(Value::String(kind)) => Some(kind.trim()).filter(|k| !k.is_empty()),
                Some(_) => return ("kind 参数必须是字符串".into(), false),
            };
            let path = args
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            match crate::fs::symbols::code_search(path, query, kind, session_id) {
                Ok(result) => (result, true),
                Err(e) => (format!("符号检索失败:{e}"), false),
            }
        }
        "impact_analyze" => {
            let mut paths: Vec<String> = Vec::new();
            if let Some(arr) = args.get("paths").and_then(Value::as_array) {
                for v in arr {
                    if let Some(s) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                        paths.push(s.to_string());
                    }
                }
            }
            if let Some(p) = args
                .get("path")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                paths.push(p.to_string());
            }
            paths.truncate(20);
            match crate::fs::impact::analyze(&paths, session_id, None) {
                Ok(impact) => (
                    serde_json::to_string_pretty(&impact).unwrap_or_default(),
                    true,
                ),
                Err(e) => (format!("影响面分析失败:{e}"), false),
            }
        }
        _ => ("未知内置工具".into(), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_path_query_and_filter_parameters() {
        let (message, ok) = exec("code_map", &json!({}), None);
        assert!(!ok && message.contains("缺少 path"));
        let (message, ok) = exec("code_map", &json!({ "path": ".", "depth": -1 }), None);
        assert!(!ok && message.contains("depth"));
        let (message, ok) = exec("code_search", &json!({ "path": "." }), None);
        assert!(!ok && message.contains("缺少 query"));
        let (message, ok) = exec("code_search", &json!({ "query": "main", "kind": 1 }), None);
        assert!(!ok && message.contains("kind 参数必须是字符串"));
    }
}
