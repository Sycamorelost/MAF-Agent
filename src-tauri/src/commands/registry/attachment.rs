//! 命令注册片段：附件与预览（含文档预检索）。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
    // attachment(迭代 D1 / F7 附件中心);命令注册使用子模块原始路径。
    crate::commands::attachment::save::save_attachment,
    crate::commands::attachment::save::save_attachment_from_path,
    crate::commands::attachment::save::extract_text_preview,
    crate::commands::attachment::save::read_attachment_data,
    crate::commands::attachment::save::preview_get_asset_info,
    crate::commands::attachment::save::preview_get_asset_info_by_path,
    crate::commands::attachment::save::preview_read_attachment_text,
    // M2 Office 结构化预览(docx/xlsx/pptx)
    crate::commands::preview_office::preview_read_office,
    // 统一 ZIP 预览(附件/产物/工作区)
    crate::commands::preview_zip::preview_read_zip,
    // 统一二进制预览(附件/产物/工作区)
    crate::commands::preview_binary::preview_read_binary,
    crate::commands::attachment::center::list_all_attachments,
    crate::commands::attachment::center::insert_attachment_to_session,
    crate::commands::attachment::center::delete_attachment,
    // 会话级文档清单 + 附件中心导入(复用已解析块,不重新提取)
    crate::commands::attachment::center::list_session_docs,
    crate::commands::attachment::center::import_attachment_from_center,
    crate::commands::attachment::center::copy_attachment_from_center,
    // 附件中心增强(F7.1):批量清理 / 失败重试 / 拒绝原因留存
    crate::commands::attachment_center::delete_attachments_batch,
    crate::commands::attachment_center::retry_attachment_extract,
    crate::commands::attachment_rejects::record_attachment_rejects,
    crate::commands::attachment_rejects::list_attachment_rejects,
    crate::commands::attachment_rejects::clear_attachment_rejects,
    // 文档预检索(R4:发送前本地检索,不依赖模型主动调工具)
    crate::commands::doc::doc_prefetch,
}
