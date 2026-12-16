//! N3/P7:影响面分析命令(只读;供检查器「验证」卡展示建议测试)。
//!
//! `depth` 为可选跳数(1~3,默认 2):1 只看直接依赖,2 追加一跳间接。

/// 分析变更文件的影响面。
#[tauri::command]
pub async fn impact_analyze(
    paths: Vec<String>,
    session_id: Option<String>,
    depth: Option<u8>,
) -> Result<crate::fs::impact::Impact, String> {
    crate::fs::impact::analyze(&paths, session_id.as_deref(), depth)
}
