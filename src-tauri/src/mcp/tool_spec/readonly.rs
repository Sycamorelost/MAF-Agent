//! 只读内置工具:不改变磁盘与系统状态,默认下发,免审批。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub fn readonly_tool_defs() -> Vec<ToolDef> {
    let mut defs = vec![
        tool(
            "get_now",
            "获取当前本地日期、时间、时区与星期。",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "task_output",
            "读取 shell_exec/test_run 超时转后台任务的输出与状态。cursor 传上次返回的 next_cursor,省略则从 0 开始;has_more=true 时继续翻页,running 时稍后继续轮询。",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string", "description": "后台任务 id" },
                    "cursor": { "type": "integer", "minimum": 0, "description": "原始日志字节游标,默认 0" },
                    "max_chars": { "type": "integer", "minimum": 1, "maximum": 100000, "description": "单页最大字符数,默认 12000" }
                },
                "required": ["task_id"]
            }),
        ),
        // M2 产物事件:模型显式声明本轮交付的文件,前端据此渲染交付卡
        tool(
            "present",
            "声明本轮交付给用户的文件(报告/表格/图片/代码等)。只对真实存在、且本轮刚写好或用户要的文件调用;path 用工作区相对路径或绝对路径,kind 省略时按扩展名推断。调用后前端会在回答下方展示交付卡,正文里不必再重复完整路径。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "产物路径(工作区相对或绝对)" },
                    "kind": {
                        "type": "string",
                        "enum": ["image", "doc", "sheet", "slides", "pdf", "archive", "text", "html", "file"],
                        "description": "产物类型;省略按扩展名推断"
                    },
                    "name": { "type": "string", "description": "展示名;省略取文件名" },
                    "note": { "type": "string", "description": "一句话说明(可选)" }
                },
                "required": ["path"]
            }),
        ),
        // harness 任务清单:多步任务开始时分解、每完成一步立即更新;UI 实时展示进度
        tool(
            "todo_write",
            "替换式更新本会话任务清单(须提交完整列表)。仅在任务确实复杂时创建:需要 3 个以上步骤、跨多个文件/前后端、需要多轮工具调用或长时间执行,或用户明确要求跟踪进度;单步操作、一次性查询、简单问答不要创建。创建后每完成一步必须立即再次调用本工具,把该项改为 completed 并把下一项改为 in_progress;禁止只在开头建一次清单就不再更新。",
            json!({
                "type": "object",
                "properties": {
                    "items": {
                        "type": "array",
                        "description": "完整任务列表(整体替换)",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": { "type": "string", "description": "可省略,按序编号" },
                                "content": { "type": "string", "description": "任务内容" },
                                "status": { "type": "string", "enum": ["pending", "in_progress", "completed", "cancelled"] },
                                "priority": { "type": "string", "enum": ["high", "medium", "low"] }
                            },
                            "required": ["content"]
                        }
                    }
                },
                "required": ["items"]
            }),
        ),
        tool(
            "todo_read",
            "读取本会话任务清单。",
            json!({ "type": "object", "properties": {} }),
        ),
        // 目标级任务:用户可见的卡片(任务中心按对话归集);todo_* 仍是模型执行的步骤级清单
        tool(
            "task_create",
            "创建本会话的目标级任务(用户可见,任务中心按对话归集)。仅在用户要求跟踪一个可验收目标时使用;单步操作、简单问答不要建。创建后用 task_update 推进状态与阶段,步骤清单仍用 todo_write 并通过 task_id 关联。",
            json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "任务标题(可执行、可验收)" },
                    "goal": { "type": "string", "description": "任务目标或验收标准(可选)" },
                    "priority": { "type": "string", "enum": ["low", "normal", "high"], "description": "优先级,默认 normal" }
                },
                "required": ["title"]
            }),
        ),
        tool(
            "task_update",
            "更新本会话目标级任务的字段(只改传入的字段)。phase 传空串表示退出阶段控制;deadline 用 RFC3339,空串清除。",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "任务 id" },
                    "title": { "type": "string" },
                    "goal": { "type": "string" },
                    "status": { "type": "string", "enum": ["pending", "running", "paused", "done", "failed", "cancelled"] },
                    "priority": { "type": "string", "enum": ["low", "normal", "high"] },
                    "phase": { "type": "string", "enum": ["", "planning", "executing", "verifying"] },
                    "deadline": { "type": "string", "description": "截止时间(RFC3339);空串清除" },
                    "blocked": { "type": "string", "enum": ["", "approval", "decision", "error"], "description": "阻塞原因;空串清除" }
                },
                "required": ["id"]
            }),
        ),
        tool(
            "task_list",
            "列出本会话目标级任务(状态 / 阶段 / 截止时间 / 步骤进度)。",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "design_check",
            "UI 验收聚合检查(只读):静态扫描 CSS/组件源码,报告设计令牌违规(颜色/字号/间距/圆角)、四态缺口;\
             传 url(本机 dev server)时用隐藏 WebView 采集三档视口(1280/768/420)横向溢出、console 错误、关键元素数量与 axe 可访问性问题。\
             返回可执行修复清单。UI 任务改完先跑它,再按结果修,最后用 ui_screenshot 对照。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "要审计的目录(须在工作区内);省略为当前工作区" },
                    "url": { "type": "string", "description": "可选,本机 dev server 地址(http://localhost:端口)" },
                    "capture": { "type": "boolean", "description": "是否在采集后短暂显示预览窗口并截图,默认 false" }
                }
            }),
        ),
        tool(
            "delegate",
            "兼容入口:把独立子任务委派给专项智能体并等待结构化回执。按模板映射内置角色(explorer/worker/reviewer/planner/researcher/writer/devops)并开放对应白名单工具;子智能体不可再委派。复杂批量任务优先使用 spawn_agents。",
            json!({
                "type": "object",
                "properties": {
                    "agent": { "type": "string", "description": "内置角色 explorer / worker / reviewer / planner / researcher / writer / devops,或智能体模板名称 / id" },
                    "task": { "type": "string", "description": "子任务描述(子智能体看不到当前对话)" },
                    "scope": { "type": "array", "items": { "type": "string" }, "description": "Worker 可写文件/目录;缺省为当前工作区,建议使用 spawn_agents 显式声明" }
                },
                "required": ["agent", "task"]
            }),
        ),
        // G5 系统状态只读快照:概览 / 进程 / 磁盘 / 网络,免审批、只读、落审计
        tool(
            "sys_overview",
            "本机系统概览:OS、CPU 占用、内存/swap、开机时长。",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "sys_processes",
            "进程快照(pid/名称/内存/CPU),按内存降序。",
            json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "number", "description": "条数,默认 30,最大 100" }
                }
            }),
        ),
        tool(
            "sys_disks",
            "磁盘分区:挂载点、文件系统、总容量、可用空间。",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "sys_networks",
            "网络接口:名称、IP、累计收发流量。",
            json!({ "type": "object", "properties": {} }),
        ),
        // 文件工具:path 支持绝对路径(本机任意位置),相对路径以工作区为基准;详见 fs 模块
        tool(
            "fs_list",
            "列出目录内容。path 省略时列默认工作区根;相对路径按工作区解析,也支持绝对路径如 D:\\资料。",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string", "description": "目录路径,可留空;支持绝对路径" } }
            }),
        ),
        tool(
            "fs_read",
            "读取本机文本文件(默认 3.2 万字符/页,可传 max_chars 放大,不设上限;超大文件分页续读直至读完);path 支持绝对路径。续读优先用上一页截断提示里的 byte_offset(恒定开销),没有时再用 offset(会按字符跳过前缀)。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "文件路径,支持绝对路径" },
                    "offset": { "type": "number", "description": "跳过前 N 个字符(分页续读;大文件首选 byte_offset)" },
                    "byte_offset": { "type": "number", "description": "从文件第 N 个字节开始读(取上一页提示的 next_byte;续读 O(页大小))" },
                    "max_chars": { "type": "number", "description": "本次读取字符数,默认 3.2 万;不设上限" }
                },
                "required": ["path"]
            }),
        ),
        tool(
            "fs_grep",
            "在本机文本文件中检索关键词,返回「文件:行号:内容」;path 可为绝对路径或工作区相对路径(目录或单文件)。",
            json!({
                "type": "object",
                "properties": {
                    "pattern": { "type": "string", "description": "关键词(不区分大小写)" },
                    "path": { "type": "string", "description": "检索目录或文件,可留空;支持绝对路径" },
                    "limit": { "type": "number", "description": "最多返回条数,默认 50" }
                },
                "required": ["pattern"]
            }),
        ),
        tool(
            "code_map",
            "按目录汇总 Rust/TS/JS/Python 代码符号(文件、行号、kind、name);跳过 .git/target/node_modules,输出约 4k token/16000 字符内。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目录路径(工作区相对或绝对)" },
                    "depth": { "type": "integer", "minimum": 0, "maximum": 32, "default": 2, "description": "递归深度,默认 2;0 仅当前目录" }
                },
                "required": ["path"]
            }),
        ),
        tool(
            "code_search",
            "按名称大小写不敏感地检索代码符号;可用 kind 精确过滤(如 fn/function/class/const/def),最多返回 50 条,过多时需收窄。",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "符号名称关键词(大小写不敏感)" },
                    "kind": { "type": "string", "description": "可选符号种类,如 fn/function/class/const/def" },
                    "path": { "type": "string", "description": "检索目录或文件,可留空;支持绝对路径" }
                },
                "required": ["query"]
            }),
        ),
        tool(
            "impact_analyze",
            "变更影响面分析(只读,Task 模式):解析 TS/JS import 与 Rust use/mod,一跳反向推导受影响文件与建议测试;\
             返回 confidence(high/medium/low)。改完代码先跑它,优先运行返回的测试,失败再回退全量验证。",
            json!({
                "type": "object",
                "properties": {
                    "paths": {
                        "type": "array",
                        "description": "变更文件路径(工作区相对或绝对,最多 20 个)",
                        "items": { "type": "string" }
                    },
                    "path": { "type": "string", "description": "单个变更文件路径(paths 的简写)" }
                }
            }),
        ),
        tool(
            "file_extract",
            "提取本机文件正文:docx/xlsx/pdf/pptx/epub/html/文本;path 支持绝对路径。",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string", "description": "文件路径,支持绝对路径" } },
                "required": ["path"]
            }),
        ),
        // 文档驻留层(R3 C1/C2):会话内已上传文档按块检索与回看,长文档不必全量注入
        tool(
            "doc_search",
            "在本会话已上传的文档中按块检索片段,返回块序号、页码、章节与命中片段;追问长文档细节时优先用它。",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "检索关键词" },
                    "doc": { "type": "string", "description": "限定文档名或 doc_id,可省略" },
                    "limit": { "type": "number", "description": "返回块数,默认 6,最大 20" }
                },
                "required": ["query"]
            }),
        ),
        tool(
            "doc_read",
            "按块序号读取本会话文档原文(带页码/章节);doc 省略且会话仅一份文档时自动选中。",
            json!({
                "type": "object",
                "properties": {
                    "doc": { "type": "string", "description": "文档名或 doc_id,可省略" },
                    "start": { "type": "number", "description": "起始块序号(0 起),默认 0" },
                    "count": { "type": "number", "description": "读取块数,默认 3" }
                }
            }),
        ),
        tool(
            "doc_list",
            "列出本会话已解析的文档(名称 / doc_id / 块数 / 字符数);细节用 doc_search 检索、doc_read 回看。",
            json!({ "type": "object", "properties": {} }),
        ),
        // D1:网页正文抓取(免 API Key)。与联网搜索互补:搜索给候选链接,本工具读原文
        tool(
            "web_fetch",
            "抓取指定网页的正文(免 API Key,只读)。只支持 http/https 公网链接,自动拦截本机/内网地址并遵守 robots.txt;会先去掉导航/侧栏/页脚等模板,再转 Markdown/纯文本。建议把当前要查的问题填入 query,工具只返回最相关段落并排在最前;长页面可用 start_index 续读。依赖登录或纯前端渲染的页面可能抓不到内容。",
            json!({
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "网页地址(完整 http/https 链接)" },
                    "query": { "type": "string", "description": "检索意图或关键词(建议填当前问题):命中时只返回最相关段落(最相关的在前);省略则按原文顺序返回" },
                    "max_chars": { "type": "number", "description": "返回正文最大字符数,默认 12000,上限 100000" },
                    "start_index": { "type": "number", "description": "从正文第几个字符开始返回(默认 0),用于续读;与 query 同时传时以 query 选段为准" }
                },
                "required": ["url"]
            }),
        ),
        tool(
            "zip_list",
            "列出本机 zip 压缩包内文件;path 支持绝对路径。",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string", "description": "zip 文件路径,支持绝对路径" } },
                "required": ["path"]
            }),
        ),
    ];
    defs.extend(super::media::readonly_media_tool_defs());
    defs.push(super::meta::tool_load_def());
    defs
}
