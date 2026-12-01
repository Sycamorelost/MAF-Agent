//! 跨进程 run 检查点：只存非密钥请求与工具轮上下文，正常终态立即清理。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::keys::ChatSpec;
use crate::provider::ChatRequest;

const VERSION: u32 = 1;
const MAX_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RunCheckpoint {
    pub version: u32,
    pub run_id: String,
    pub session_id: String,
    pub spec: ChatSpec,
    pub req: ChatRequest,
}

pub(crate) fn save(run_id: &str, session_id: Option<&str>, spec: &ChatSpec, req: &ChatRequest) {
    let Some(session_id) = session_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return;
    };
    if !valid_id(run_id) {
        return;
    }
    let checkpoint = RunCheckpoint {
        version: VERSION,
        run_id: run_id.into(),
        session_id: session_id.into(),
        spec: spec.clone(),
        req: req.clone(),
    };
    let dir = checkpoint_dir();
    if let Err(error) = save_in(&dir, &checkpoint) {
        log::warn!("保存 run 检查点失败：{error}");
    }
}

pub(crate) fn load(run_id: &str) -> Result<Option<RunCheckpoint>, String> {
    if !valid_id(run_id) {
        return Ok(None);
    }
    load_in(&checkpoint_dir(), run_id)
}

/// 正常 Done/Error/Cancelled 均不是可恢复中断，必须清理，避免旧任务被误续跑。
pub(crate) fn finish(run_id: &str) {
    finish_in(&checkpoint_dir(), run_id);
}

fn finish_in(dir: &Path, run_id: &str) {
    if !valid_id(run_id) {
        return;
    }
    for path in [file_in(dir, run_id), temp_in(dir, run_id)] {
        if let Err(error) = std::fs::remove_file(path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            log::warn!("清理 run 检查点失败：{error}");
        }
    }
}

fn checkpoint_dir() -> PathBuf {
    crate::paths::data_dir().join("run-checkpoints")
}

fn valid_id(run_id: &str) -> bool {
    !run_id.is_empty()
        && run_id.len() <= 128
        && run_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn file_in(dir: &Path, run_id: &str) -> PathBuf {
    dir.join(format!("{run_id}.json"))
}

fn temp_in(dir: &Path, run_id: &str) -> PathBuf {
    dir.join(format!("{run_id}.tmp"))
}

fn save_in(dir: &Path, checkpoint: &RunCheckpoint) -> Result<(), String> {
    if !valid_id(&checkpoint.run_id) || checkpoint.session_id.trim().is_empty() {
        return Err("检查点 id 无效".into());
    }
    let bytes = serde_json::to_vec(checkpoint).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err(format!(
            "检查点超过 {} MiB，已放弃持久化",
            MAX_BYTES / 1024 / 1024
        ));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("创建检查点目录失败：{e}"))?;
    let target = file_in(dir, &checkpoint.run_id);
    let temp = temp_in(dir, &checkpoint.run_id);
    std::fs::write(&temp, bytes).map_err(|e| format!("写入检查点临时文件失败：{e}"))?;
    // Windows rename 不覆盖既有文件；完整临时文件保留到替换成功，损坏时 load 可回退它。
    if target.exists() {
        std::fs::remove_file(&target).map_err(|e| format!("替换旧检查点失败：{e}"))?;
    }
    std::fs::rename(&temp, &target).map_err(|e| format!("提交检查点失败：{e}"))
}

fn load_in(dir: &Path, run_id: &str) -> Result<Option<RunCheckpoint>, String> {
    let target = file_in(dir, run_id);
    let temp = temp_in(dir, run_id);
    let mut last_error = None;
    for path in [&target, &temp] {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                last_error = Some(format!("读取检查点失败：{e}"));
                continue;
            }
        };
        match serde_json::from_slice::<RunCheckpoint>(&bytes) {
            Ok(cp)
                if cp.version == VERSION
                    && cp.run_id == run_id
                    && !cp.session_id.trim().is_empty()
                    && cp.req.model == cp.spec.model =>
            {
                return Ok(Some(cp));
            }
            Ok(_) => last_error = Some("检查点版本或内容不一致".into()),
            Err(e) => last_error = Some(format!("检查点损坏：{e}")),
        }
    }
    match last_error {
        Some(error) if target.exists() || temp.exists() => Err(error),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, RunCheckpoint) {
        let dir = std::env::temp_dir().join(format!("maf-checkpoint-{}", uuid::Uuid::new_v4()));
        let cp = RunCheckpoint {
            version: VERSION,
            run_id: "run-test_1".into(),
            session_id: "session-1".into(),
            spec: ChatSpec {
                provider_id: "deepseek".into(),
                model: "deepseek-chat".into(),
                base_url: "https://example.invalid/v1".into(),
                display_name: "Test".into(),
            },
            req: ChatRequest {
                model: "deepseek-chat".into(),
                messages: vec![crate::provider::ChatMessage {
                    role: "user".into(),
                    content: "继续完成任务".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        };
        (dir, cp)
    }

    #[test]
    fn checkpoint_roundtrip_and_terminal_cleanup() {
        let (dir, cp) = fixture();
        save_in(&dir, &cp).unwrap();
        let loaded = load_in(&dir, &cp.run_id).unwrap().unwrap();
        assert_eq!(loaded.req.messages[0].content, "继续完成任务");
        assert_eq!(loaded.spec.base_url, "https://example.invalid/v1");
        // 覆盖更新后仍只有最新工具轮上下文。
        let mut next = cp.clone();
        next.req.messages[0].content = "第二轮".into();
        save_in(&dir, &next).unwrap();
        assert_eq!(
            load_in(&dir, &cp.run_id).unwrap().unwrap().req.messages[0].content,
            "第二轮"
        );
        finish_in(&dir, &cp.run_id);
        assert!(!file_in(&dir, &cp.run_id).exists());
        assert!(!temp_in(&dir, &cp.run_id).exists());
        assert!(load_in(&dir, &cp.run_id).unwrap().is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn complete_temp_recovers_interrupted_replace() {
        let (dir, cp) = fixture();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file_in(&dir, &cp.run_id), "broken").unwrap();
        std::fs::write(temp_in(&dir, &cp.run_id), serde_json::to_vec(&cp).unwrap()).unwrap();
        assert!(load_in(&dir, &cp.run_id).unwrap().is_some());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn oversize_or_blank_session_never_replaces_last_good_checkpoint() {
        let (dir, cp) = fixture();
        save_in(&dir, &cp).unwrap();
        let mut invalid = cp.clone();
        invalid.req.messages[0].content = "x".repeat(MAX_BYTES + 1);
        assert!(save_in(&dir, &invalid).is_err());
        assert_eq!(
            load_in(&dir, &cp.run_id).unwrap().unwrap().req.messages[0].content,
            "继续完成任务"
        );
        invalid = cp.clone();
        invalid.session_id = "  ".into();
        assert!(save_in(&dir, &invalid).is_err());
        assert!(load_in(&dir, &cp.run_id).unwrap().is_some());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn traversal_and_corruption_never_restore() {
        let (dir, cp) = fixture();
        assert!(!valid_id("../secret"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file_in(&dir, &cp.run_id), "not-json").unwrap();
        assert!(load_in(&dir, &cp.run_id).is_err());
        assert!(load_in(&dir, "missing").unwrap().is_none());
        std::fs::remove_dir_all(dir).ok();
    }
}
