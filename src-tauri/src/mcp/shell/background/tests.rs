use std::path::{Path, PathBuf};

use tokio::io::AsyncWriteExt;

use super::*;
use crate::mcp::shell::stream_reader::spawn_capture;

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("maf-shell-bg-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn utf8_pages_preserve_character_and_byte_cursors() {
    let dir = TestDir::new();
    let path = dir.path().join("utf8.log");
    std::fs::write(&path, "a中b文c").unwrap();

    let (first, cursor, more) = read_page(&path, 0, 2).unwrap();
    assert_eq!((first.as_str(), cursor, more), ("a中", 4, true));
    let (second, cursor, more) = read_page(&path, cursor, 2).unwrap();
    assert_eq!((second.as_str(), cursor, more), ("b文", 8, true));
    let (last, cursor, more) = read_page(&path, cursor, 2).unwrap();
    assert_eq!((last.as_str(), cursor, more), ("c", 9, false));
}

#[test]
fn split_utf8_sequence_is_left_for_next_page() {
    let bytes = "中".as_bytes();
    let (text, consumed) = decode_page(bytes[..2].to_vec(), 10, false);
    assert!(text.is_empty());
    assert_eq!(consumed, 0);
    let (text, consumed) = decode_page(bytes.to_vec(), 10, true);
    assert_eq!((text.as_str(), consumed), ("中", 3));
}

#[test]
fn gbk_pages_do_not_drop_complete_or_partial_characters() {
    let (encoded, _, _) = encoding_rs::GBK.encode("甲乙丙");
    let bytes = encoded.into_owned();

    // 完整双字节字符的末字节也可能落在 0x81..=0xfe,不能误判成首字节。
    let (text, consumed) = decode_page(bytes[..4].to_vec(), 10, false);
    assert_eq!((text.as_str(), consumed), ("甲乙", 4));
    // 真正多出来的首字节留给下一页。
    let (text, consumed) = decode_page(bytes[..5].to_vec(), 10, false);
    assert_eq!((text.as_str(), consumed), ("甲乙", 4));
    let (text, consumed) = decode_page(bytes.clone(), 2, false);
    assert_eq!((text.as_str(), consumed), ("甲乙", 4));
}

#[tokio::test]
async fn pending_output_tees_raw_bytes_and_discard_removes_log() {
    let dir = TestDir::new();
    let pending = PendingOutput::create(dir.path()).unwrap();
    let path = pending.output_path.clone();
    let (mut writer, reader) = tokio::io::duplex(64);
    let task = spawn_capture(Some(reader), None, "stdout", Some(pending.tee()));
    let raw = [0xD6, 0xD0, 0xCE, 0xC4];
    writer.write_all(&raw).await.unwrap();
    drop(writer);
    assert_eq!(task.await.unwrap(), raw);

    assert_eq!(std::fs::read(&path).unwrap(), raw);
    pending.discard();
    assert!(!path.exists(), "未转后台的临时日志必须删除");
}

#[test]
fn stopped_status_is_not_overwritten_by_late_wait_result() {
    let mut registry = Registry::default();
    let id = "shell-test".to_string();
    registry.tasks.insert(
        id.clone(),
        TaskRecord {
            pid: 123,
            command: "test".into(),
            started: Instant::now(),
            started_at: SystemTime::now(),
            status: TaskStatus::Running,
            finished_at: None,
            output_path: PathBuf::from("unused.log"),
        },
    );
    registry.finish(&id, TaskStatus::Stopped);
    registry.finish(&id, TaskStatus::Exited(Some(0)));
    assert_eq!(registry.tasks[&id].status, TaskStatus::Stopped);
}

#[tokio::test]
async fn unknown_tasks_return_actionable_errors() {
    let id = format!("shell-missing-{}", uuid::Uuid::new_v4());
    let read_error = match output(&id, 0, None) {
        Err(e) => e,
        Ok(_) => panic!("未知任务不应读取成功"),
    };
    assert!(read_error.contains("不存在或已过期"));
    let stop_error = match stop(&id).await {
        Err(e) => e,
        Ok(_) => panic!("未知任务不应停止成功"),
    };
    assert!(stop_error.contains("task_id"));
}
