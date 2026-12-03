//! 附件中心 IPC 薄壳：命令路径保持不变，业务职责位于子模块。

mod delete;
mod docs;
mod list;
mod reference;

pub use docs::SessionDoc;
pub use list::{AttachmentEntry, AttachmentReference};

pub(crate) use delete::{
    count_doc_id_refs_on, count_references_on, delete_one_on, delete_with_file_on,
    remove_from_message_on,
};
#[cfg(test)]
pub(crate) use docs::list_session_docs_on;
pub(crate) use list::list_all_on;
#[cfg(test)]
pub(crate) use reference::copy_asset_for_reference_on;
#[cfg(test)]
pub(crate) use reference::display_name_from_path;
#[cfg(test)]
pub(crate) use reference::reuse_parsed_on;
pub(crate) use reference::{find_meta_on, reference_asset_on};

#[tauri::command]
pub async fn list_all_attachments() -> Result<Vec<AttachmentEntry>, String> {
    list::list_all_attachments().await
}

#[tauri::command]
pub async fn list_session_docs(session_id: String) -> Result<Vec<SessionDoc>, String> {
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    docs::list_session_docs_on(&conn, &session_id)
}

#[tauri::command]
pub async fn import_attachment_from_center(
    target_session_id: String,
    source_message_id: i64,
    asset_id: String,
) -> Result<crate::attachment::AttachmentMeta, String> {
    reference::import_attachment_from_center(target_session_id, source_message_id, asset_id).await
}

#[tauri::command]
pub async fn copy_attachment_from_center(
    target_session_id: String,
    source_message_id: i64,
    asset_id: String,
) -> Result<crate::attachment::AttachmentMeta, String> {
    reference::copy_attachment_from_center(target_session_id, source_message_id, asset_id).await
}

#[tauri::command]
pub async fn insert_attachment_to_session(
    session_id: String,
    path: String,
) -> Result<crate::attachment::AttachmentMeta, String> {
    reference::insert_attachment_to_session(session_id, path).await
}

#[tauri::command]
pub async fn delete_attachment(message_id: i64, path: String) -> Result<(), String> {
    delete::delete_attachment(message_id, path).await
}

#[cfg(test)]
#[path = "center_tests.rs"]
mod tests;
