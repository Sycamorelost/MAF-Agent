//! 内存 TTL 缓存 + 限速器（单进程内有效，不跨启动）。

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 15 分钟缓存。
const TTL: Duration = Duration::from_secs(15 * 60);

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
static LAST_CALL: Mutex<Option<Instant>> = Mutex::new(None);
/// 每请求最小间隔：500ms（Semantic Scholar 免费版限速 1 / 秒，保守点）。
const MIN_INTERVAL_MS: u64 = 500;

struct Cache {
    items: HashMap<String, (Vec<u8>, Instant)>,
}

impl Cache {
    fn new() -> Self {
        Self {
            items: HashMap::new(),
        }
    }

    fn get(&mut self, key: &str) -> Option<&Vec<u8>> {
        let (_, ttl) = self.items.get(key)?;
        if ttl.elapsed() < TTL {
            let (value, _) = self.items.get(key)?;
            Some(value)
        } else {
            self.items.remove(key);
            None
        }
    }
}

/// 获取缓存字节或 None。
pub(crate) fn get(key: &str) -> Option<Vec<u8>> {
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(Cache::new());
    }
    guard.as_mut().and_then(|c| c.get(key).cloned())
}

pub(crate) fn put(key: String, bytes: Vec<u8>) {
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(Cache::new());
    }
    if let Some(c) = guard.as_mut() {
        c.items.insert(key, (bytes, Instant::now()));
    }
}

/// 同步限速：阻塞直到距离上次调用超过 MIN_INTERVAL_MS。
pub(crate) fn rate_limit() {
    let wait = {
        let guard = LAST_CALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(last) = *guard {
            let elapsed = last.elapsed();
            let need = Duration::from_millis(MIN_INTERVAL_MS);
            if elapsed < need {
                Some(need - elapsed)
            } else {
                None
            }
        } else {
            None
        }
    };
    if let Some(dur) = wait {
        std::thread::sleep(dur);
    }
    let mut guard = LAST_CALL.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_roundtrip() {
        put("k1".into(), b"v1".to_vec());
        assert_eq!(get("k1"), Some(b"v1".to_vec()));
        assert_eq!(get("missing"), None);
    }
}
