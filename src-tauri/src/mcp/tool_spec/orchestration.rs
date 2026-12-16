//! 子代理编排工具 schema;执行与任务树状态在 `subagent` 模块。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub fn readonly_orchestration_tool_defs() -> Vec<ToolDef> {
    vec![tool(
        "agent_status",
        "查看当前子代理任务树的状态、耗时、当前动作与结构化回执;可按 task_id 过滤。",
        json!({
            "type":"object",
            "properties":{
                "task_id":{"type":"string","description":"可选:只查询指定子任务"}
            }
        }),
    )]
}

pub fn write_orchestration_tool_defs() -> Vec<ToolDef> {
    vec![
        tool(
            "spawn_agents",
            "批量创建隔离上下文子代理。可用 agent 指定 .myagent/agents 中的自定义名称；background=true 立即返回 task_id 并继续运行，之后用 agent_status 查询最终回执。Worker 可用 isolation=worktree，完成后用 agent_worktree 显式合并或丢弃。子代理不可再委派。",
            json!({
                "type":"object",
                "properties":{
                    "tasks":{
                        "type":"array",
                        "maxItems":16,
                        "items":{
                            "type":"object",
                            "properties":{
                                "role":{"type":"string","enum":["explorer","worker","reviewer","planner","researcher","writer","devops"],"description":"内置角色；使用自定义 agent 时由定义与工具推导"},
                                "agent":{"type":"string","description":"工作区 .myagent/agents/<name>.md 的自定义子代理名称"},
                                "title":{"type":"string","description":"前端任务树展示的简短标题；自定义代理可省略"},
                                "task":{"type":"string","description":"完整、独立的子任务说明与验收标准"},
                                "scope":{"type":"array","items":{"type":"string"},"description":"worker 允许改动的文件/目录;用于冲突检测"},
                                "background":{"type":"boolean","default":false,"description":"true 时立即返回，任务在后台继续"},
                                "isolation":{"type":"string","enum":["worktree"],"description":"仅 worker 可用；在独立 git worktree 写入"}
                            },
                            "required":["task"]
                        }
                    }
                },
                "required":["tasks"]
            }),
        ),
        tool(
            "agent_worktree",
            "验收已完成 Worker 的隔离 worktree：merge 会先提交隔离变更，再在主仓库执行 git merge --no-ff；discard 显式丢弃隔离目录与分支。冲突或失败会保留 worktree 并返回错误。",
            json!({
                "type":"object",
                "properties":{
                    "task_id":{"type":"string","description":"带 worktree 回执的子任务 task_id"},
                    "action":{"type":"string","enum":["merge","discard"]}
                },
                "required":["task_id","action"]
            }),
        ),
    ]
}
