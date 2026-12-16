//! Skills 列表：设置页展示当前生效层、解析失败与 agent↔skill 冲突。

use crate::skills::{self, SkillListResult};

/// 列出当前工作区可见的 Skills（内置 / 全局 / 项目），不加载正文。
/// 返回聚合结果:skills 列表、parse_errors（M2）、conflicts（M5）。
#[tauri::command]
pub async fn list_skills(session_id: Option<String>) -> SkillListResult {
    skills::list(session_id.as_deref())
}

/// M2:在全局 skills 目录下新建一个 SKILL.md 骨架。
/// 前端「新建 Skill」对话框调用;成功返回创建的文件绝对路径。
#[tauri::command]
pub async fn create_skill(
    name: String,
    description: String,
    triggers: Vec<String>,
) -> Result<String, String> {
    let refs: Vec<&str> = triggers.iter().map(|s| s.as_str()).collect();
    skills::create_skill(&name, &description, &refs)
}
