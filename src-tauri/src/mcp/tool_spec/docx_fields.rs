use serde_json::json;

use crate::provider::ToolDef;

/// 两个 DOCX 工具共享公文结构件与引用导入字段,避免大型 json! 宏重复展开。
pub(super) fn add_docx_shared_fields(defs: &mut [ToolDef]) {
    let fields = json!({
        "copy_number": { "type": "string", "description": "公文份号,仅 official_strict" },
        "secrecy_period": { "type": "string", "description": "保密期限;密级复用 classification" },
        "urgency": { "type": "string", "description": "紧急程度,如 特急 / 加急" },
        "document_number": { "type": "string", "description": "发文字号,如 ××〔2026〕3号" },
        "signer": { "type": "string", "description": "签发人" },
        "recipient": { "type": "string", "description": "主送机关" },
        "attachments": { "type": "array", "items": { "type": "string" }, "description": "附件说明,按顺序编号" },
        "annotation": { "type": "string", "description": "附注,如联系人及电话" },
        "cc": { "type": "array", "items": { "type": "string" }, "description": "抄送机关" },
        "printed_by": { "type": "string", "description": "印发机关" },
        "print_date": { "type": "string", "description": "印发日期" }
    });
    let fields = fields.as_object().expect("公文字段必须是对象");
    let import_fields = json!({
        "bibtex": { "type": "string", "description": "本地解析的 BibTeX 文本(最多 1 MiB),与 references 合并;不支持宏展开" },
        "dois": { "type": "array", "items": { "type": "string" }, "maxItems": 20, "description": "通过 Crossref 导入 DOI 元数据,与 references/bibtex 合并;需要网络" }
    });
    let import_fields = import_fields.as_object().expect("引用导入字段必须是对象");
    for def in defs
        .iter_mut()
        .filter(|d| matches!(d.function.name.as_str(), "doc_generate" | "fs_export_docx"))
    {
        let Some(params) = def.function.parameters.as_mut() else {
            continue;
        };
        if let Some(meta) = params
            .pointer_mut("/properties/meta/properties")
            .and_then(serde_json::Value::as_object_mut)
        {
            for (key, value) in fields {
                meta.insert(key.clone(), value.clone());
            }
        }
        if let Some(properties) = params
            .get_mut("properties")
            .and_then(serde_json::Value::as_object_mut)
        {
            for (key, value) in import_fields {
                properties.insert(key.clone(), value.clone());
            }
        }
    }
}
