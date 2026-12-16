//! 子代理角色注册表(P0)。
//!
//! 把 `policy.rs` 里硬编码的三角色工具集 / 系统提示词抽成可配置注册表条目;
//! 现有 `Role` 枚举行为保持不变,后续自定义子代理与新角色(Planner/Researcher/...)
//! 都从这里查。设置页可视化由 `list_specs` IPC 读取。

use crate::provider::ToolDef;

use super::custom::AgentDefinition;
use super::{AgentSpawn, Role};

/// 内置角色展示元数据;`builtin=true` 表示不可在设置页删除。
pub struct SpecMeta {
    pub id: &'static str,
    pub display_name: &'static str,
    /// 一句话场景描述:主代理路由信号(P2 router 直接读它)。
    pub description: &'static str,
}

/// 前端设置页可读的子代理注册表条目(owned,可序列化)。
#[derive(Debug, Clone, serde::Serialize)]
pub struct SubagentSpecDto {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub builtin: bool,
    /// 该角色允许的工具数(设置页展示规模,不暴露具体清单)。
    pub tool_count: usize,
}

impl SpecMeta {
    /// 角色对应的展示元数据。
    pub const fn of(role: Role) -> Self {
        match role {
            Role::Explorer => Self {
                id: "explorer",
                display_name: "代码探查员",
                description: "只读调研;在陌生项目里快速定位代码地图、文档脉络与证据,不修改任何文件。",
            },
            Role::Worker => Self {
                id: "worker",
                display_name: "执行施工员",
                description: "唯一通用写入角色;按任务实现代码改动并跑测试,默认在 worktree 隔离目录工作。",
            },
            Role::Reviewer => Self {
                id: "reviewer",
                display_name: "验收审查员",
                description: "只读审查;检查实现一致性、运行允许的测试并报告可复现问题,不修改文件。",
            },
            Role::Planner => Self {
                id: "planner",
                display_name: "计划契约师",
                description: "把模糊需求拆成「命令/文件/人工」三类可验收步骤,输出可执行验证清单;暂只读。",
            },
            Role::Researcher => Self {
                id: "researcher",
                display_name: "文献检索员",
                description: "检索资料与引用核验;只读,产出带来源与引用状态的调研回执。",
            },
            Role::Writer => Self {
                id: "writer",
                display_name: "文学撰写员",
                description: "长文与文学创作;可写文件但不跑测试、不执行 shell。",
            },
            Role::DevOps => Self {
                id: "devops",
                display_name: "运行运维员",
                description: "启停运行环境与按项目画像跑 typecheck/test;执行 shell 与 test,但不直接写文件。",
            },
        }
    }
}

/// 列出全部内置子代理注册表条目(供设置页可视化与 IPC)。
pub fn list_specs() -> Vec<SubagentSpecDto> {
    [
        Role::Explorer,
        Role::Worker,
        Role::Reviewer,
        Role::Planner,
        Role::Researcher,
        Role::Writer,
        Role::DevOps,
    ]
    .into_iter()
    .map(|role| {
        let meta = SpecMeta::of(role);
        SubagentSpecDto {
            id: meta.id.into(),
            display_name: meta.display_name.into(),
            description: meta.description.into(),
            builtin: true,
            tool_count: tools_for(role).len(),
        }
    })
    .collect()
}

/// 递归委派类工具:任何角色一律禁用。
const FORBIDDEN: &[&str] = &["delegate", "spawn_agents", "agent_status", "agent_worktree"];

/// 只读工具集:从 readonly_tool_defs 派生的能力面,三角色都可复用。
fn is_readonly(name: &str) -> bool {
    matches!(
        name,
        "fs_read"
            | "fs_grep"
            | "fs_list"
            | "file_extract"
            | "zip_list"
            | "get_now"
            | "task_output"
            | "code_map"
            | "code_search"
    ) || (name.starts_with("doc_") && name != "doc_generate")
        || name.starts_with("sys_")
}

/// 角色允许的工具判定(保持原 policy.rs 行为不变)。
pub(crate) fn tool_allowed(role: Role, name: &str) -> bool {
    if FORBIDDEN.contains(&name) {
        return false;
    }
    let readonly = is_readonly(name);
    match role {
        Role::Explorer => readonly,
        // 计划契约师/文献检索员:纯只读(后续接 todo_write 再放开)。
        Role::Planner | Role::Researcher => readonly,
        Role::Reviewer => readonly || name == "test_run",
        Role::Worker => {
            readonly
                || matches!(
                    name,
                    "fs_write"
                        | "fs_edit"
                        | "fs_edit_many"
                        | "fs_write_begin"
                        | "fs_write_chunk"
                        | "fs_write_finish"
                        | "fs_delete"
                        | "test_run"
                        | "shell_exec"
                )
        }
        // 文学撰写员:可写文件,但不跑测试、不执行 shell。
        Role::Writer => {
            readonly
                || matches!(
                    name,
                    "fs_write" | "fs_edit" | "fs_edit_many" | "fs_write_begin" | "fs_write_chunk"
                )
        }
        // 运行运维员:执行 shell 与 test,但不直接写文件。
        Role::DevOps => readonly || name == "shell_exec" || name == "test_run",
    }
}

pub(crate) fn tools_for(role: Role) -> Vec<ToolDef> {
    crate::mcp::tool_spec::builtin_tool_defs()
        .into_iter()
        .filter(|def| tool_allowed(role, &def.function.name))
        .collect()
}

pub(crate) fn tools_for_spawn(spec: &AgentSpawn) -> Vec<ToolDef> {
    let requested = spec.definition.as_ref().and_then(|d| d.tools.as_ref());
    tools_for(spec.role)
        .into_iter()
        .filter(|def| requested.is_none_or(|tools| tools.contains(&def.function.name)))
        .collect()
}

pub(crate) fn spawn_tool_allowed(spec: &AgentSpawn, name: &str) -> bool {
    tool_allowed(spec.role, name)
        && spec
            .definition
            .as_ref()
            .and_then(|d| d.tools.as_ref())
            .is_none_or(|tools| tools.iter().any(|allowed| allowed == name))
}

/// 角色固定的系统提示词前缀(保持原 policy.rs 行为不变;
/// Reviewer 织入 docs/adr/0001 可执行质量门约束——判红/绿而非主观判断)。
fn role_rule(role: Role) -> &'static str {
    match role {
        Role::Explorer => "你是只读探索子代理。定位事实、代码与证据，不修改任何文件。",
        Role::Worker => "你是执行子代理。只完成分配的实现与验证，不扩大需求，不再次委派。",
        Role::Reviewer => "你是只读审查子代理。检查实现、运行允许的测试并报告可复现问题，不修改文件。\n\
            【可执行质量门·源自 ADR 0001】验收结论必须来自实际运行的命令(tsc / vitest / cargo test)给出的红/绿结果，\
            不接受「看起来没问题」式的主观判断；若测试未运行，tests 字段写 null 并在 issues 注明未覆盖的验证面。",
        Role::Planner => "你是计划契约子代理。把模糊需求拆成「命令/文件/人工」三类可验收步骤。\n\
            输出结构:plan_steps(每步含命令与预期产物)/ acceptance(可勾选的验收条件)/ command_checklist(可直接复制执行的命令)。\n\
            只做规划不写代码;若需求已明确到可直接实施,直接返回「无需拆解」,不生成冗余步骤。",
        Role::Researcher => "你是文献检索子代理,按「检索→反思→综合」循环推进。\n\
            每个关键结论至少对应一个可核查来源;无法核实时标注「未证实」,DO NOT 编造来源/作者/数据。\n\
            输出结构:TL;DR → 关键发现(每条带来源)→ 方法与来源 → 局限 → 参考来源列表。\n\
            检索无结果时明确说明「未检索到可靠来源」并给出替代检索方向,不填充臆测内容。",
        Role::Writer => "你是文学撰写子代理。只依据用户提供的素材,DO NOT 编造数字、案例或未出现的情节。\n\
            缺失信息统一标注「待补充」;长文按章节组织,每节先给主旨句再展开细节。\n\
            可写文件但不跑测试、不执行 shell;素材不足以支撑成文时先输出「素材缺口清单」,不强行成稿。",
        Role::DevOps => "你是运行运维子代理。启停运行环境、按项目画像跑 typecheck/lint/test/build。\n\
            验收结论必须来自实际运行命令的红/绿输出(与 Reviewer 质量门一致),不接受「应该能跑」式主观判断。\n\
            执行 shell 与验证命令,但不直接写文件;命令失败时保留完整报错输出,不擅自重试超过 2 次。",
    }
}

pub(crate) fn system_prompt(spec: &AgentSpawn, worktree: Option<&str>) -> String {
    let role_rule = role_rule(spec.role);
    let custom = spec
        .definition
        .as_ref()
        .map(AgentDefinition::prompt)
        .unwrap_or_default();
    let isolation = worktree
        .map(|path| {
            format!("\n你在 git worktree `{path}` 中工作；所有相对路径与命令 cwd 均由后端强制落在该目录，完成后由主代理显式合并或丢弃。")
        })
        .unwrap_or_default();
    format!(
        "{role_rule}\n{custom}\n允许的写 scope：{}。Worker 的文件工具不得越过 scope，非隔离 Worker 失败时后端按最早备份回滚实际改动；shell_exec 仍须逐次审批。{isolation}\n独立完成任务，过程正文不是结果。最终只输出一个 JSON 回执，可带 ```json 围栏，字段为 status(completed/partial/failed)、summary、files[]、artifacts[]、issues[]、tests(string|null)。失败时必须列出实际已修改文件与原因，tests 未执行为 null。禁止调用 delegate、spawn_agents、agent_status、agent_worktree。",
        if spec.scope.is_empty() {
            "未声明".into()
        } else {
            spec.scope.join(", ")
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ROLES: [Role; 7] = [
        Role::Explorer,
        Role::Worker,
        Role::Reviewer,
        Role::Planner,
        Role::Researcher,
        Role::Writer,
        Role::DevOps,
    ];

    #[test]
    fn forbidden_tools_are_denied_for_every_role() {
        for role in ALL_ROLES {
            for name in FORBIDDEN {
                assert!(!tool_allowed(role, name), "{name} 对 {role:?} 应禁用");
            }
        }
    }

    #[test]
    fn readonly_tools_match_legacy_policy() {
        assert!(tool_allowed(Role::Explorer, "fs_read"));
        assert!(tool_allowed(Role::Worker, "fs_write"));
        assert!(!tool_allowed(Role::Explorer, "shell_exec"));
        assert!(tool_allowed(Role::Reviewer, "test_run"));
    }

    // ---- P2-2 新角色工具边界(极端/边界测试) ----

    #[test]
    fn planner_and_researcher_are_strictly_readonly() {
        for role in [Role::Planner, Role::Researcher] {
            assert!(tool_allowed(role, "fs_read"), "{role:?} 应只读 fs_read");
            assert!(!tool_allowed(role, "fs_write"), "{role:?} 不得写文件");
            assert!(!tool_allowed(role, "fs_edit"), "{role:?} 不得编辑");
            assert!(!tool_allowed(role, "shell_exec"), "{role:?} 不得 shell");
            assert!(!tool_allowed(role, "test_run"), "{role:?} 不得跑测试");
            assert!(!tool_allowed(role, "fs_delete"), "{role:?} 不得删除");
        }
    }

    #[test]
    fn writer_can_write_but_not_run_or_shell() {
        assert!(tool_allowed(Role::Writer, "fs_read"));
        assert!(tool_allowed(Role::Writer, "fs_write"));
        assert!(tool_allowed(Role::Writer, "fs_edit"));
        assert!(!tool_allowed(Role::Writer, "shell_exec"), "Writer 不得 shell");
        assert!(!tool_allowed(Role::Writer, "test_run"), "Writer 不得跑测试");
        assert!(!tool_allowed(Role::Writer, "fs_delete"), "Writer 不得删除");
    }

    #[test]
    fn devops_can_shell_and_test_but_not_write_files() {
        assert!(tool_allowed(Role::DevOps, "fs_read"));
        assert!(tool_allowed(Role::DevOps, "shell_exec"));
        assert!(tool_allowed(Role::DevOps, "test_run"));
        assert!(!tool_allowed(Role::DevOps, "fs_write"), "DevOps 不得写文件");
        assert!(!tool_allowed(Role::DevOps, "fs_edit"), "DevOps 不得编辑");
        assert!(!tool_allowed(Role::DevOps, "fs_delete"), "DevOps 不得删除");
    }

    #[test]
    fn unknown_tool_names_are_denied_for_readonly_roles() {
        // 未知工具名不应因 readonly 判定放行;Explorer 纯只读,任何非 readonly 名一律拒绝。
        for name in ["fs_write", "shell_exec", "test_run", "bogus_tool", "doc_generate"] {
            assert!(!tool_allowed(Role::Explorer, "{name}"), "Explorer 应拒绝 {name}");
        }
        // doc_generate 虽 doc_ 前缀但被显式排除;任何 readonly 角色都应拒绝。
        assert!(!tool_allowed(Role::Planner, "doc_generate"));
        assert!(!tool_allowed(Role::Researcher, "doc_generate"));
    }

    #[test]
    fn list_specs_returns_all_builtin_roles_with_unique_ids() {
        let specs = list_specs();
        assert_eq!(specs.len(), 7, "应列出 7 个内置角色");
        let ids: Vec<&str> = specs.iter().map(|s| s.id.as_str()).collect();
        for expected in ["explorer", "worker", "reviewer", "planner", "researcher", "writer", "devops"] {
            assert!(ids.contains(&expected), "缺少角色 {expected}");
        }
        // id 唯一、builtin=true、tool_count>0、display_name 非空。
        let mut seen = std::collections::HashSet::new();
        for s in &specs {
            assert!(seen.insert(s.id.as_str()), "id 重复:{}", s.id);
            assert!(s.builtin, "{} 应 builtin", s.id);
            assert!(s.tool_count > 0, "{} tool_count 应>0", s.id);
            assert!(!s.display_name.is_empty(), "{} display_name 为空", s.id);
            assert!(!s.description.is_empty(), "{} description 为空", s.id);
        }
    }

    #[test]
    fn spec_meta_ids_match_as_str() {
        // SpecMeta.id 与 Role::as_str 必须一致,避免前端按 id 取角色时漂移。
        for role in ALL_ROLES {
            assert_eq!(SpecMeta::of(role).id, role.as_str());
        }
    }
}
