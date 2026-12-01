//! 同一文件的多组原子文本替换。

use serde::Deserialize;
use std::path::Path;

use crate::fs::backup;

use super::common::{audit, count_lines, write_atomic};
use super::edit::{EditResult, read_editable_text, replace_text};
use super::io::root_for_session;

#[derive(Debug, Clone, Deserialize)]
pub struct EditManyItem {
    pub old: String,
    pub new: String,
    #[serde(default)]
    pub replace_all: bool,
}

/// 按顺序应用多组替换;全部成功后才备份并落盘,任一组失败均不修改文件。
pub fn edit_many_text(
    rel: &str,
    edits: &[EditManyItem],
    session_id: Option<&str>,
) -> Result<EditResult, String> {
    let root = root_for_session(session_id)?;
    edit_many_text_in(&root, rel, edits, &backup::backup_dir())
}

pub(crate) fn edit_many_text_in(
    root: &Path,
    rel: &str,
    edits: &[EditManyItem],
    backup_base: &Path,
) -> Result<EditResult, String> {
    if edits.is_empty() {
        return Err("edits 不能为空:请至少提供一组 old/new 替换".into());
    }
    let (path, text) = read_editable_text(root, rel)?;
    let mut updated = text;
    let mut replaced = 0usize;
    for (index, edit) in edits.iter().enumerate() {
        let (next, count) = replace_text(&updated, rel, &edit.old, &edit.new, edit.replace_all)
            .map_err(|e| {
                format!(
                    "第 {} 组编辑失败:{e}。任一组失败则全部不落盘,文件保持原字节不变",
                    index + 1
                )
            })?;
        updated = next;
        replaced += count;
    }

    let backup_id = backup::snapshot_in(backup_base, root, &path, None, None)?;
    write_atomic(&path, updated.as_bytes())?;
    audit("fs_edit_many", rel, updated.len());
    Ok(EditResult {
        rel: rel.to_string(),
        replaced,
        bytes: updated.len() as u64,
        lines: count_lines(&updated),
        backup_id,
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{EditManyItem, edit_many_text_in};

    fn fixture(name: &str) -> (PathBuf, PathBuf) {
        let id = uuid::Uuid::new_v4();
        let root = std::env::temp_dir().join(format!("maf-edit-many-{name}-{id}"));
        let backup = std::env::temp_dir().join(format!("maf-edit-many-bak-{name}-{id}"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&backup).unwrap();
        (root, backup)
    }

    fn item(old: &str, new: &str, replace_all: bool) -> EditManyItem {
        EditManyItem {
            old: old.into(),
            new: new.into(),
            replace_all,
        }
    }

    fn backup_count(base: &PathBuf) -> usize {
        std::fs::read_dir(base).unwrap().count()
    }

    #[test]
    fn edit_many_applies_exact_and_fuzzy_edits_and_backs_up_once() {
        let (root, backup) = fixture("success");
        let original = "alpha\n他说“你好”—结束\nalpha\n";
        std::fs::write(root.join("doc.txt"), original).unwrap();

        let result = edit_many_text_in(
            &root,
            "doc.txt",
            &[
                item("alpha", "A", true),
                item("他说\"你好\"-结束", "改写", false),
            ],
            &backup,
        )
        .unwrap();

        let expected = "A\n改写\nA\n";
        assert_eq!(
            std::fs::read_to_string(root.join("doc.txt")).unwrap(),
            expected
        );
        assert_eq!(result.replaced, 3);
        assert_eq!(result.bytes, expected.len() as u64);
        assert_eq!(result.lines, 3);
        let id = result.backup_id.expect("成功批量编辑应只生成一个备份");
        assert_eq!(backup_count(&backup), 1);
        assert_eq!(
            std::fs::read_to_string(backup.join(id).join("payload")).unwrap(),
            original
        );
        std::fs::remove_dir_all(root).ok();
        std::fs::remove_dir_all(backup).ok();
    }

    #[test]
    fn edit_many_match_failure_leaves_bytes_and_backups_untouched() {
        let (root, backup) = fixture("failure");
        let original = b"repeat\nrepeat\nunchanged\n";
        std::fs::write(root.join("doc.txt"), original).unwrap();

        let error = edit_many_text_in(
            &root,
            "doc.txt",
            &[item("repeat", "changed", false)],
            &backup,
        )
        .expect_err("多匹配且未开 replace_all 必须失败");

        assert!(error.contains("出现 2 次"), "got: {error}");
        assert!(error.contains("全部不落盘"), "got: {error}");
        assert_eq!(std::fs::read(root.join("doc.txt")).unwrap(), original);
        assert_eq!(backup_count(&backup), 0, "匹配失败不应创建备份");
        std::fs::remove_dir_all(root).ok();
        std::fs::remove_dir_all(backup).ok();
    }

    #[test]
    fn edit_many_later_failure_discards_earlier_successful_replacements() {
        let (root, backup) = fixture("later-failure");
        let original = b"start\nnearest value = 42;\nend\n";
        std::fs::write(root.join("doc.txt"), original).unwrap();

        let error = edit_many_text_in(
            &root,
            "doc.txt",
            &[
                item("start", "changed", false),
                item("nearest value = 43;", "x", false),
            ],
            &backup,
        )
        .expect_err("后一组未匹配时整批必须失败");

        assert!(error.contains("第 2 组"), "got: {error}");
        assert!(error.contains("第 2 行"), "got: {error}");
        assert!(error.contains("2 | nearest value = 42;"), "got: {error}");
        assert_eq!(
            std::fs::read(root.join("doc.txt")).unwrap(),
            original,
            "前一组已在内存成功后,目标文件仍必须保持原字节"
        );
        assert_eq!(backup_count(&backup), 0);
        std::fs::remove_dir_all(root).ok();
        std::fs::remove_dir_all(backup).ok();
    }

    #[test]
    fn edit_failure_includes_nearest_line_and_five_lines_of_context() {
        let (root, backup) = fixture("context");
        let mut lines: Vec<String> = (1..=15).map(|n| format!("line-{n:02}")).collect();
        lines[7] = "let answer = 42;".into();
        std::fs::write(root.join("doc.txt"), lines.join("\n")).unwrap();

        let error = super::super::edit::edit_text_in(
            &root,
            "doc.txt",
            "let answer = 43;",
            "x",
            false,
            &backup,
        )
        .expect_err("未匹配必须失败");

        assert!(error.contains("最接近的是第 8 行"), "got: {error}");
        assert!(error.contains("3 | line-03"), "缺少前 5 行起点:{error}");
        assert!(error.contains("13 | line-13"), "缺少后 5 行终点:{error}");
        assert!(
            !error.contains("2 | line-02"),
            "片段不应超过前 5 行:{error}"
        );
        assert!(
            !error.contains("14 | line-14"),
            "片段不应超过后 5 行:{error}"
        );
        std::fs::remove_dir_all(root).ok();
        std::fs::remove_dir_all(backup).ok();
    }
}
