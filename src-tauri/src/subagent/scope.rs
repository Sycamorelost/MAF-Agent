//! Worker 写 scope 规范化与活动任务冲突检测。

use std::path::{Component, Path, PathBuf};

use super::manager;
use super::{AgentSpawn, Role};

pub(super) fn conflict(root_id: &str, specs: &[AgentSpawn]) -> Option<String> {
    let mut workers: Vec<(String, Vec<String>)> = manager::tasks(root_id)
        .into_iter()
        .filter(|t| t.role == Role::Worker && !t.status.is_terminal())
        .map(|t| {
            (
                t.title.clone(),
                t.scope.iter().map(|s| normalize(s)).collect(),
            )
        })
        .collect();
    workers.extend(specs.iter().filter(|s| s.role == Role::Worker).map(|s| {
        (
            s.title.clone(),
            s.scope.iter().map(|p| normalize(p)).collect(),
        )
    }));
    for left in 0..workers.len() {
        for right in left + 1..workers.len() {
            for a in &workers[left].1 {
                for b in &workers[right].1 {
                    if overlap(a, b) {
                        return Some(format!(
                            "{} 与 {} 同时覆盖 {a}",
                            workers[left].0, workers[right].0
                        ));
                    }
                }
            }
        }
    }
    None
}

pub(super) fn normalize(raw: &str) -> String {
    let mut path = PathBuf::new();
    for part in Path::new(raw.trim()).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                path.pop();
            }
            other => path.push(other.as_os_str()),
        }
    }
    let mut value = path.to_string_lossy().replace('\\', "/");
    while value.len() > 1 && value.ends_with('/') && !value.ends_with(":/") {
        value.pop();
    }
    #[cfg(windows)]
    value.make_ascii_lowercase();
    value
}

pub(super) fn overlap(a: &str, b: &str) -> bool {
    fn contains(parent: &str, child: &str) -> bool {
        !parent.is_empty()
            && child.starts_with(parent)
            && (parent.ends_with('/')
                || child.len() == parent.len()
                || child[parent.len()..].starts_with('/'))
    }
    contains(a, b) || contains(b, a)
}
