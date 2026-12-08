//! AI 生成声明模板（S2-5）。
//!
//! 导出 docx 前可选择在文末追加一段声明；声明本身是固定模板，不写任何关于"是否真的 AI 写的"的判断。
//! 作者自行承担声明内容的选择。

/// 声明模板：带可选的署名/日期占位。
pub(crate) fn template(author: &str) -> String {
    format!(
        "\n\n---\n\n**创作声明**\n\n本文为虚构创作，文中所述人物、地点、事件均为虚构，如有雷同纯属巧合。\n\n创作过程中，作者使用了 AI 辅助工具协助完成大纲构思、章节续写与一致性检查。最终的人物设定、核心情节与价值取向由作者本人负责。\n\n作者：{author}\n日期：本项目导出日\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_contains_author() {
        let d = template("张三");
        assert!(d.contains("张三"));
        assert!(d.contains("AI 辅助工具"));
    }
}
