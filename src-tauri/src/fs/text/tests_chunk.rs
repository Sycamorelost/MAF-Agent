//! fs::text 单元测试(读写/分页/检索/编辑/导出/分批写入)。

use std::path::PathBuf;

use super::*;

fn ws() -> PathBuf {
    let p = std::env::temp_dir().join(format!("maf-fs-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// 测试专用备份根,避免污染真实数据目录。
fn bak() -> PathBuf {
    let p = std::env::temp_dir().join(format!("maf-bak-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// 分批写会话是进程级全局表,且 `write_chunk_begin_in` 会顺带清扫过期会话:
/// 并行跑测试时,别的用例 begin 会把「被回拨成过期」的会话扫掉,
/// 令 TTL 用例拿到「不存在」而非「已超时」。相关用例统一持此锁串行执行。
static CHUNK_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn chunk_guard() -> std::sync::MutexGuard<'static, ()> {
    CHUNK_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn chunk_begin_enforces_workspace_boundary() {
    let _g = chunk_guard();
    let root = ws();
    let tmp = std::env::temp_dir().join(format!("maf-part-{}", uuid::Uuid::new_v4()));
    let err = write_chunk_begin_in(&root, "../outside-part.txt", &tmp, None)
        .expect_err("越界 begin 必须被拦截");
    assert!(err.contains("不在项目工作区"), "实际: {err}");
    assert!(!root.join("../outside-part.txt").exists());
    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn chunk_session_expires_after_ttl() {
    let _g = chunk_guard();
    let root = ws();
    let tmp = std::env::temp_dir().join(format!("maf-part-{}", uuid::Uuid::new_v4()));
    let st = write_chunk_begin_in(&root, "ttl.txt", &tmp, None).unwrap();
    write_chunk_append(&st.write_id, "前段").unwrap();
    // 回拨到 TTL 之外
    backdate_chunk(
        &st.write_id,
        CHUNK_SESSION_TTL + std::time::Duration::from_secs(60),
    );
    let err = write_chunk_append(&st.write_id, "后段").expect_err("过期会话必须拒绝追加");
    assert!(err.contains("已超时"), "got: {err}");
    assert!(!write_chunk_known(&st.write_id), "过期会话必须失效");
    assert!(
        !tmp.join(format!("{}.part", st.write_id)).exists(),
        "过期临时分片应被清理"
    );
    assert!(
        write_chunk_finish(&st.write_id).is_err(),
        "过期会话不可收尾"
    );
    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn chunk_sessions_per_owner_are_capped() {
    let _g = chunk_guard();
    let root = ws();
    let tmp = std::env::temp_dir().join(format!("maf-part-{}", uuid::Uuid::new_v4()));
    let sid = format!("owner-{}", uuid::Uuid::new_v4());
    let mut ids = Vec::new();
    for _ in 0..MAX_CHUNK_SESSIONS_PER_OWNER {
        let st = write_chunk_begin_in(&root, "cap.txt", &tmp, Some(&sid)).unwrap();
        ids.push(st.write_id);
    }
    let err = write_chunk_begin_in(&root, "cap2.txt", &tmp, Some(&sid))
        .expect_err("超过并发上限必须拒绝");
    assert!(err.contains("上限"), "got: {err}");
    for id in ids {
        write_chunk_finish(&id).unwrap();
    }
    // 收尾后名额释放,可以继续 begin
    let st = write_chunk_begin_in(&root, "cap3.txt", &tmp, Some(&sid)).unwrap();
    write_chunk_finish(&st.write_id).unwrap();
    std::fs::remove_dir_all(&tmp).ok();
}
