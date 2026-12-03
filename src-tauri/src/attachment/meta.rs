use serde::{Deserialize, Serialize};

/// 文件名安全化，保留 CJK 并限制长度。
pub fn sanitize_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    let cleaned = cleaned.replace("..", "__");
    if cleaned.is_empty() {
        "file".into()
    } else {
        cleaned
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AttachmentKind {
    Docx,
    Xlsx,
    Pdf,
    Pptx,
    Epub,
    Html,
    Text,
    Image,
    Other,
}

impl AttachmentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Docx => "docx",
            Self::Xlsx => "xlsx",
            Self::Pdf => "pdf",
            Self::Pptx => "pptx",
            Self::Epub => "epub",
            Self::Html => "html",
            Self::Text => "text",
            Self::Image => "image",
            Self::Other => "other",
        }
    }
}

/// 按文件扩展名分类，大小写不敏感。
pub fn classify(file_name: &str) -> AttachmentKind {
    let ext = file_name
        .rsplit('.')
        .next()
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "docx" => AttachmentKind::Docx,
        "xlsx" | "xlsm" | "xls" | "xla" | "xlsb" | "ods" => AttachmentKind::Xlsx,
        "pdf" => AttachmentKind::Pdf,
        "pptx" => AttachmentKind::Pptx,
        "epub" => AttachmentKind::Epub,
        "html" | "htm" => AttachmentKind::Html,
        "txt" | "md" | "markdown" | "text" | "log" | "csv" | "tsv" | "json" | "yaml" | "yml"
        | "toml" | "ini" | "conf" => AttachmentKind::Text,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => AttachmentKind::Image,
        _ => AttachmentKind::Other,
    }
}

/// 消息中的附件展示快照；资产与引用的真实关系存于 v44 数据表。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentMeta {
    /// 本次引用展示的文件名，可与资产默认名不同。
    pub name: String,
    /// 资产规范路径；历史数据中可能是原始落盘路径。
    pub path: String,
    /// 类别:docx / xlsx / pdf / text / image / other。
    pub kind: String,
    pub size: u64,
    pub extracted_text: Option<String>,
    #[serde(default)]
    pub doc_id: Option<String>,
    #[serde(default)]
    pub chunk_count: Option<usize>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub extract_note: Option<String>,
    /// 完整内容 SHA-256；缺失文件的历史记录使用 missing: 前缀占位。
    #[serde(default)]
    pub asset_id: Option<String>,
    /// 消息落库后绑定的引用 id；草稿阶段必须为 None。
    #[serde(default)]
    pub reference_id: Option<String>,
}
