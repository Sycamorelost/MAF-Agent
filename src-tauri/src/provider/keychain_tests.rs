use super::*;

#[test]
fn roundtrip_encrypt_decrypt() {
    let pid = "test_provider_roundtrip";
    let key = "sk-test-1234567890abcdef";
    store(pid, key).unwrap();
    let got = load(pid).unwrap();
    assert_eq!(got, Some(key.to_string()));
    remove(pid).unwrap();
    assert_eq!(load(pid).unwrap(), None);
}

#[test]
fn different_provider_different_file() {
    store("p_a", "key_a").unwrap();
    store("p_b", "key_b").unwrap();
    assert_eq!(load("p_a").unwrap().unwrap(), "key_a");
    assert_eq!(load("p_b").unwrap().unwrap(), "key_b");
    remove("p_a").unwrap();
    remove("p_b").unwrap();
}

#[test]
fn list_stored_returns_ids() {
    store("p_list_1", "k1").unwrap();
    store("p_list_2", "k2").unwrap();
    let ids = list_stored().unwrap();
    assert!(ids.contains(&"p_list_1".to_string()));
    assert!(ids.contains(&"p_list_2".to_string()));
    remove("p_list_1").unwrap();
    remove("p_list_2").unwrap();
}

/// 多槽位:各槽位独立存储,互不影响;list_slots 精确枚举。
#[test]
fn slot_roundtrip_and_listing() {
    let pid = "test_provider_slots";
    store_slot(pid, 0, "k0").unwrap();
    store_slot(pid, 1, "k1").unwrap();
    store_slot(pid, 3, "k3").unwrap();
    assert_eq!(load_slot(pid, 0).unwrap().unwrap(), "k0");
    assert_eq!(load_slot(pid, 1).unwrap().unwrap(), "k1");
    assert_eq!(load_slot(pid, 2).unwrap(), None);
    assert_eq!(load_slot(pid, 3).unwrap().unwrap(), "k3");
    assert_eq!(list_slots(pid).unwrap(), vec![0, 1, 3]);
    delete_slot(pid, 1).unwrap();
    assert_eq!(list_slots(pid).unwrap(), vec![0, 3]);
    // remove 清空全部槽位
    remove(pid).unwrap();
    assert!(list_slots(pid).unwrap().is_empty());
}

/// list_stored 对多槽位 provider 去重后只出现一次。
#[test]
fn list_stored_dedupes_multislot() {
    let pid = "p_multi_stored";
    store_slot(pid, 0, "k0").unwrap();
    store_slot(pid, 1, "k1").unwrap();
    let ids = list_stored().unwrap();
    assert_eq!(ids.iter().filter(|s| *s == pid).count(), 1);
    remove(pid).unwrap();
}

/// 槽位路径同样拒绝路径遍历。
#[test]
fn slot_path_rejects_traversal() {
    assert!(slot_path("../../evil", 1).is_err());
    assert!(store_slot("a/b", 1, "k").is_err());
    assert!(load_slot("a\\b", 1).is_err());
    assert!(delete_slot("../../evil", 2).is_err());
    assert!(list_slots("../evil").is_err());
}

/// H2 回归:路径遍历 provider_id 必须在 secret_path 被拒绝。
#[test]
fn secret_path_rejects_traversal() {
    assert!(secret_path("../../evil").is_err());
    assert!(secret_path("a/b").is_err());
    assert!(secret_path("a\\b").is_err());
    assert!(secret_path("").is_err());
    // 入口层同步覆盖:store/load/remove 均应直接报错且不触盘
    assert!(store("../../evil", "k").is_err());
    assert!(load("../../evil").is_err());
    assert!(remove("../../evil").is_err());
}

/// P2:secrets 目录权限收紧后不再继承父目录 ACL(Windows),Unix 为 0700。
#[cfg(unix)]
#[test]
fn secrets_dir_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    ensure_secrets_dir().unwrap();
    let mode = fs::metadata(secrets_dir()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700, "secrets 目录应仅所有者可访问");
}

/// P2:Windows 下用 icacls 断开继承,只保留当前用户。
#[cfg(target_os = "windows")]
#[test]
fn secrets_dir_drops_acl_inheritance() {
    ensure_secrets_dir().unwrap();
    let out = std::process::Command::new("icacls")
        .arg(secrets_dir())
        .output()
        .expect("运行 icacls 失败");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        !text.contains("(I)"),
        "secrets 目录不应再继承父目录 ACL:\n{text}"
    );
    let user = std::env::var("USERNAME").unwrap();
    assert!(text.contains(&user), "应保留当前用户权限:\n{text}");
}
