//! `request_user_decision` 的 function-calling 定义。

use serde_json::json;

use super::tool;
use crate::provider::ToolDef;

/// 会话底部需求决策卡:一次合并 1—3 个关联问题,用户选择或补充后原任务继续。
pub fn request_user_decision_def() -> ToolDef {
    tool(
        "request_user_decision",
        "在关键方向选择会明显改变交付结果时,向用户发起一张会话底部决策卡(1—3 个关联问题)。适用于需求范围、技术栈、文体与受众、渠道与卖点、视觉风格、数据口径、交付格式、失败后的修复策略等。\
         用户已给出答案、要求「自行决定/别问我」、或可从代码/项目规则可靠推断时不要询问;不要为同一问题重复发卡,也不要把问题埋在普通正文或工具日志里。\
         本工具不是权限审批:任何选项都不构成工具授权。",
        json!({
            "type":"object",
            "properties":{
                "topic":{"type":"string","description":"决策主题,如「项目技术方案」「文章风格与受众」,不超过 200 字"},
                "stage":{
                    "type":"string",
                    "enum":["planning","execution","review","delivery"],
                    "description":"决策所处阶段,仅用于归组与审计"
                },
                "source":{
                    "type":"string",
                    "enum":["model","workflow","tool"],
                    "default":"model",
                    "description":"请求来源;内置工作流填 workflow,工具执行发现必须选择时填 tool"
                },
                "questions":{
                    "type":"array",
                    "minItems":1,
                    "maxItems":3,
                    "description":"同一阶段的关联问题合并成一张卡,避免连续弹出多张卡",
                    "items":{
                        "type":"object",
                        "properties":{
                            "id":{"type":"string","description":"稳定 id:1—64 位字母/数字/-/_"},
                            "prompt":{"type":"string","description":"问题正文,面向用户,不超过 2000 字"},
                            "context":{"type":"string","description":"可选背景,帮助用户判断"},
                            "required":{"type":"boolean","default":true,"description":"是否必答;可跳过的问题显式设为 false"},
                            "selection_mode":{"type":"string","enum":["single","multiple","open"],"default":"single"},
                            "allow_custom":{"type":"boolean","default":true,"description":"是否允许填写其他方案/补充要求"},
                            "options":{
                                "type":"array",
                                "maxItems":8,
                                "description":"动态候选方案;open 模式可省略",
                                "items":{
                                    "type":"object",
                                    "properties":{
                                        "id":{"type":"string","description":"稳定 id"},
                                        "title":{"type":"string","description":"方案标题,不超过 200 字"},
                                        "description":{"type":"string","description":"可选说明/推荐理由"}
                                    },
                                    "required":["id","title"]
                                }
                            },
                            "recommended":{"type":"array","items":{"type":"string"},"description":"推荐项 id,仅作提示,不能替用户提交"},
                            "recommended_reason":{"type":"string","description":"推荐理由,不超过 1000 字"}
                        },
                        "required":["id","prompt"]
                    }
                }
            },
            "required":["topic","questions"]
        }),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn schema_limits_and_required_fields() {
        let def = super::request_user_decision_def();
        assert_eq!(def.function.name, "request_user_decision");
        let params = def.function.parameters.expect("必须有参数");
        assert_eq!(params.pointer("/properties/questions/maxItems").unwrap(), 3);
        assert_eq!(
            params
                .pointer("/properties/questions/items/properties/options/maxItems")
                .unwrap(),
            8
        );
        let required = params.pointer("/required").unwrap().as_array().unwrap();
        assert!(required.iter().any(|v| v == "topic"));
        assert!(required.iter().any(|v| v == "questions"));
    }
}
