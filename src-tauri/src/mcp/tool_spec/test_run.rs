//! `test_run` schema:只允许固定测试/检查/构建模板,不暴露任意 shell 命令。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub fn test_run_tool_def() -> ToolDef {
    tool(
        "test_run",
        "识别并运行当前项目的测试/检查/构建:支持 npm、Cargo、pytest、Go。默认 runner=auto、kind=test、超时600s;多技术栈仓库应显式指定 runner。结果含 passed/failed/running/cancelled 与不超过2KB摘要;转后台时用 task_output 轮询。",
        json!({
            "type":"object",
            "properties":{
                "cwd":{"type":"string","description":"项目目录;缺省为当前工作区根"},
                "runner":{"type":"string","enum":["auto","npm","cargo","pytest","go"],"default":"auto"},
                "kind":{"type":"string","enum":["auto","test","check","build"],"default":"auto"},
                "timeout_secs":{"type":"integer","minimum":1,"maximum":600,"default":600},
                "args":{"type":"array","items":{"type":"string"},"description":"追加到固定命令后的参数,如 [\"--\",\"--runInBand\"];不是 shell 片段"}
            }
        }),
    )
}
