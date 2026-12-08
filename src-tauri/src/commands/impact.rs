//! N3:影响面分析命令(只读;供检查器「验证」卡展示建议测试)。

/// 分析变更文件的一跳影响面。
#[tauri::command]
pub async fn impact_analyze(
    paths: Vec<String>,
    session_id: Option<String>,
) -> Result<crate::fs::impact::Impact, String> {
    crate::fs::impact::analyze(&paths, session_id.as_deref())
}
