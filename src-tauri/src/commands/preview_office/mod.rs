//! Office 结构化预览 —— docx / xlsx / pptx 的只读解析入口(M2 §6.2)。
//!
//! 输出结构化 DTO(段落/表格/工作表/幻灯片文本),不还原版式;
//! 前端按 renderer 渲染,失败时回退到元数据卡并保留原因。

mod parse;
#[cfg(test)]
mod tests;

use serde::Serialize;

use crate::commands::preview_source::{PreviewReadInput, resolve_source};

/// 单次预览最多返回的 docx 块数。
pub const MAX_BLOCKS: usize = 2000;
/// docx 文本总字符预算。
pub const MAX_CHARS: usize = 200_000;
/// xlsx 每表最多返回行数。
pub const MAX_ROWS: usize = 500;
/// xlsx 每行最多返回列数。
pub const MAX_COLS: usize = 50;
/// pptx 最多返回页数。
pub const MAX_SLIDES: usize = 200;
/// 解析前文件大小上限(超过直接拒绝,避免占满内存)。
pub const MAX_FILE_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum OfficeDoc {
    Docx {
        name: String,
        blocks: Vec<DocBlock>,
        truncated: bool,
    },
    Xlsx {
        name: String,
        sheets: Vec<Sheet>,
        truncated: bool,
    },
    Pptx {
        name: String,
        slides: Vec<Slide>,
        truncated: bool,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DocBlock {
    Paragraph { text: String },
    Table { rows: Vec<Vec<String>> },
}

#[derive(Debug, Clone, Serialize)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
    pub total_rows: usize,
    pub total_cols: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Slide {
    /// 1-based 页码
    pub index: usize,
    pub texts: Vec<String>,
    pub notes: Vec<String>,
}

/// 解析 Office 文件。路径解析与安全校验都在后端完成,前端只传标识。
#[tauri::command]
pub fn preview_read_office(input: PreviewReadInput) -> Result<OfficeDoc, String> {
    let (path, name) = resolve_source(&input)?;
    let size = std::fs::metadata(&path)
        .map_err(|_| "文件不存在或不可读".to_string())?
        .len();
    if size > MAX_FILE_BYTES {
        return Err(format!(
            "文件 {}MB 超过 Office 预览上限 {}MB",
            size / 1024 / 1024,
            MAX_FILE_BYTES / 1024 / 1024
        ));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "docx" => parse::parse_docx(&path, &name),
        "xlsx" => parse::parse_xlsx(&path, &name),
        "pptx" => parse::parse_pptx(&path, &name),
        _ => Err(format!("不支持的 Office 格式: .{ext}")),
    }
}
