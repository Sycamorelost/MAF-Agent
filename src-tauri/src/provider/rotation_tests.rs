//! `rotation` 模块单元测试(从 rotation.rs 拆出)。

use super::*;

fn cd(pairs: &[(&str, u32, u64)]) -> HashMap<String, Instant> {
    let now = Instant::now();
    pairs
        .iter()
        .map(|(p, s, secs)| (cooldown_key(p, *s), now + Duration::from_secs(*secs)))
        .collect()
}

/// 单 Provider 等权候选构造。
fn eq_cands(slots: &[u32]) -> Vec<KeyCandidate> {
    slots.iter().map(|s| KeyCandidate::new("p", *s)).collect()
}

/// 顺序轮询:游标依次推进。
#[test]
fn pick_round_robin_advances() {
    let now = Instant::now();
    let cands = eq_cands(&[0u32, 1, 2]);
    let none = HashMap::new();
    let (i0, c0) = pick_index(&cands, &none, now, 0).unwrap();
    assert_eq!((cands[i0].slot, c0), (0, 1));
    let (i1, c1) = pick_index(&cands, &none, now, c0).unwrap();
    assert_eq!((cands[i1].slot, c1), (1, 2));
    let (i2, c2) = pick_index(&cands, &none, now, c1).unwrap();
    assert_eq!((cands[i2].slot, c2), (2, 0));
    // 回到起点
    let (i3, _) = pick_index(&cands, &none, now, c2).unwrap();
    assert_eq!(cands[i3].slot, 0);
}

/// 跳过冷却中的槽位:环内只保留当前可用候选。
#[test]
fn pick_skips_cooling_slots() {
    let now = Instant::now();
    let cands = eq_cands(&[0u32, 1, 2]);
    let cooldown = cd(&[("p", 0, 30)]);
    // 0 在冷却 → 可用环 = [1, 2],cursor 0 取 1、cursor 1 取 2
    let (i, c) = pick_index(&cands, &cooldown, now, 0).unwrap();
    assert_eq!((cands[i].slot, c), (1, 1));
    let (i, _) = pick_index(&cands, &cooldown, now, 1).unwrap();
    assert_eq!(cands[i].slot, 2);
    // 两个槽位都在冷却 → 降级选冷却最早结束的槽位(1 更早)
    let cd_all = cd(&[("p", 0, 100), ("p", 1, 50)]);
    let cands2 = eq_cands(&[0u32, 1]);
    let (i, _) = pick_index(&cands2, &cd_all, now, 1).unwrap();
    assert_eq!(cands2[i].slot, 1, "全冷却时选冷却最早结束的槽位");
}

/// 冷却到期后重新可用。
#[test]
fn pick_uses_slot_after_cooldown_expires() {
    let cands = eq_cands(&[0u32, 1]);
    let now = Instant::now();
    let cooldown = HashMap::from([(cooldown_key("p", 0), now - Duration::from_secs(1))]);
    let (i, _) = pick_index(&cands, &cooldown, now, 0).unwrap();
    assert_eq!(cands[i].slot, 0);
}

/// 全部冷却 → 降级选冷却最早结束的槽位,而非直接失败。
#[test]
fn pick_degrades_when_all_cooling() {
    let now = Instant::now();
    let cands = eq_cands(&[0u32, 1, 2]);
    let cooldown = cd(&[("p", 0, 100), ("p", 1, 5), ("p", 2, 50)]);
    let (i, _) = pick_index(&cands, &cooldown, now, 0).unwrap();
    assert_eq!(cands[i].slot, 1, "应选冷却最早结束的槽位");
}

/// 无可用候选返回 None。
#[test]
fn pick_empty_slots_is_none() {
    let now = Instant::now();
    assert!(pick_index(&[], &HashMap::new(), now, 0).is_none());
}

/// 权重:weight=2 的候选在环上出现两次,承担约两倍流量。
#[test]
fn pick_weighted_shares_ratio() {
    let now = Instant::now();
    let none = HashMap::new();
    let cands = vec![
        KeyCandidate {
            provider_id: "p".into(),
            slot: 0,
            weight: 2,
            priority: 0,
        },
        KeyCandidate {
            provider_id: "p".into(),
            slot: 1,
            weight: 1,
            priority: 0,
        },
    ];
    let mut cursor = 0;
    let mut seq = Vec::new();
    for _ in 0..6 {
        let (i, c) = pick_index(&cands, &none, now, cursor).unwrap();
        seq.push(cands[i].slot);
        cursor = c;
    }
    // 环 = [0,0,1]
    assert_eq!(seq, vec![0, 0, 1, 0, 0, 1]);
}

/// 优先级:高优先级候选可用时永不使用低优先级;高优先级全冷却才降级。
#[test]
fn pick_respects_priority() {
    let now = Instant::now();
    let none = HashMap::new();
    let cands = vec![
        KeyCandidate {
            provider_id: "p".into(),
            slot: 0,
            weight: 1,
            priority: 0,
        },
        KeyCandidate {
            provider_id: "p".into(),
            slot: 1,
            weight: 1,
            priority: 5,
        },
    ];
    let mut cursor = 0;
    for _ in 0..4 {
        let (i, c) = pick_index(&cands, &none, now, cursor).unwrap();
        assert_eq!(cands[i].slot, 1, "高优先级候选可用时必须优先使用");
        cursor = c;
    }
    // 高优先级冷却 → 降级到低优先级
    let cooldown = cd(&[("p", 1, 60)]);
    let (i, _) = pick_index(&cands, &cooldown, now, 0).unwrap();
    assert_eq!(cands[i].slot, 0);
}

/// 编组:同一池内不同 Provider 的 Key 交叉轮换。
#[test]
fn pick_groups_across_providers() {
    let now = Instant::now();
    let cands = vec![
        KeyCandidate::new("a", 0),
        KeyCandidate::new("b", 0),
        KeyCandidate::new("b", 1),
    ];
    let none = HashMap::new();
    let (i0, c0) = pick_index(&cands, &none, now, 0).unwrap();
    let (i1, c1) = pick_index(&cands, &none, now, c0).unwrap();
    let (i2, _) = pick_index(&cands, &none, now, c1).unwrap();
    assert_eq!(
        (
            cands[i0].provider_id.as_str(),
            cands[i0].slot,
            cands[i1].provider_id.as_str(),
            cands[i1].slot,
            cands[i2].provider_id.as_str(),
            cands[i2].slot
        ),
        ("a", 0, "b", 0, "b", 1)
    );
}

/// 状态:冷却标记与剩余时间查询。
#[test]
fn state_marks_and_reports_cooldown() {
    let st = RotationState::default();
    let cands = eq_cands(&[0u32, 1]);
    assert_eq!(st.pick("g", &cands).map(|i| cands[i].slot), Some(0));
    assert_eq!(st.pick("g", &cands).map(|i| cands[i].slot), Some(1));
    st.mark_cooldown_secs("g", "p", 0, 30);
    assert!(st.cooldown_remaining("g", "p", 0) > 0);
    assert_eq!(st.cooldown_remaining("g", "p", 1), 0);
    // 0 冷却中 → 只挑得到 1
    assert_eq!(st.pick("g", &cands).map(|i| cands[i].slot), Some(1));
    st.clear("g");
    assert_eq!(st.cooldown_remaining("g", "p", 0), 0);
}

/// 编组:不同 Provider 共享同一 group 的冷却表(冷却 A 不影响 B)。
#[test]
fn state_shares_group_and_isolates_keys() {
    let st = RotationState::default();
    let cands = vec![KeyCandidate::new("a", 0), KeyCandidate::new("b", 0)];
    st.mark_cooldown_secs("grp", "a", 0, 30);
    assert!(st.cooldown_remaining("grp", "a", 0) > 0);
    assert_eq!(st.cooldown_remaining("grp", "b", 0), 0);
    // 冷却中的 a 被跳过 → 只能选到 b
    let i = st.pick("grp", &cands).unwrap();
    assert_eq!(cands[i].provider_id, "b");
}
