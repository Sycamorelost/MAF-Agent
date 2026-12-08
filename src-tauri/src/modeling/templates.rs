//! 模型模板库与赛事模式（S1-7）。
//!
//! 每个模板给的是「可执行的起点」而不是空话：假设、变量、步骤、可直接跑的脚本、
//! 检验清单。脚本通过 `math_run` 运行，不编进主程序，缺依赖只报缺口。
//!
//! 赛事模式（国赛/美赛/研赛）复用 decision 机制做三段 gate：
//! 假设评审 → 模型评审 → 结果复核；这里只输出三段 gate 的字段与检查项。

#[path = "template_lib.rs"]
mod template_lib;

use template_lib::TEMPLATES;

/// 单个模型模板。
#[derive(Debug)]
pub(crate) struct Template {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) when: &'static str,
    pub(crate) assumptions: &'static [&'static str],
    pub(crate) variables: &'static [&'static str],
    pub(crate) steps: &'static [&'static str],
    pub(crate) script: &'static str,
    pub(crate) checklist: &'static [&'static str],
}

/// 模板清单（一句话说明 + id），供模型挑一个再用。
pub(crate) fn list() -> String {
    let mut out =
        String::from("可用模型模板（用 math_check action=template template=<id> 取详情）:");
    for t in TEMPLATES.iter() {
        out.push_str(&format!("\n- {}（{}）：{}", t.id, t.name, t.when));
    }
    out.push_str(&format!(
        "\n未列出的建模思路也可以做，但必须先写出「假设 → 变量 → 求解 → 检验」四段再动手。\n可用赛事模式: {}",
        competition_ids().join(" / ")
    ));
    out
}

fn find(id: &str) -> Option<&'static Template> {
    let key = id.trim().to_ascii_lowercase();
    TEMPLATES.iter().find(|t| t.id == key)
}

/// 渲染单个模板为可直接粘进提示/文件的文本。
pub(crate) fn render(id: &str) -> Result<String, String> {
    let Some(t) = find(id) else {
        return Err(format!(
            "未知模板「{id}」；可选：{}",
            TEMPLATES
                .iter()
                .map(|t| t.id)
                .collect::<Vec<_>>()
                .join(" / ")
        ));
    };
    let mut out = format!("## {}（{}）\n适用：{}\n", t.name, t.id, t.when);
    out.push_str("\n### 假设\n");
    for (i, a) in t.assumptions.iter().enumerate() {
        out.push_str(&format!("{}. {a}\n", i + 1));
    }
    out.push_str("\n### 变量\n");
    for v in t.variables {
        out.push_str(&format!("- {v}\n"));
    }
    out.push_str("\n### 步骤\n");
    for (i, s) in t.steps.iter().enumerate() {
        out.push_str(&format!("{}. {s}\n", i + 1));
    }
    out.push_str("\n### 起始脚本（math_run 可直接跑）\n```python\n");
    out.push_str(t.script.trim_end());
    out.push_str("\n```\n\n### 检验清单\n");
    for c in t.checklist {
        out.push_str(&format!("- [ ] {c}\n"));
    }
    Ok(out)
}

fn competition_ids() -> Vec<&'static str> {
    COMPETITIONS.iter().map(|c| c.id).collect()
}

/// 赛事配置：字段 + 三段 gate。
struct Competition {
    id: &'static str,
    name: &'static str,
    fields: &'static [&'static str],
}

const COMPETITIONS: [Competition; 3] = [
    Competition {
        id: "cse",
        name: "全国大学生数学建模竞赛（国赛）",
        fields: &[
            "赛题号",
            "队号",
            "摘要关键词",
            "问题重述",
            "假设与符号",
            "模型建立",
            "结果检验",
        ],
    },
    Competition {
        id: "mcm",
        name: "美国大学生数学建模竞赛（MCM/ICM）",
        fields: &[
            "Problem 编号",
            "Summary Sheet",
            "Team Control Number",
            "Keywords",
            "Memo/Letter",
        ],
    },
    Competition {
        id: "grader",
        name: "研究生数学建模竞赛（研赛）",
        fields: &[
            "赛题号",
            "队伍信息",
            "数据说明",
            "模型与算法",
            "结果与误差分析",
        ],
    },
];

/// 赛事模式文本：三段 gate 的检查项。
pub(crate) fn competition(id: &str) -> Result<String, String> {
    let key = id.trim().to_ascii_lowercase();
    let Some(c) = COMPETITIONS.iter().find(|c| c.id == key) else {
        return Err(format!(
            "未知赛事「{id}」；可选：{}",
            competition_ids().join(" / ")
        ));
    };
    let mut out = format!("## {}\n必备字段：{}\n", c.name, c.fields.join("、"));
    out.push_str(
        "\n### Gate 1 假设评审（request_user_decision 确认后才可继续）\n\
         - 每条假设可检验、可推翻，且标注了违反后果\n\
         - 符号表齐全（含单位），符号在正文全部用到\n\
         - 数据来源与预处理写明，缺失值处理有依据\n",
    );
    out.push_str(
        "\n### Gate 2 模型评审\n\
         - 模型与假设一一对应，没有「假设 A 却按 B 建模」\n\
         - 求解方法可复现（脚本 + 种子 + 依赖），结果落盘\n\
         - 量纲一致，参数取值范围合理\n",
    );
    out.push_str(
        "\n### Gate 3 结果复核\n\
         - 数值断言全部通过（math_check numeric，容差显式）\n\
         - 敏感性分析至少一组，结论不因扰动翻转\n\
         - 图/表/公式编号连续，正文数字与图表一致（docAudit）\n\
         - 生成 model_manifest.json 并 verify 通过\n",
    );
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_renders_with_all_sections() {
        for t in TEMPLATES.iter() {
            let text = render(t.id).unwrap();
            for section in [
                "### 假设",
                "### 变量",
                "### 步骤",
                "### 起始脚本",
                "### 检验清单",
            ] {
                assert!(text.contains(section), "{} 缺少 {section}", t.id);
            }
            assert!(t.script.contains("MATH_RUN_OUT_DIR"), "{} 脚本未落盘", t.id);
        }
        assert!(render("不存在").is_err());
        assert!(list().contains("montecarlo"));
    }

    #[test]
    fn competition_gates_cover_three_stages() {
        for id in competition_ids() {
            let text = competition(id).unwrap();
            for gate in ["Gate 1", "Gate 2", "Gate 3"] {
                assert!(text.contains(gate), "{id} 缺少 {gate}");
            }
        }
        assert!(competition("unknown").is_err());
    }
}
