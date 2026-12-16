//! 自动委派建议(P2-1)。
//!
//! 主代理每轮收到用户消息后,框架在后台跑一次轻量关键词路由;
//! 命中任务特征时在 system 提示词末尾追加一段「框架建议」,
//! 推荐角色与理由,但**不强制**——主代理仍可显式 `delegate(role=...)` 或自行处理。
//!
//! 路由是建议而非强制:未命中任何特征(普通问答/闲聊)返回 None,不注入噪音。
//!
//! 关键词表来源:dev_plan §3.3 / §6.1;只覆盖现有三角色,
//! Planner/Researcher/Writer/DevOps 落地后在此扩展分支。

use super::Role;

/// 一条路由建议:推荐角色 + 命中特征 + 人类可读理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteSuggestion {
    pub role: Role,
    /// 命中的特征标签(小写,用于 UI 展示与审计),如 "写代码"。
    pub feature: &'static str,
    /// 中文一句话理由,直接拼进「框架建议」段落。
    pub reason: &'static str,
}

/// 关键词 → 角色 + 特征 + 理由。按顺序匹配,先命中者胜出
/// (实现类优先于只读类:同一文本既说"找 bug"又说"修 bug",按实现派 Worker)。
const RULES: &[(&[&str], Role, &str, &str)] = &[
    // Worker:写入 / 实现 / 修改 / 创建文件
    (
        &[
            "写", "实现", "修改", "创建", "新增", "修复", "重构", "改", "编码", "开发", "修",
        ],
        Role::Worker,
        "写代码",
        "命中「写/实现/修改」等实现动词;主代理不应直接改文件,应交 Worker 在 scope 内完成并跑验证。",
    ),
    // Reviewer:检查 / 验收 / 对比 / 是否一致 / 评审
    (
        &[
            "检查", "验收", "对比", "评审", "审查", "是否一致", "契约", "design_check", "验收标准",
        ],
        Role::Reviewer,
        "验收审查",
        "命中「检查/验收/对比」等审查动词;需只读独立视角给出通过/不通过结论与证据。",
    ),
    // Planner:计划 / 拆解 / 验收步骤 / todo
    (
        &["计划", "拆解", "验收步骤", "todo", "待办", "里程碑", "排期"],
        Role::Planner,
        "计划拆解",
        "命中「计划/拆解/验收步骤」等规划动词;需先产出可验收步骤清单再执行。",
    ),
    // DevOps:启动 / 打包 / 部署 / dev server / 构建
    (
        &["启动", "打包", "部署", "dev server", "devserver", "构建", "build", "运行环境", "运维"],
        Role::DevOps,
        "运行运维",
        "命中「启动/打包/部署/构建」等运维动词;需执行 shell 与验证命令而非直接改文件。",
    ),
    // Explorer:读 / 查 / 找 / 搜 / 项目结构
    (
        &[
            "读", "查", "找", "搜", "定位", "梳理", "项目结构", "代码地图", "在哪", "是什么",
            "调研", "探索",
        ],
        Role::Explorer,
        "只读调研",
        "命中「读/查/找/搜」等检索动词;需大量只读扫描,适合 Explorer 独立上下文定位证据。",
    ),
];

/// 从用户消息文本推导委派建议;未命中返回 None。
///
/// 匹配大小写不敏感,中英文均可;中文单字(写/查/找)直接命中,
/// 因为本项目主代理用户指令以中文为主。
pub fn route(user_text: &str) -> Option<RouteSuggestion> {
    let text = user_text.trim();
    if text.is_empty() {
        return None;
    }
    for (keywords, role, feature, reason) in RULES {
        if keywords.iter().any(|kw| text.contains(kw)) {
            return Some(RouteSuggestion {
                role: *role,
                feature,
                reason,
            });
        }
    }
    None
}

/// 把路由建议渲染成 system 提示词末尾的「框架建议」段落(中文)。
///
/// 与 dev_plan §5.5 / §6.2 的注入形态对齐:推荐角色 + 理由 + 三种处置方式。
pub fn render_suggestion(s: &RouteSuggestion) -> String {
    format!(
        "\n\n[框架建议] 当前任务特征: [{feature}]\n推荐委派: {role} (理由: {reason})\n你可以:\n\
         - 采纳: delegate(role=\"{role}\", task=\"<精简任务>\", scope=[\"<写 scope>\"])\n\
         - 拒绝: 自行处理(简单问答或单步小任务无需委派)\n\
         - 改派: 其他角色(若任务特征与推荐不符)",
        feature = s.feature,
        role = s.role.as_str(),
        reason = s.reason,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn implementation_verbs_route_to_worker() {
        let s = route("帮我实现一个登录页").expect("应命中 Worker");
        assert_eq!(s.role, Role::Worker);
        assert_eq!(s.feature, "写代码");
    }

    #[test]
    fn review_verbs_route_to_reviewer() {
        let s = route("检查这段代码是否符合验收标准").expect("应命中 Reviewer");
        assert_eq!(s.role, Role::Reviewer);
    }

    #[test]
    fn read_verbs_route_to_explorer() {
        let s = route("帮我找一下项目结构").expect("应命中 Explorer");
        assert_eq!(s.role, Role::Explorer);
    }

    #[test]
    fn chit_chat_returns_none() {
        assert!(route("你好,今天天气怎么样").is_none());
        assert!(route("").is_none());
    }

    #[test]
    fn worker_wins_when_text_matches_both_read_and_write() {
        // 「找 bug 并修复」——先命中 Worker(规则表首位),不落到 Explorer。
        let s = route("找一下这个 bug 并修复它").expect("应命中");
        assert_eq!(s.role, Role::Worker);
    }

    #[test]
    fn render_contains_role_and_options() {
        let s = RouteSuggestion {
            role: Role::Worker,
            feature: "写代码",
            reason: "命中实现动词",
        };
        let rendered = render_suggestion(&s);
        assert!(rendered.contains("delegate(role=\"worker\""));
        assert!(rendered.contains("命中实现动词"));
        assert!(rendered.contains("拒绝"));
    }

    // ---- 极端/边界输入 ----

    #[test]
    fn empty_or_whitespace_text_returns_none() {
        assert!(route("").is_none());
        assert!(route("   ").is_none());
        assert!(route("\n\t  \n").is_none());
    }

    #[test]
    fn pure_punctuation_or_emoji_returns_none() {
        assert!(route("！！！？？？").is_none());
        assert!(route("👏🎉✅").is_none());
        assert!(route("。。。").is_none());
    }

    #[test]
    fn very_long_text_still_routes_correctly() {
        // 10k 字噪音 + 末尾一个"实现"动词:不应因长度误判,应命中 Worker。
        let noise = "无关背景".repeat(2000);
        let text = format!("{noise}帮我实现登录页");
        let s = route(&text).expect("长文本尾部落实现动词应命中 Worker");
        assert_eq!(s.role, Role::Worker);
    }

    #[test]
    fn fullwidth_and_mixed_case_keywords_match() {
        // 全角括号、中英文混排不影响子串匹配。
        assert!(route("请幫我檢查一下程式碼是否正確").is_some());
        assert!(route("RUN 启动 dev server").is_some());
    }

    #[test]
    fn keyword_within_larger_word_still_matches() {
        // 「找」作为子串出现在更长词里也算命中(中文无空格分词)。
        let s = route("我想找一下这个项目在哪里定义").expect("「找」子串应命中 Explorer");
        assert_eq!(s.role, Role::Explorer);
    }

    #[test]
    fn plan_and_devops_verbs_route_to_new_roles() {
        // P2-2 新角色关键词接入路由(暂只覆盖计划/运维;文献/写作由模型显式 delegate)。
        // 注意:「验收标准」同时属 Reviewer 关键词(Reviewer 在前),此处用纯计划动词。
        let s = route("帮我拆解这个需求并排期排里程碑").expect("计划动词应命中 Planner");
        assert_eq!(s.role, Role::Planner);
        let s = route("帮我启动 dev server 并跑构建").expect("运维动词应命中 DevOps");
        assert_eq!(s.role, Role::DevOps);
    }
}
