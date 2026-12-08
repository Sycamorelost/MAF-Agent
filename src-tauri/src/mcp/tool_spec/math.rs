//! `math_run` / `math_check` schema：受控执行建模/统计脚本 + 建模产物机械校验。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

pub fn math_run_tool_def() -> ToolDef {
    tool(
        "math_run",
        "执行数学建模/统计脚本（python/r），用于求解、回归、数值实验与出图。运行前固定随机种子并禁用 Python 网络，超时30-300s，输出按 max_output_chars 截断且完整落盘；相对路径以工作区为根，图表等产物写入环境变量 MATH_RUN_OUT_DIR 指向的本次运行目录。依赖缺失只报缺口，不自动安装；同一脚本连续失败3次将被拒绝，请先读 stderr 改写脚本（最多自动修复2轮）。",
        json!({
            "type": "object",
            "properties": {
                "language": {
                    "type": "string",
                    "enum": ["python", "r"],
                    "default": "python",
                    "description": "脚本语言；r 需要本机 Rscript"
                },
                "script_path": {
                    "type": "string",
                    "description": "工作区内的脚本路径；与 code 二选一"
                },
                "code": {
                    "type": "string",
                    "description": "脚本正文；与 script_path 二选一"
                },
                "inputs": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "只读输入文件（工作区内路径），不存在会直接拒绝"
                },
                "seed": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": 4_294_967_295u64,
                    "default": 0,
                    "description": "随机种子；同种子同脚本可复现"
                },
                "timeout_secs": {
                    "type": "integer",
                    "minimum": 30,
                    "maximum": 300,
                    "default": 120,
                    "description": "超时秒数；超时即终止进程树"
                },
                "max_output_chars": {
                    "type": "integer",
                    "minimum": 1000,
                    "maximum": 20000,
                    "default": 8000,
                    "description": "回显输出上限；超出部分写入本次运行目录的 output.log"
                }
            }
        }),
    )
}

pub fn math_check_tool_def() -> ToolDef {
    tool(
        "math_check",
        "建模产物机械校验。action=symbols 查符号表/量纲/假设引用（text_path）；contract 查 CSV 数据契约（data_path + contract 可选，违规阻断求解）；numeric 逐项容差断言（checks 或 results_path）；stat 正态性/方差齐性/效应量/多重比较校正（groups + pvalues）；manifest 生成或校验 model_manifest.json（scripts/inputs/outputs/seed/run_command，verify=true 只核对哈希）；template 取模型模板（lp/regression/ode/evaluation/grey/montecarlo）；competition 取赛事三段 gate（cse/mcm/grader）。判不出来的会明说「无法判定」，不会给假通过。",
        json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": ["symbols", "contract", "numeric", "stat", "manifest", "template", "competition"],
                    "description": "校验类别"
                },
                "text_path": { "type": "string", "description": "symbols: 工作区内的 markdown 正文路径" },
                "data_path": { "type": "string", "description": "contract: 工作区内的 CSV/TSV 路径" },
                "contract": {
                    "type": "array",
                    "description": "contract: 列契约；留空只推断不校验",
                    "items": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string" },
                            "type": { "type": "string", "enum": ["number", "text", "date", "bool", "any"] },
                            "required": { "type": "boolean" },
                            "min": { "type": "number" },
                            "max": { "type": "number" },
                            "max_missing_rate": { "type": "number" }
                        }
                    }
                },
                "max_missing_rate": { "type": "number", "description": "contract: 未单独声明时的缺失率上限，默认 0" },
                "checks": {
                    "type": "array",
                    "description": "numeric: 逐项断言",
                    "items": {
                        "type": "object",
                        "properties": {
                            "label": { "type": "string" },
                            "actual": {},
                            "expected": {},
                            "abs_tol": { "type": "number" },
                            "rel_tol": { "type": "number" }
                        }
                    }
                },
                "results_path": { "type": "string", "description": "numeric: 含 {\"checks\": [...]} 的 JSON 路径" },
                "groups": {
                    "type": "array",
                    "description": "stat: 分组样本",
                    "items": {
                        "type": "object",
                        "properties": {
                            "label": { "type": "string" },
                            "values": { "type": "array", "items": { "type": "number" } }
                        }
                    }
                },
                "groups_path": { "type": "string", "description": "stat: 含 {\"groups\": [...]} 的 JSON 路径" },
                "pvalues": { "type": "array", "items": { "type": "number" }, "description": "stat: 待做多重比较校正的 p 值" },
                "correction": { "type": "string", "enum": ["bh", "holm"], "description": "stat: 校正方法，默认 bh" },
                "scripts": { "type": "array", "items": { "type": "string" }, "description": "manifest: 脚本路径" },
                "inputs": { "type": "array", "items": { "type": "string" }, "description": "manifest: 输入文件" },
                "outputs": { "type": "array", "items": { "type": "string" }, "description": "manifest: 输出文件" },
                "dependencies": { "type": "array", "items": { "type": "string" }, "description": "manifest: 依赖及版本" },
                "run_command": { "type": "string", "description": "manifest: 复现用命令" },
                "seed": { "type": "integer", "minimum": 0, "description": "manifest: 随机种子" },
                "verify": { "type": "boolean", "description": "manifest: true 时只重算哈希并比对" },
                "template": { "type": "string", "description": "template: 模板 id；留空列出全部" },
                "contest": { "type": "string", "enum": ["cse", "mcm", "grader"], "description": "competition: 赛事类型" }
            },
            "required": ["action"]
        }),
    )
}
