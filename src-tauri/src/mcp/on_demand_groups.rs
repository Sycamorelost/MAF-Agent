//! 内置工具按需接入的分组与关键词触发表。
//!
//! 从 `on_demand.rs` 抽出,只为控制单文件行数;逻辑仍归按需加载模块所有。
//! 同名全局/项目 Skill 的优先级高于本索引。

/// 按需分组:组名 → 工具名。`tool_load` 的参数可直接用组名。
pub(super) const GROUPS: &[(&str, &[&str])] = &[
    (
        "doc",
        &["doc_search", "doc_read", "doc_list", "file_extract"],
    ),
    ("docx", &["doc_generate", "fs_export_docx"]),
    ("sheet", &["fs_export_xlsx"]),
    ("slides", &["slides_export"]),
    ("code", &["code_map", "code_search", "impact_analyze"]),
    (
        "media",
        &[
            "image_generate",
            "image_compose",
            "diagram_export",
            "chart_export",
            "ocr_extract",
        ],
    ),
    (
        "batch",
        &["fs_write_begin", "fs_write_chunk", "fs_write_finish"],
    ),
    (
        "files",
        &["fs_delete", "fs_restore", "zip_list", "zip_extract"],
    ),
    (
        "sys",
        &["sys_overview", "sys_processes", "sys_disks", "sys_networks"],
    ),
    ("web", &["web_fetch"]),
    ("ui", &["design_check"]),
    (
        "agent",
        &["delegate", "spawn_agents", "agent_status", "agent_worktree"],
    ),
    (
        "test",
        &["test_run", "debug_run", "task_output", "task_stop"],
    ),
    ("task", &["task_create", "task_update", "task_list"]),
    ("math", &["math_run", "math_check"]),
    ("creative", &["novel_project"]),
    ("research", &["paper_search"]),
    (
        "memory",
        &[
            "memory_search",
            "memory_list",
            "memory_upsert",
            "memory_delete",
            "memory_relation_upsert",
            "memory_promote",
        ],
    ),
];

/// 关键词 → 分组。只做「预取」,漏判时模型仍可通过 `tool_load` 补齐。
pub(super) const TRIGGERS: &[(&str, &[&str])] = &[
    (
        "doc",
        &["附件", "上传的文档", "pdf", "这个文件", "文档里", "资料"],
    ),
    (
        "docx",
        &[
            "报告",
            "论文",
            "总结",
            "方案",
            "合同",
            "说明书",
            "白皮书",
            "手册",
            "纪要",
            "简历",
            "写作",
            "word",
            "docx",
            "文档",
        ],
    ),
    (
        "sheet",
        &["表格", "excel", "xlsx", "csv", "报表", "数据表", "统计表"],
    ),
    ("slides", &["ppt", "演示", "幻灯片", "汇报", "路演", "答辩"]),
    (
        "media",
        &[
            "图片",
            "配图",
            "海报",
            "封面",
            "流程图",
            "架构图",
            "思维导图",
            "数据图表",
            "柱状图",
            "折线图",
            "ocr",
            "识别文字",
            "截图",
        ],
    ),
    (
        "sys",
        &["进程", "内存", "磁盘", "系统信息", "cpu", "网络接口"],
    ),
    ("files", &["压缩", "解压", "zip", "删除文件", "恢复文件"]),
    ("web", &["网址", "链接", "网页", "http://", "https://"]),
    (
        "agent",
        &["委派", "子智能体", "子代理", "并行调研", "独立审查"],
    ),
    (
        "ui",
        &["界面", "前端", "页面", "样式", "响应式", "设计稿", "ui"],
    ),
    (
        "test",
        &["运行测试", "构建验证", "后台任务", "调试", "复现", "报错"],
    ),
    (
        "math",
        &[
            "数学建模",
            "建模",
            "求解",
            "数值",
            "回归",
            "优化",
            "仿真",
            "蒙特卡洛",
            "灵敏度",
        ],
    ),
    ("batch", &["大文件", "几十万", "分批写"]),
    (
        "task",
        &["目标级任务", "建任务", "任务卡", "里程碑", "截止时间", "任务进度"],
    ),
    (
        "memory",
        &["记忆", "记住", "remember", "之前说过", "长期偏好"],
    ),
];
