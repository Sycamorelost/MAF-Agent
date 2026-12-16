//! P7:评审诊断规则分层。
//!
//! 三层职责单一,便于后续按层扩展而不互相污染:
//! - `static`:只看单个改动文件内容(合并冲突标记 / 遗留标记 / 超限体积);
//! - `structural`:只看本轮改动结构(检查点不完整 / 改动文件过多);
//! - `evidence`:只看验证证据(改动后是否跑过测试)。
//!
//! `blocking = true` 表示未处理前不得把本轮结论标为「可交付」;其余仅提示。
//! 规则元数据集中在本文件的 `RULE_*` 常量里,新增规则不需要改聚合逻辑。

use serde::Serialize;

pub const LAYER_STATIC: &str = "static";
pub const LAYER_STRUCTURAL: &str = "structural";
pub const LAYER_EVIDENCE: &str = "evidence";

/// 层顺序固定:前端按此顺序渲染,新增层必须补在这里。
pub const LAYERS: [&str; 3] = [LAYER_STATIC, LAYER_STRUCTURAL, LAYER_EVIDENCE];

pub fn layer_label(layer: &str) -> &'static str {
    match layer {
        LAYER_STATIC => "静态扫描",
        LAYER_STRUCTURAL => "改动结构",
        LAYER_EVIDENCE => "验证证据",
        _ => "其他",
    }
}

/// 规则元数据(固定不变的部分)。
pub struct RuleMeta {
    /// 稳定规则 ID,前端与导出用它做分组/回归断言,不随文案变化
    pub id: &'static str,
    pub layer: &'static str,
    /// high / medium / low
    pub level: &'static str,
    pub suggestion: &'static str,
    pub blocking: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct RiskHit {
    pub rule_id: &'static str,
    pub layer: &'static str,
    /// high / medium / low
    pub level: &'static str,
    pub file: String,
    pub line: Option<usize>,
    pub reason: String,
    pub suggestion: String,
    pub blocking: bool,
}

impl RiskHit {
    fn new(rule: &'static RuleMeta, file: &str, line: Option<usize>, reason: String) -> Self {
        Self {
            rule_id: rule.id,
            layer: rule.layer,
            level: rule.level,
            file: file.to_string(),
            line,
            reason,
            suggestion: rule.suggestion.to_string(),
            blocking: rule.blocking,
        }
    }
}

pub const RULE_CONFLICT: RuleMeta = RuleMeta {
    id: "conflict_marker",
    layer: LAYER_STATIC,
    level: "high",
    suggestion: "解决冲突并删除 <<<<<<< / ======= / >>>>>>> 后再验证",
    blocking: true,
};
pub const RULE_LEFTOVER: RuleMeta = RuleMeta {
    id: "leftover_marker",
    layer: LAYER_STATIC,
    level: "low",
    suggestion: "确认是否在本轮一并处理,或明确留待后续",
    blocking: false,
};
pub const RULE_OVERSIZED: RuleMeta = RuleMeta {
    id: "oversized_file",
    layer: LAYER_STATIC,
    level: "medium",
    suggestion: "确认是否为生成物;若是,建议加入忽略或产物目录",
    blocking: false,
};
pub const RULE_CHECKPOINT_PARTIAL: RuleMeta = RuleMeta {
    id: "checkpoint_partial",
    layer: LAYER_STRUCTURAL,
    level: "high",
    suggestion: "拆分改动规模或手动备份后再继续",
    blocking: true,
};
pub const RULE_MANY_FILES: RuleMeta = RuleMeta {
    id: "too_many_files",
    layer: LAYER_STRUCTURAL,
    level: "medium",
    suggestion: "按功能分批改动与验证,避免一次评审无法覆盖",
    blocking: false,
};
pub const RULE_NO_TEST: RuleMeta = RuleMeta {
    id: "no_test_run",
    layer: LAYER_EVIDENCE,
    level: "medium",
    suggestion: "至少跑一次相关测试,或明确说明为何不需要",
    blocking: false,
};

/// 单个改动文件的事实(已由调用方读取,规则层不再碰磁盘)。
pub struct FileFacts<'a> {
    pub rel: &'a str,
    pub size: i64,
    pub binary: bool,
    pub text: Option<&'a str>,
}

const CONFLICT_MARKS: [&str; 2] = ["<<<<<<<", ">>>>>>>"];
const LEFTOVER_MARKS: [&str; 3] = ["TODO", "FIXME", "XXX"];
const OVERSIZED_BYTES: i64 = 200 * 1024;
/// 单轮改动文件数超过该值即提示分批验证。
const MANY_FILES: usize = 40;

fn find_line(text: &str, marks: &[&str]) -> Option<usize> {
    text.lines()
        .enumerate()
        .find(|(_, line)| marks.iter().any(|m| line.trim_start().starts_with(m)))
        .map(|(idx, _)| idx + 1)
}

/// 静态层:只看文件自身内容。
pub fn scan_file(facts: &FileFacts<'_>) -> Vec<RiskHit> {
    let mut hits = Vec::new();
    if facts.binary {
        return hits;
    }
    if let Some(text) = facts.text {
        if let Some(line) = find_line(text, &CONFLICT_MARKS) {
            hits.push(RiskHit::new(
                &RULE_CONFLICT,
                facts.rel,
                Some(line),
                "改动文件里仍有未解决的合并冲突标记".into(),
            ));
        }
        if let Some((line, mark)) = text.lines().enumerate().find_map(|(idx, line)| {
            LEFTOVER_MARKS
                .iter()
                .find(|m| line.contains(**m))
                .map(|m| (idx + 1, *m))
        }) {
            hits.push(RiskHit::new(
                &RULE_LEFTOVER,
                facts.rel,
                Some(line),
                format!("改动区域附近仍有 {mark} 标记"),
            ));
        }
    }
    if facts.size > OVERSIZED_BYTES {
        hits.push(RiskHit::new(
            &RULE_OVERSIZED,
            facts.rel,
            None,
            "单文件改动超过 200KB,难以人工复核".into(),
        ));
    }
    hits
}

/// 结构层:只看本轮改动的整体形态。
pub fn structural_hits(changed: usize, checkpoint_complete: bool) -> Vec<RiskHit> {
    let mut hits = Vec::new();
    if !checkpoint_complete {
        hits.push(RiskHit::new(
            &RULE_CHECKPOINT_PARTIAL,
            "(检查点)",
            None,
            "本轮改动超过 50MB,检查点只保存了清单,无法完整回滚".into(),
        ));
    }
    if changed > MANY_FILES {
        hits.push(RiskHit::new(
            &RULE_MANY_FILES,
            "(本轮改动)",
            None,
            format!("本轮改动 {changed} 个文件,超过单轮建议上限 {MANY_FILES}"),
        ));
    }
    hits
}

/// 证据层:只看验证是否真的跑过。
pub fn evidence_hits(changed: bool, ran_tests: bool) -> Vec<RiskHit> {
    if changed && !ran_tests {
        return vec![RiskHit::new(
            &RULE_NO_TEST,
            "(验证证据)",
            None,
            "本轮改动后没有运行测试".into(),
        )];
    }
    Vec::new()
}

#[cfg(test)]
#[path = "review_rules_tests.rs"]
mod tests;
