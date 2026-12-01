//! Worker 写 scope 校验与失败回滚日志；只记录工具真实执行结果。

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;

use crate::provider::ToolCall;

use super::Role;

#[derive(Default)]
pub(super) struct WriteJournal {
    changes: Vec<FileChange>,
    chunks: HashMap<String, String>,
    root: Option<PathBuf>,
}

struct FileChange {
    path: String,
    target: PathBuf,
    root: PathBuf,
    first_backup: Option<String>,
}

impl WriteJournal {
    pub(super) fn isolated(root: PathBuf) -> Self {
        Self {
            root: Some(root),
            ..Self::default()
        }
    }

    fn root(&self, session_id: Option<&str>) -> Result<PathBuf, String> {
        match &self.root {
            Some(root) => Ok(root.clone()),
            None => crate::fs::paths::resolve_workspace_root(session_id),
        }
    }

    pub(super) fn validate(
        &self,
        role: Role,
        scope: &[String],
        session_id: Option<&str>,
        calls: &[ToolCall],
    ) -> Result<(), String> {
        if role != Role::Worker {
            return Ok(());
        }
        for call in calls {
            let name = call.function.name.as_str();
            if !is_file_write(name) {
                continue;
            }
            let Ok(args) = serde_json::from_str::<Value>(&call.function.arguments) else {
                continue; // 参数错误由 dispatcher 统一回填，不在此重复解释。
            };
            let Some(path) = self.requested_path(name, &args)? else {
                continue; // 缺 path/write_id 由具体工具返回可操作的参数错误。
            };
            if scope.is_empty() {
                return Err(format!(
                    "Worker 未声明写 scope，已阻止 `{name}` 修改 `{path}`。"
                ));
            }
            let root = self.root(session_id)?;
            let target = crate::fs::paths::resolve_guarded(&root, &path)?;
            let allowed = scope.iter().any(|allowed| {
                crate::fs::paths::resolve_guarded(&root, allowed)
                    .map(|base| {
                        super::scope::overlap(
                            &super::scope::normalize(&base.to_string_lossy()),
                            &super::scope::normalize(&target.to_string_lossy()),
                        )
                    })
                    .unwrap_or(false)
            });
            if !allowed {
                return Err(format!(
                    "Worker 写路径 `{path}` 超出声明 scope [{}]，已阻止执行。",
                    scope.join(", ")
                ));
            }
        }
        Ok(())
    }

    fn requested_path(&self, name: &str, args: &Value) -> Result<Option<String>, String> {
        if matches!(
            name,
            "fs_write" | "fs_edit" | "fs_edit_many" | "fs_write_begin" | "fs_delete"
        ) {
            return Ok(args
                .get("path")
                .and_then(Value::as_str)
                .filter(|p| !p.trim().is_empty())
                .map(str::to_owned));
        }
        let id = args.get("write_id").and_then(Value::as_str).unwrap_or("");
        if id.is_empty() {
            return Ok(None);
        }
        self.chunks
            .get(id)
            .cloned()
            .map(Some)
            .ok_or_else(|| format!("分批写入 `{id}` 不是由当前 Worker 创建，已阻止跨任务操作。"))
    }

    /// 记录成功结果；首次备份与新建前状态决定失败时如何回滚。
    pub(super) fn record(
        &mut self,
        name: &str,
        args: &Value,
        content: &str,
        session_id: Option<&str>,
    ) -> Option<String> {
        let value = serde_json::from_str::<Value>(content).ok()?;
        if name == "fs_write_begin" {
            let id = value.get("write_id").and_then(Value::as_str)?;
            let path = value.get("path").and_then(Value::as_str)?;
            self.chunks.insert(id.into(), path.into());
            return None;
        }
        if !matches!(
            name,
            "fs_write" | "fs_edit" | "fs_edit_many" | "fs_write_finish" | "fs_delete"
        ) {
            return None;
        }
        let path = value
            .get("rel")
            .or_else(|| value.get("path"))
            .and_then(Value::as_str)
            .or_else(|| args.get("path").and_then(Value::as_str))?
            .to_owned();
        let backup = value
            .get("backup_id")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let root = self.root(session_id).ok()?;
        let target = crate::fs::paths::resolve_guarded(&root, &path).ok()?;
        if let Some(existing) = self.changes.iter_mut().find(|c| c.target == target) {
            existing.path = path.clone();
        } else {
            self.changes.push(FileChange {
                path: path.clone(),
                target,
                root,
                first_backup: backup,
            });
        }
        Some(path)
    }

    pub(super) fn files(&self) -> Vec<String> {
        self.changes.iter().map(|c| c.path.clone()).collect()
    }

    /// 只回滚已经实际修改的目标；恢复最早的备份，新建文件则删除。
    pub(super) fn rollback(&self) -> Vec<String> {
        let mut restored = 0usize;
        let mut errors = Vec::new();
        for change in self.changes.iter().rev() {
            let result = if let Some(id) = &change.first_backup {
                crate::fs::backup::restore(&change.root, id).map(|_| ())
            } else if change.target.exists() {
                std::fs::remove_file(&change.target).map_err(|e| e.to_string())
            } else {
                Ok(())
            };
            match result {
                Ok(()) => restored += 1,
                Err(e) => errors.push(format!("回滚 `{}` 失败:{e}", change.path)),
            }
        }
        let mut notes = vec![format!("Worker 失败，已回滚 {restored} 个实际修改文件。")];
        notes.extend(errors);
        notes
    }
}

fn is_file_write(name: &str) -> bool {
    matches!(
        name,
        "fs_write"
            | "fs_edit"
            | "fs_edit_many"
            | "fs_write_begin"
            | "fs_write_chunk"
            | "fs_write_finish"
            | "fs_delete"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::ToolCallFunction;

    fn call(name: &str, args: Value) -> ToolCall {
        ToolCall {
            id: "c1".into(),
            r#type: "function".into(),
            function: ToolCallFunction {
                name: name.into(),
                arguments: args.to_string(),
            },
        }
    }

    #[test]
    fn scope_is_enforced_for_direct_and_chunked_writes() {
        let dir = std::env::temp_dir().join(format!("maf-journal-{}", uuid::Uuid::new_v4()));
        let allowed = dir.join("src/a.rs");
        let denied = dir.join("other/a.rs");
        let calls = [call(
            "fs_write",
            serde_json::json!({"path": allowed, "content": "x"}),
        )];
        let mut journal = WriteJournal::default();
        assert!(
            journal
                .validate(
                    Role::Worker,
                    &[dir.join("src").to_string_lossy().into()],
                    None,
                    &calls
                )
                .is_ok()
        );
        let calls = [call(
            "fs_write",
            serde_json::json!({"path": denied, "content": "x"}),
        )];
        assert!(
            journal
                .validate(
                    Role::Worker,
                    &[dir.join("src").to_string_lossy().into()],
                    None,
                    &calls
                )
                .is_err()
        );
        assert!(journal.validate(Role::Worker, &[], None, &calls).is_err());

        let begin = [call(
            "fs_write_begin",
            serde_json::json!({"path": allowed, "mode": "overwrite"}),
        )];
        assert!(
            journal
                .validate(
                    Role::Worker,
                    &[dir.join("src").to_string_lossy().into()],
                    None,
                    &begin
                )
                .is_ok()
        );
        journal.record(
            "fs_write_begin",
            &serde_json::json!({}),
            &serde_json::json!({"write_id":"w1","path":allowed}).to_string(),
            None,
        );
        let finish = [call(
            "fs_write_finish",
            serde_json::json!({"write_id":"w1"}),
        )];
        assert!(
            journal
                .validate(
                    Role::Worker,
                    &[dir.join("src").to_string_lossy().into()],
                    None,
                    &finish
                )
                .is_ok()
        );
        let foreign = [call(
            "fs_write_finish",
            serde_json::json!({"write_id":"other"}),
        )];
        assert!(
            journal
                .validate(
                    Role::Worker,
                    &[dir.to_string_lossy().into()],
                    None,
                    &foreign
                )
                .is_err()
        );
    }

    #[test]
    fn edit_many_obeys_scope_and_can_be_rolled_back() {
        let dir = std::env::temp_dir().join(format!("maf-journal-many-{}", uuid::Uuid::new_v4()));
        let allowed = dir.join("src/new.txt");
        std::fs::create_dir_all(allowed.parent().unwrap()).unwrap();
        let scope = vec![dir.join("src").to_string_lossy().into_owned()];
        let mut journal = WriteJournal::default();
        let edit = call(
            "fs_edit_many",
            serde_json::json!({"path": allowed, "edits": [{"old":"a","new":"b"}]}),
        );
        assert!(
            journal
                .validate(Role::Worker, &scope, None, &[edit])
                .is_ok()
        );
        let denied = call(
            "fs_edit_many",
            serde_json::json!({"path": dir.join("other/new.txt"), "edits": []}),
        );
        assert!(
            journal
                .validate(Role::Worker, &scope, None, &[denied])
                .is_err()
        );

        std::fs::write(&allowed, "new").unwrap();
        let content = serde_json::json!({"rel": allowed, "backup_id": null}).to_string();
        assert_eq!(
            journal.record("fs_edit_many", &serde_json::json!({}), &content, None),
            Some(allowed.to_string_lossy().into_owned())
        );
        journal.rollback();
        assert!(!allowed.exists());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn repeated_edits_keep_the_earliest_backup() {
        let dir = std::env::temp_dir().join(format!("maf-journal-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("existing.txt");
        std::fs::write(&path, "v1").unwrap();
        let mut journal = WriteJournal::default();
        for (text, backup) in [("v2", "first"), ("v3", "second")] {
            std::fs::write(&path, text).unwrap();
            journal.record(
                "fs_edit",
                &serde_json::json!({}),
                &serde_json::json!({"rel":path,"backup_id":backup}).to_string(),
                None,
            );
        }
        assert_eq!(journal.changes.len(), 1);
        assert_eq!(journal.changes[0].first_backup.as_deref(), Some("first"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn failed_new_file_is_removed_and_reported() {
        let dir = std::env::temp_dir().join(format!("maf-journal-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("new.txt");
        std::fs::write(&path, "partial").unwrap();
        let mut journal = WriteJournal::default();
        let content =
            serde_json::json!({"rel": path.to_string_lossy(), "backup_id": null}).to_string();
        assert_eq!(
            journal.record("fs_write", &serde_json::json!({}), &content, None),
            Some(path.to_string_lossy().into())
        );
        assert!(journal.rollback()[0].contains('1'));
        assert!(!path.exists());
        std::fs::remove_dir_all(dir).ok();
    }
}
