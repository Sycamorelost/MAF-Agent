//! GUI 工具定义(从 `tools.rs` 拆出,守住单文件 400 行上限)。
//!
//! 只读工具(窗口 / 元素 / 截图 / 等待 / 对比)免审批,可随时下发;
//! 动作类(点击 / 写值 / 输入 / 聚焦)只在「完全信任」档下下发。
//! 工具名与 `tools::GUI_TOOL_NAMES` 保持一致。

use serde_json::{Value, json};

use crate::provider::{ToolDef, ToolFunctionDef};

/// 只读 GUI 工具定义(免审批)。
pub fn readonly_tool_defs() -> Vec<ToolDef> {
    vec![
        tool(
            "ui_list_windows",
            "列出当前可见的桌面窗口(hwnd / 进程名 / 标题)。只读、免审批;截图或等待前先用它确认目标窗口。",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "ui_find_elements",
            "在指定窗口内按名称 / AutomationId / 控件类型搜索 UI 元素,返回 element_id 供后续点击或写值。\
             平台为 Windows UI Automation,仅能访问白名单进程;只读、免审批。",
            json!({
                "type": "object",
                "properties": {
                    "hwnd": { "type": "number", "description": "窗口句柄(来自 ui_list_windows)" },
                    "name": { "type": "string", "description": "元素名称(包含匹配,可选)" },
                    "automation_id": { "type": "string", "description": "AutomationId(包含匹配,可选)" },
                    "control_type": { "type": "string", "description": "控件类型,如 button / edit / menuitem(可选)" },
                    "limit": { "type": "number", "description": "最多返回数量,默认 20" }
                },
                "required": ["hwnd"]
            }),
        ),
        tool(
            "ui_screenshot",
            "截取指定窗口并保存 PNG 到工作区 outputs/screenshots/。只读、免审批,仅 Windows。\
             用 hwnd(来自 ui_list_windows)或 title(标题包含匹配)定位;region=[x,y,w,h] 可只截局部。\
             返回 path/width/height/dpi_scale/window_title/method。\
             视觉模型会同时收到截图本身:截完先对照设计契约指出具体问题(溢出/错位/缺状态/对比度),再改,改完重截对比。",
            json!({
                "type": "object",
                "properties": {
                    "hwnd": { "type": "number", "description": "窗口句柄(与 title 二选一)" },
                    "title": { "type": "string", "description": "窗口标题包含匹配(与 hwnd 二选一)" },
                    "region": {
                        "type": "array",
                        "items": { "type": "number" },
                        "minItems": 4,
                        "maxItems": 4,
                        "description": "可选,窗口内 [x, y, 宽, 高]"
                    }
                }
            }),
        ),
        tool(
            "ui_wait",
            "等待窗口或元素出现(默认 5s,最长 30s),用于避免截到旧画面。只读、免审批。\
             传 hwnd 或 title 定位窗口;再传 name/automation_id/control_type 等待元素。\
             超时会返回最后原因与当前可见窗口列表。",
            json!({
                "type": "object",
                "properties": {
                    "hwnd": { "type": "number" },
                    "title": { "type": "string" },
                    "name": { "type": "string", "description": "元素名称包含匹配(可选)" },
                    "automation_id": { "type": "string" },
                    "control_type": { "type": "string" },
                    "timeout_ms": { "type": "number", "description": "默认 5000,上限 30000" }
                }
            }),
        ),
        tool(
            "ui_screenshot_diff",
            "对比两张同尺寸截图,给出像素差异比例、变化区块与标红差异图,用于视觉回归。只读、免审批。\
             baseline/current 为工作区相对或绝对路径;尺寸不一致会明确报错(需同视口同窗口大小)。\
             tolerance(0-255,默认 12)过滤字体渲染抖动。",
            json!({
                "type": "object",
                "properties": {
                    "baseline": { "type": "string", "description": "基线截图路径" },
                    "current": { "type": "string", "description": "当前截图路径" },
                    "tolerance": { "type": "integer", "minimum": 0, "maximum": 80 }
                },
                "required": ["baseline", "current"]
            }),
        ),
    ]
}

/// 动作类 GUI 工具定义(仅在「完全信任」档下下发)。
pub fn action_tool_defs() -> Vec<ToolDef> {
    vec![
        tool(
            "ui_invoke",
            "触发一个 UI 元素:优先使用 Invoke/Toggle/SelectionItem 模式,不支持时按元素中心模拟单击。需「完全信任」审批档。",
            json!({
                "type": "object",
                "properties": { "element_id": { "type": "string", "description": "ui_find_elements 返回的短句柄" } },
                "required": ["element_id"]
            }),
        ),
        tool(
            "ui_set_value",
            "向输入框等支持 ValuePattern 的元素写入文本(不改剪贴板、不模拟键盘)。需「完全信任」审批档。",
            json!({
                "type": "object",
                "properties": {
                    "element_id": { "type": "string" },
                    "value": { "type": "string", "description": "要写入的文本" }
                },
                "required": ["element_id", "value"]
            }),
        ),
        tool(
            "ui_type_text",
            "把窗口切到前台后模拟键盘输入文本(支持中文)。仅在元素不支持 ValuePattern 时使用。需「完全信任」审批档。",
            json!({
                "type": "object",
                "properties": {
                    "hwnd": { "type": "number", "description": "目标窗口句柄" },
                    "text": { "type": "string", "description": "要输入的文本" }
                },
                "required": ["hwnd", "text"]
            }),
        ),
        tool(
            "ui_focus_window",
            "把目标窗口切到前台(最小化会先恢复)。需「完全信任」审批档。",
            json!({
                "type": "object",
                "properties": { "hwnd": { "type": "number" } },
                "required": ["hwnd"]
            }),
        ),
    ]
}

fn tool(name: &str, desc: &str, params: Value) -> ToolDef {
    ToolDef {
        r#type: "function".into(),
        function: ToolFunctionDef {
            name: name.into(),
            description: Some(desc.into()),
            parameters: Some(params),
        },
    }
}
