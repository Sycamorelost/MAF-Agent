//! 写入/执行类内置工具:需「工具总开关 + 内置工具」同时打开才下发。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub fn write_tool_defs() -> Vec<ToolDef> {
    let mut defs = vec![
        tool(
            "shell_exec",
            "执行本机命令。command 填程序名(git/dir/where),参数放 args 数组;默认仅只读命令白名单,路径不限目录,解释器与写操作被拒绝;系统级操作(环境变量/服务/注册表)需审批模式切到「完全信任」。高危命令(格式化/删根/改注册表等)始终需要人工确认。超时缺省为受限 30s / 完全信任 600s,可用 timeout_secs(1-900)显式指定;交互式命令(vim/top/tail -f/ssh 等)会被直接拒绝。前台超时且总预算仍充足时转后台,返回 task_id,用 task_output 轮询、task_stop 终止。结果首行 [exit=N ...],N≠0 为失败。",
            json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "程序名;完全信任模式可传整行命令"
                    },
                    "args": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "参数(字符串数组)"
                    },
                    "cwd": {
                        "type": "string",
                        "description": "工作目录,缺省为工作区根"
                    },
                    "timeout_secs": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 900,
                        "description": "执行超时秒数(1-900)。缺省:受限白名单 30s、完全信任 600s;构建/测试等长任务可显式指定。"
                    }
                },
                "required": ["command"]
            }),
        ),
        tool(
            "task_stop",
            "停止 shell_exec/test_run 超时转后台的任务及其进程树;停止后仍可用 task_output 读取尾部输出。",
            json!({
                "type": "object",
                "properties": {
                    "task_id": { "type": "string", "description": "要停止的后台任务 id" }
                },
                "required": ["task_id"]
            }),
        ),
        tool(
            "fs_write",
            "写入本机文本文件(自动建目录,覆盖前自动备份);path 支持绝对路径。内容在 2 万字符以内时直接写;更大的文件必须改用 fs_write_begin → fs_write_chunk(多次)→ fs_write_finish 分批写入,否则会被单次输出上限截断。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目标文件路径,支持绝对路径" },
                    "content": { "type": "string", "description": "文件完整内容" }
                },
                "required": ["path", "content"]
            }),
        ),
        tool(
            "fs_edit",
            "精确替换文件中一段原文(写前自动备份);精确匹配失败会尝试整行宽松匹配,两者均未命中时返回最相近行号及前后各 5 行带行号原文。多处匹配且未设 replace_all=true 会报错。多次失败先用 fs_read 核对原文再重试;仍失败才用 fs_write 整文件重写(覆盖前自动备份),本工具不会自动整文件覆盖。局部修改优先用它;path 支持绝对路径。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目标文件路径,支持绝对路径" },
                    "old": { "type": "string", "description": "待替换的原文片段(优先逐字一致)" },
                    "new": { "type": "string", "description": "替换后的新片段(可为空字符串表示删除)" },
                    "replace_all": { "type": "boolean", "description": "true = 替换所有匹配处;默认仅允许唯一匹配" }
                },
                "required": ["path", "old", "new"]
            }),
        ),
        tool(
            "fs_edit_many",
            "在同一文件按 edits 顺序一次应用多组 old/new 替换,复用精确与整行宽松匹配。任一组失败则全部不落盘、文件保持原字节;未命中失败返回组号、最相近行号及前后各 5 行带行号原文。全部成功只备份一次并原子写入,返回累计 replaced 与最终 bytes/lines/backup_id。多次失败先用 fs_read 核对原文再重试;仍失败才用 fs_write 整文件重写(覆盖前自动备份),本工具不会自动整文件覆盖。path 支持绝对路径。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目标文件路径,支持绝对路径" },
                    "edits": {
                        "type": "array",
                        "minItems": 1,
                        "description": "按顺序应用的原子替换组;任一组失败则整批取消",
                        "items": {
                            "type": "object",
                            "properties": {
                                "old": { "type": "string", "description": "待替换的原文片段" },
                                "new": { "type": "string", "description": "替换后的新片段(可为空字符串表示删除)" },
                                "replace_all": { "type": "boolean", "default": false, "description": "true = 替换本组所有匹配处;默认仅允许唯一匹配" }
                            },
                            "required": ["old", "new"]
                        }
                    }
                },
                "required": ["path", "edits"]
            }),
        ),
        tool(
            "fs_write_begin",
            "开始分批写入大文件:先建临时分片并返回 write_id,目标文件此时不会变动。随后用 fs_write_chunk 逐段追加,最后用 fs_write_finish 落盘。适用于几十万字符以上的长文档/代码,避免单次输出被截断。path 支持绝对路径。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目标文件路径,支持绝对路径" }
                },
                "required": ["path"]
            }),
        ),
        tool(
            "fs_write_chunk",
            "向 fs_write_begin 创建的临时分片追加一段内容(不设大小上限)。返回已累计字节数,用于核对是否写全;未 finish 前不会产生半截的目标文件。",
            json!({
                "type": "object",
                "properties": {
                    "write_id": { "type": "string", "description": "fs_write_begin 返回的 write_id" },
                    "content": { "type": "string", "description": "本次追加的内容(一页即可)" }
                },
                "required": ["write_id", "content"]
            }),
        ),
        tool(
            "fs_write_finish",
            "结束分批写入:备份原文件后把临时分片写入目标路径,返回最终字节数与备份 id。",
            json!({
                "type": "object",
                "properties": {
                    "write_id": { "type": "string", "description": "fs_write_begin 返回的 write_id" }
                },
                "required": ["write_id"]
            }),
        ),
        tool(
            "fs_delete",
            "删除本机文件(删除前自动备份);path 支持绝对路径,仅支持文件。",
            json!({
                "type": "object",
                "properties": { "path": { "type": "string", "description": "文件路径,支持绝对路径" } },
                "required": ["path"]
            }),
        ),
        tool(
            "doc_generate",
            "根据写作需求与素材自动生成并导出 .docx:内部复用当前模型执行 Writer 初稿与 Reviewer 审校,再进行本地重复/占位审计和确定性排版。仅在尚无完整正文时使用;已有 Markdown 正文请改用 fs_export_docx。brief 写明用途、读者、篇幅、风格与必须覆盖的要点,sources 粘贴已查证的原始素材;不要用模型记忆替代事实来源。Reviewer 失败时会保留初稿并在 warnings 明确提示。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目标 .docx 路径,支持绝对路径" },
                    "title": { "type": "string", "description": "文档总标题,正文不会重复该标题" },
                    "brief": { "type": "string", "description": "写作需求:用途、读者、篇幅、语言、风格与必写要点" },
                    "sources": { "type": "string", "description": "已查证素材与来源标注;与 brief 合计最多 6 万字符,无素材可省略" },
                    "subtitle": { "type": "string", "description": "副标题(封面用,可选)" },
                    "template": {
                        "type": "string",
                        "enum": ["official", "paper", "nature-article", "thesis", "book", "lab", "practice", "summary", "notice", "minutes", "general", "whitepaper", "manual", "news"],
                        "description": "文体模板;省略则按标题与需求自动识别;thesis 学位论文 / book 书稿(支持尾注与索引) / whitepaper 品牌白皮书 / manual 版本手册 / news 新闻稿"
                    },
                    "profile": {
                        "type": "string",
                        "enum": ["experiment", "paper", "practice", "general"],
                        "description": "旧版用途参数,优先用 template"
                    },
                    "doc_kind": {
                        "type": "string",
                        "enum": ["article", "experiment-report", "official", "business", "manual", "book", "general"],
                        "description": "文档用途;article / experiment-report 默认启用学术引用与质量检查,其他类型不启用"
                    },
                    "citation_style": {
                        "type": "string",
                        "enum": ["auto", "none", "gb7714", "nature"],
                        "description": "引用样式;auto 按用途选择,显式值优先;none 不处理引用"
                    },
                    "strict_academic": { "type": "boolean", "description": "额外启用 Nature 结构与质量检查;不改变中文字体" },
                    "official_strict": { "type": "boolean", "description": "启用正式公文结构件并强制 official 版式:版头红线、主送、落款、版记与奇偶页码;默认 false,不影响普通 official" },
                    "references": {
                        "type": "array",
                        "description": "CSL-JSON 文献数组;正文用 [@id] 或 [@a; @b] 引用,按首次出现顺序编号并自动生成 References/参考文献",
                        "items": {
                            "type": "object",
                            "required": ["id", "type", "title"],
                            "properties": {
                                "id": { "type": "string" },
                                "type": { "type": "string", "description": "如 article-journal / book / chapter / dataset / preprint / webpage" },
                                "title": { "type": "string" },
                                "author": { "type": "array", "items": { "type": "object", "properties": { "family": { "type": "string" }, "given": { "type": "string" }, "literal": { "type": "string" } } } },
                                "container-title": { "type": "string" },
                                "container-title-short": { "type": "string" },
                                "volume": { "type": "string" }, "issue": { "type": "string" }, "page": { "type": "string" },
                                "publisher": { "type": "string" }, "publisher-place": { "type": "string" },
                                "issued": { "type": "object", "properties": { "date-parts": { "type": "array" } } },
                                "DOI": { "type": "string" }, "URL": { "type": "string" }
                            }
                        }
                    },
                    "toc": { "type": "boolean", "description": "是否生成自动目录;省略时按文体默认" },
                    "meta": {
                        "type": "object",
                        "description": "封面信息;任一项非空即生成封面",
                        "properties": {
                            "author": { "type": "string" },
                            "org": { "type": "string" },
                            "course": { "type": "string" },
                            "date": { "type": "string" },
                            "version": { "type": "string", "description": "文档版本,显示在封面并进入页眉" },
                            "product": { "type": "string", "description": "产品名(白皮书/手册)" },
                            "classification": { "type": "string", "description": "密级/公开范围" },
                            "location": { "type": "string", "description": "成文地点" },
                            "contact": { "type": "string", "description": "媒体或支持联系" }
                        }
                    },
                    "style_pack": {
                        "type": "string",
                        "description": "样式参数包(可选):内置 generic-thesis / generic-brand、参数包 JSON 路径,或参考 .docx 路径(仅读取样式);未知字段明确报错"
                    },
                    "brand": {
                        "type": "string",
                        "description": "品牌令牌(可选):内联 JSON 或工作区内 JSON 路径,字段 primary/accent/text/muted/latin_font/east_asia_font"
                    },
                    "formula_mode": {
                        "type": "string",
                        "enum": ["omml", "svg"],
                        "description": "公式落地方式:omml 为 Word 原生公式(默认);svg 把每式渲染为 SVG 并附 PNG 回退,适合需要固定版式的场景"
                    }
                },
                "required": ["path", "title", "brief"]
            }),
        ),
        tool(
            "fs_export_docx",
            "导出 .docx,自动套用文体版式:Heading 大纲级别、正文首行缩进与行距、三线表/网格表、封面、目录、页眉页码、摘要/关键词、参考文献悬挂缩进、标题自动编号。正文用 Markdown:#/##/### 标题、- 或 1. 列表、| 表格 |、``` 代码块、**粗体**、`行内代码`、> 引用、![图注](图片路径);表题写在表格上一行(如「表 1 …」),图注写在图片下一行。数学公式直接写 LaTeX:$...$ 行内、$$...$$ 独立成行,会转成 Word 原生公式(OMML)。template 可选:official 公文(GB/T 9704,仿宋三号)、paper 论文、thesis 学位论文、book 书稿(支持尾注与索引)、lab 实验报告、practice 实践调研、summary 工作总结、notice 通知、minutes 会议纪要、whitepaper 白皮书、manual 手册、news 新闻稿、general 通用;省略则按标题/正文自动识别。书稿尾注写 `[^标签]: 内容` 并在正文用 `[^标签]` 引用,索引条目写 `{{index:术语}}`。论文传 template=paper 并填 meta,正文写「摘要：」「关键词：」,「## 参考文献」之后的条目按 [1] 悬挂缩进。path 支持绝对路径,自动建目录。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目标路径,如 D:\\报告\\a.docx" },
                    "title": { "type": "string", "description": "文档标题" },
                    "subtitle": { "type": "string", "description": "副标题(封面用,可选)" },
                    "body": { "type": "string", "description": "正文,按 Markdown 解析;表格用管道语法,表题紧邻表格上一行;公式用 $...$ / $$...$$ 写 LaTeX 原式" },
                    "template": {
                        "type": "string",
                        "enum": ["official", "paper", "nature-article", "thesis", "book", "lab", "practice", "summary", "notice", "minutes", "general", "whitepaper", "manual", "news"],
                        "description": "文体模板:official 公文 / paper 论文 / thesis 学位论文 / book 书稿 / lab 实验报告 / practice 实践调研 / summary 工作总结 / notice 通知 / minutes 会议纪要 / whitepaper 品牌白皮书 / manual 版本手册 / news 新闻稿 / general 通用;省略则自动识别"
                    },
                    "profile": {
                        "type": "string",
                        "enum": ["experiment", "paper", "practice", "general"],
                        "description": "旧版用途参数,优先用 template;两者都省略时自动识别"
                    },
                    "doc_kind": {
                        "type": "string",
                        "enum": ["article", "experiment-report", "official", "business", "manual", "book", "general"],
                        "description": "文档用途;article / experiment-report 默认启用学术引用与质量检查,其他类型不启用"
                    },
                    "citation_style": {
                        "type": "string",
                        "enum": ["auto", "none", "gb7714", "nature"],
                        "description": "引用样式;auto 按用途选择,显式值优先;none 不处理引用"
                    },
                    "strict_academic": { "type": "boolean", "description": "额外启用 Nature 结构与质量检查;不改变中文字体" },
                    "official_strict": { "type": "boolean", "description": "启用正式公文结构件并强制 official 版式:版头红线、主送、落款、版记与奇偶页码;默认 false,不影响普通 official" },
                    "references": {
                        "type": "array",
                        "description": "CSL-JSON 文献数组;正文用 [@id] 或 [@a; @b] 引用,按首次出现顺序编号并自动生成 References/参考文献",
                        "items": {
                            "type": "object",
                            "required": ["id", "type", "title"],
                            "properties": {
                                "id": { "type": "string" },
                                "type": { "type": "string", "description": "如 article-journal / book / chapter / dataset / preprint / webpage" },
                                "title": { "type": "string" },
                                "author": { "type": "array", "items": { "type": "object", "properties": { "family": { "type": "string" }, "given": { "type": "string" }, "literal": { "type": "string" } } } },
                                "container-title": { "type": "string" },
                                "container-title-short": { "type": "string" },
                                "volume": { "type": "string" }, "issue": { "type": "string" }, "page": { "type": "string" },
                                "publisher": { "type": "string" }, "publisher-place": { "type": "string" },
                                "issued": { "type": "object", "properties": { "date-parts": { "type": "array" } } },
                                "DOI": { "type": "string" }, "URL": { "type": "string" }
                            }
                        }
                    },
                    "toc": { "type": "boolean", "description": "是否生成自动目录;省略时学术类默认开启" },
                    "meta": {
                        "type": "object",
                        "description": "封面信息;任一项非空即生成封面",
                        "properties": {
                            "author": { "type": "string", "description": "作者/姓名" },
                            "org": { "type": "string", "description": "单位/学院" },
                            "course": { "type": "string", "description": "课程/项目名称" },
                            "date": { "type": "string", "description": "日期" },
                            "version": { "type": "string", "description": "文档版本,显示在封面并进入页眉" },
                            "product": { "type": "string", "description": "产品名(白皮书/手册)" },
                            "classification": { "type": "string", "description": "密级/公开范围" },
                            "location": { "type": "string", "description": "成文地点" },
                            "contact": { "type": "string", "description": "媒体或支持联系" }
                        }
                    },
                    "style_pack": {
                        "type": "string",
                        "description": "样式参数包(可选):内置 generic-thesis / generic-brand、参数包 JSON 路径,或参考 .docx 路径(仅读取样式);未知字段明确报错"
                    },
                    "brand": {
                        "type": "string",
                        "description": "品牌令牌(可选):内联 JSON 或工作区内 JSON 路径,字段 primary/accent/text/muted/latin_font/east_asia_font"
                    },
                    "formula_mode": {
                        "type": "string",
                        "enum": ["omml", "svg"],
                        "description": "公式落地方式:omml 为 Word 原生公式(默认);svg 把每式渲染为 SVG 并附 PNG 回退,适合需要固定版式的场景"
                    }
                },
                "required": ["path", "body"]
            }),
        ),
        tool(
            "fs_export_xlsx",
            "导出 .xlsx(支持多工作表);path 支持绝对路径,自动建目录。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "目标路径,如 D:\\表格\\a.xlsx" },
                    "sheets": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "name": { "type": "string" },
                                "rows": { "type": "array", "items": { "type": "array", "items": { "type": "string" } } }
                            },
                            "required": ["name", "rows"]
                        }
                    }
                },
                "required": ["path", "sheets"]
            }),
        ),
        tool(
            "fs_restore",
            "按备份 id 恢复文件(恢复前再备份,可撤销)。",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string", "description": "备份 id" } },
                "required": ["id"]
            }),
        ),
        tool(
            "zip_extract",
            "把 zip 解包到目标目录(自动跳过越界条目与符号链接);path / dest 支持绝对路径。",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "zip 文件路径,支持绝对路径" },
                    "dest": { "type": "string", "description": "目标目录,支持绝对路径" }
                },
                "required": ["path", "dest"]
            }),
        ),
    ];
    super::docx_fields::add_docx_shared_fields(&mut defs);
    defs.extend(super::media::write_media_tool_defs());
    defs
}
