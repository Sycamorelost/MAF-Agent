//! 工作流节点执行:变量替换、目录扫描、追加笔记、通知与取消。
//!
//! 执行环境通过 [`StepEnv`] 注入,单元测试用假环境;生产实现见
//! `automation::worker`。模型节点在本地自动化中显式失败,不静默跳过。

use std::collections::HashMap;

use chrono::{DateTime, FixedOffset};

/// 运行变量:步骤文本中的 `${name}` 会被替换。
#[derive(Debug, Clone, Default)]
pub struct Vars {
    map: HashMap<String, String>,
}

impl Vars {
    /// 构造基础变量:时间、计划名与本次触发文件列表。
    pub fn new(job_name: &str, now: DateTime<FixedOffset>, files: &[String]) -> Self {
        let mut map = HashMap::new();
        map.insert("job".into(), job_name.to_string());
        map.insert("date".into(), now.format("%Y-%m-%d").to_string());
        map.insert("time".into(), now.format("%H:%M").to_string());
        map.insert(
            "datetime".into(),
            now.format("%Y-%m-%d %H:%M:%S").to_string(),
        );
        map.insert("year".into(), now.format("%Y").to_string());
        map.insert("month".into(), now.format("%m").to_string());
        map.insert("day".into(), now.format("%d").to_string());
        map.insert("files".into(), files.join("\n"));
        map.insert("count".into(), files.len().to_string());
        Self { map }
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.map.insert(key.to_string(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.map.get(key).map(String::as_str)
    }

    /// 替换 `${key}`;未知变量保持原样,避免误吞用户文本。
    pub fn render(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (k, v) in &self.map {
            out = out.replace(&format!("${{{k}}}"), v);
        }
        out
    }
}

/// 步骤执行环境(生产/测试两套实现)。
pub trait StepEnv {
    fn scan(&mut self, dir: &str, pattern: &str, limit: usize) -> Result<Vec<String>, String>;
    fn write_note(&mut self, title: &str, body: &str) -> Result<String, String>;
    fn notify(&mut self, title: &str, body: &str) -> Result<(), String>;
    fn cancelled(&self) -> bool;
    /// P1-1 / B6:模型节点。
    /// - `provider_id` / `model`:显式指定,与 `summarize_memory` 同口径,不隐式读当前会话预设。
    /// - `prompt`:已渲染的提示词。
    /// - `max_tokens`:单次上限(1–4096)。
    /// 返回模型输出文本。测试实现返回固定文本;生产实现走 provider.chat_stream。
    fn chat_completion(
        &mut self,
        provider_id: &str,
        model: &str,
        prompt: &str,
        max_tokens: u32,
    ) -> Result<String, String>;
}

/// 已取消的固定错误前缀(调用方据此标记 cancelled)。
pub const CANCELLED: &str = "运行已取消";

/// 执行步骤数组;返回按行拼接的输出摘要。
pub fn run_steps(
    steps_json: &str,
    vars: &mut Vars,
    env: &mut dyn StepEnv,
) -> Result<String, String> {
    let root: serde_json::Value =
        serde_json::from_str(steps_json).map_err(|e| format!("步骤 JSON 非法: {e}"))?;
    let steps = root
        .get("steps")
        .and_then(|s| s.as_array())
        .ok_or_else(|| "步骤 JSON 缺少 steps 数组".to_string())?;
    if steps.is_empty() {
        return Err("步骤为空,未执行任何操作".into());
    }
    let mut lines = Vec::new();
    for (idx, step) in steps.iter().enumerate() {
        if env.cancelled() {
            return Err(format!("{CANCELLED}:第 {} 个节点前", idx + 1));
        }
        let kind = step
            .get("type")
            .and_then(|s| s.as_str())
            .ok_or_else(|| format!("第 {} 个节点缺少 type", idx + 1))?;
        match kind {
            "scan_dir" => {
                let dir = vars.render(&str_of(step, "dir"));
                let pattern = {
                    let p = str_of(step, "glob");
                    if p.trim().is_empty() {
                        "**/*".to_string()
                    } else {
                        p
                    }
                };
                if dir.trim().is_empty() {
                    return Err(format!("第 {} 个节点 scan_dir 缺少 dir", idx + 1));
                }
                let files = env.scan(&dir, &pattern, 500)?;
                vars.set("files", files.join("\n"));
                vars.set("count", files.len().to_string());
                lines.push(format!("扫描 {}:命中 {} 个文件", dir, files.len()));
            }
            "append_note" => {
                let title = vars.render(&str_of(step, "title"));
                let body = vars.render(&str_of(step, "body"));
                if title.trim().is_empty() {
                    return Err(format!("第 {} 个节点 append_note 缺少 title", idx + 1));
                }
                let id = env.write_note(&title, &body)?;
                lines.push(format!("写入笔记 {title}({id})"));
            }
            "notify" => {
                let text = vars.render(&str_of(step, "text"));
                let text = if text.trim().is_empty() {
                    format!("计划 {} 执行完成", vars.get("job").unwrap_or("自动化"))
                } else {
                    text
                };
                env.notify("自动化", &text)?;
                lines.push(format!("通知:{text}"));
            }
            "model" => {
                // P1-1 / B6:模型节点。provider / model / prompt 必填;max_tokens 可选(默认 800,单次上限 4096)。
                let provider_id = vars.render(&str_of(step, "provider"));
                if provider_id.trim().is_empty() {
                    return Err(format!("第 {} 个节点 model 缺少 provider", idx + 1));
                }
                let model = vars.render(&str_of(step, "model"));
                if model.trim().is_empty() {
                    return Err(format!("第 {} 个节点 model 缺少 model", idx + 1));
                }
                let prompt = vars.render(&str_of(step, "prompt"));
                if prompt.trim().is_empty() {
                    return Err(format!("第 {} 个节点 model 缺少 prompt", idx + 1));
                }
                let raw_max = step
                    .get("max_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(800) as u32;
                let max_tokens = raw_max.clamp(1, 4096);
                let out_text = env.chat_completion(&provider_id, &model, &prompt, max_tokens)?;
                let out_text = out_text.trim().to_string();
                if out_text.is_empty() {
                    return Err(format!("第 {} 个节点 model 返回为空", idx + 1));
                }
                // 输出写入 `${model_output}` 变量,后续 append_note 可引用;同时拼到行摘要
                vars.set("model_output", out_text.clone());
                lines.push(format!(
                    "模型输出 {} 字符(已写入 ${{{}}})",
                    out_text.chars().count(),
                    "model_output"
                ));
                // 可选:输出自动落到笔记。step.note_title 非空时,把输出写到该笔记标题。
                let note_title = vars.render(&str_of(step, "note_title"));
                if !note_title.trim().is_empty() {
                    let id = env.write_note(&note_title, &out_text)?;
                    lines.push(format!("模型输出写入笔记 {note_title}({id})"));
                }
            }
            other => return Err(format!("第 {} 个节点类型未知:{other}", idx + 1)),
        }
    }
    Ok(lines.join("\n"))
}

fn str_of(step: &serde_json::Value, key: &str) -> String {
    step.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[derive(Default)]
    struct FakeEnv {
        scanned: Vec<String>,
        notes: Vec<(String, String)>,
        notices: Vec<(String, String)>,
        cancel_after: Option<usize>,
        calls: usize,
        fail_scan: bool,
    }

    impl StepEnv for FakeEnv {
        fn scan(
            &mut self,
            _dir: &str,
            _pattern: &str,
            _limit: usize,
        ) -> Result<Vec<String>, String> {
            self.calls += 1;
            if self.fail_scan {
                return Err("目录不存在".into());
            }
            Ok(self.scanned.clone())
        }
        fn write_note(&mut self, title: &str, body: &str) -> Result<String, String> {
            self.calls += 1;
            self.notes.push((title.into(), body.into()));
            Ok("note-1".into())
        }
        fn notify(&mut self, title: &str, body: &str) -> Result<(), String> {
            self.calls += 1;
            self.notices.push((title.into(), body.into()));
            Ok(())
        }
        fn chat_completion(&mut self, provider_id: &str, model: &str, prompt: &str, _max_tokens: u32) -> Result<String, String> {
            self.calls += 1;
            // 测试环境:返回固定输出,前缀带上 provider/model/prompt 前 12 字符,便于断言变量渲染
            Ok(format!("[{provider_id}/{model}] 对「{}」的回答", prompt.chars().take(12).collect::<String>()))
        }
        fn cancelled(&self) -> bool {
            self.cancel_after.map(|n| self.calls >= n).unwrap_or(false)
        }
    }

    fn vars() -> Vars {
        let now = chrono::Local
            .with_ymd_and_hms(2026, 12, 9, 9, 30, 0)
            .unwrap()
            .fixed_offset();
        Vars::new("每日扫描", now, &[])
    }

    #[test]
    fn renders_variables_and_leftovers() {
        let v = vars();
        assert_eq!(v.render("${date} ${job}"), "2026-12-09 每日扫描");
        assert_eq!(v.render("${unknown}"), "${unknown}");
        assert_eq!(v.render("${count}/${files}"), "0/");
    }

    #[test]
    fn scan_then_note_then_notify() {
        let mut env = FakeEnv {
            scanned: vec!["a.md".into(), "b.md".into()],
            ..Default::default()
        };
        let steps = r#"{"steps":[
            {"type":"scan_dir","dir":"D:/work/proj","glob":"**/*.md"},
            {"type":"append_note","title":"${date} 扫描","body":"共 ${count} 个\n${files}"},
            {"type":"notify","text":"完成:${count}"}]}"#;
        let out = run_steps(steps, &mut vars(), &mut env).unwrap();
        assert!(out.contains("命中 2 个文件"));
        assert_eq!(env.notes[0].0, "2026-12-09 扫描");
        assert!(env.notes[0].1.contains("a.md"));
        assert_eq!(env.notices[0].1, "完成:2");
    }

    #[test]
    fn failure_and_unknown_or_model_node_are_explicit() {
        let mut env = FakeEnv {
            fail_scan: true,
            ..Default::default()
        };
        let steps = r#"{"steps":[{"type":"scan_dir","dir":"D:/x"}]}"#;
        let err = run_steps(steps, &mut vars(), &mut env).unwrap_err();
        assert!(err.contains("目录不存在"));

        let mut env = FakeEnv::default();
        // P1-1:模型节点 provider 缺失要显式报错,而不是静默跳过
        let err = run_steps(
            r#"{"steps":[{"type":"model","model":"gpt-4o","prompt":"hi"}]}"#,
            &mut vars(),
            &mut env,
        )
        .unwrap_err();
        assert!(err.contains("缺少 provider"));
        // model 缺失
        let err = run_steps(
            r#"{"steps":[{"type":"model","provider":"openai","prompt":"hi"}]}"#,
            &mut vars(),
            &mut env,
        )
        .unwrap_err();
        assert!(err.contains("缺少 model"));
        // prompt 缺失
        let err = run_steps(
            r#"{"steps":[{"type":"model","provider":"openai","model":"gpt-4o","prompt":""}]}"#,
            &mut vars(),
            &mut env,
        )
        .unwrap_err();
        assert!(err.contains("缺少 prompt"));

        let err = run_steps(r#"{"steps":[{"type":"shell"}]}"#, &mut vars(), &mut env).unwrap_err();
        assert!(err.contains("类型未知"));
        let err = run_steps(r#"{"steps":[]}"#, &mut vars(), &mut env).unwrap_err();
        assert!(err.contains("步骤为空"));
        let err = run_steps("not json", &mut vars(), &mut env).unwrap_err();
        assert!(err.contains("JSON 非法"));
    }

    #[test]
    fn model_node_writes_output_var_and_optional_note() {
        let mut env = FakeEnv::default();
        // 模型节点:provider/model/prompt 必填,prompt 里引用 ${date};输出写 ${model_output};再 append_note 引用变量
        let steps = r#"{"steps":[
            {"type":"model","provider":"openai","model":"gpt-4o","prompt":"今天是 ${date},总结一下","max_tokens":200,"note_title":"${date} 自动总结"},
            {"type":"append_note","title":"引用检查","body":"模型说:${model_output}"}
        ]}"#;
        let out = run_steps(steps, &mut vars(), &mut env).unwrap();
        assert!(out.contains("模型输出"));
        // note_title 非空 → 写了两次笔记(一次模型直落,一次 append_note)
        assert_eq!(env.notes.len(), 2);
        assert!(env.notes[0].0.starts_with("2026-12-09"));
        // append_note 引用了 ${model_output};FakeEnv 输出带 [provider/model] 前缀
        assert!(env.notes[1].1.contains("[openai/gpt-4o]"));
    }

    #[test]
    fn cancel_stops_before_next_node() {
        let mut env = FakeEnv {
            scanned: vec!["a.md".into()],
            cancel_after: Some(1),
            ..Default::default()
        };
        let steps = r#"{"steps":[
            {"type":"scan_dir","dir":"D:/x"},
            {"type":"notify","text":"不该执行"}]}"#;
        let err = run_steps(steps, &mut vars(), &mut env).unwrap_err();
        assert!(err.contains(CANCELLED));
        assert!(env.notices.is_empty());
    }
}
