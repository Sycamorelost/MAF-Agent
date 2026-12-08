//! `debug_run` 工具定义(从 write.rs 拆出,守住单文件体积上限)。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub(super) fn debug_run_def() -> ToolDef {
    tool(
        "debug_run",
        "调试编排(需审批):执行一条逐字可跑的复现命令,返回退出状态、错误签名、输出尾部与强制假设表模板;\
         传 url(本机 dev server)时同时采集 console 错误、三档视口溢出、四态与 a11y。\
         用法:先复现 → 读证据 → 填假设表 → 只改一个假设相关的最小面 → 用同一条命令重跑。\
         同一失败签名连续 2 次无新证据即停止原样重试。",
        json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "description": "逐字可跑的复现命令(如 npm test -- src/a.test.ts)" },
                "cwd": { "type": "string", "description": "工作目录,缺省为工作区根" },
                "url": { "type": "string", "description": "可选,本机 dev server 地址" },
                "capture": { "type": "boolean", "description": "采集后是否截图(会短暂显示预览窗口),默认 false" }
            },
            "required": ["command"]
        }),
    )
}
