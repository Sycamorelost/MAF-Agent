//! DOCX 解析前置安全闸。
//!
//! `docx-rs 0.4` 仍使用含已知漏洞的 `zip 8.6`。先用项目直接依赖的修复版
//! `zip 9` 只读中央目录：Office Open XML 正常只使用 Stored / Deflated；
//! 加密、AES、旧式 Shrink/Reduce/Implode 及其他编码在进入旧解析器前拒绝。

use std::io::Cursor;

pub(crate) fn read(bytes: &[u8]) -> Result<docx_rs::Docx, String> {
    validate_archive(bytes)?;
    docx_rs::read_docx(bytes).map_err(|e| format!("解析 docx 失败: {e}"))
}

fn validate_archive(bytes: &[u8]) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| format!("docx 不是有效的 OPC/ZIP 包: {e}"))?;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|e| format!("读取 docx 条目失败: {e}"))?;
        let name = entry
            .name()
            .unwrap_or_else(|_| "<未命名单元>".into())
            .into_owned();
        if entry.encrypted() {
            return Err(format!("docx 条目 {name} 已加密,无法安全解析"));
        }
        if !matches!(
            entry.compression(),
            zip::CompressionMethod::Stored | zip::CompressionMethod::Deflated
        ) {
            return Err(format!(
                "docx 条目 {name} 使用不支持的压缩格式 {:?};仅允许 Stored / Deflated",
                entry.compression()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normal_docx() -> Vec<u8> {
        let doc = docx_rs::Docx::new()
            .add_paragraph(
                docx_rs::Paragraph::new().add_run(docx_rs::Run::new().add_text("安全解析")),
            )
            .build();
        let mut out = Cursor::new(Vec::new());
        doc.pack(&mut out).unwrap();
        out.into_inner()
    }

    fn central_directory_offset(bytes: &[u8]) -> usize {
        bytes
            .windows(4)
            .position(|window| window == b"PK\x01\x02")
            .unwrap()
    }

    #[test]
    fn accepts_standard_office_docx() {
        let doc = read(&normal_docx()).unwrap();
        assert_eq!(doc.document.children.len(), 1);
    }

    #[test]
    fn rejects_legacy_compression_before_docx_rs() {
        let mut bytes = normal_docx();
        let central = central_directory_offset(&bytes);
        // 本地头 +8 / 中央目录 +10 是压缩方法；1 = Shrink（旧式解码器受影响）。
        bytes[8..10].copy_from_slice(&1u16.to_le_bytes());
        bytes[central + 10..central + 12].copy_from_slice(&1u16.to_le_bytes());
        // zip 9 会在 by_index 阶段直接拒绝不支持的旧式方法。
        assert!(read(&bytes).is_err());
    }

    #[test]
    fn rejects_encrypted_entries_before_docx_rs() {
        let mut bytes = normal_docx();
        let central = central_directory_offset(&bytes);
        // 本地头 +6 / 中央目录 +8 是通用标志；bit 0 表示加密。
        bytes[6] |= 1;
        bytes[central + 8] |= 1;
        // zip 9 会在 by_index 阶段要求密码，因此不会进入 docx-rs。
        assert!(read(&bytes).is_err());
    }
}
