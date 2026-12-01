//! API Key 本地加密存储。
//!
//! 对应 plan/01-phase1-mvp.md §3.3「API Key 本地加密存储」。
//!
//! 方案(2026-10 升级):
//!   - Windows:DPAPI(CryptProtectData/CryptUnprotectData),密钥由 OS 按用户凭据托管,
//!     无需自管密钥;文件前缀 `dpapi:` + base64(blob)
//!   - 非 Windows / 旧格式回退:AES-256-GCM,密钥派生 SHA-256(APP_SALT|user|host),
//!     文件格式 base64(nonce || ciphertext),aad 绑定 provider_id
//!
//! 读取时按前缀自动识别两种格式,旧的 AES-GCM 密文可无缝解密。
//!
//! 安全边界:DPAPI 保护级别 = 当前 Windows 用户登录会话;攻击者需能在该用户上下文执行代码
//! 才能解密。这是 Windows 桌面应用的标准实践(Chrome/Edge 本地密码存储同源)。
//! 依据:Microsoft DPAPI 文档、OWASP Secrets Management Cheat Sheet。
//!
//! 存储位置:`<data>/secrets/*.bin`。目录在首次写入时收紧为「仅当前用户」——
//! Windows 用 `icacls` 断开 ACL 继承并递归修正,Unix 用 `0700`。
//! 非 Windows 的 AES 密钥由 SHA-256(`APP_SALT`|用户名|主机名)派生,属软件级保护,
//! 弱于 DPAPI(密文与密钥在同一台机器上,拿到文件即可尝试派生)。

use std::{fs, path::PathBuf, sync::OnceLock};

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use rand::RngCore;
use sha2::{Digest, Sha256};

use super::super::db;

/// 应用级盐(仅用于旧格式 AES-GCM 回退)。
const APP_SALT: &[u8] = b"metaagent-float/keychain/v1";
/// DPAPI 密文文件前缀,用于格式识别。
const DPAPI_PREFIX: &str = "dpapi:";

fn secrets_dir() -> PathBuf {
    crate::paths::data_dir().join("secrets")
}

/// 确保 secrets 目录存在,并在本进程首次调用时收紧为「仅当前用户可读写」。
/// 收紧失败只告警、不阻断存取(Windows 下密文仍受 DPAPI 用户密钥保护)。
fn ensure_secrets_dir() -> Result<PathBuf, String> {
    let dir = secrets_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir secrets failed: {e}"))?;
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_ok()
        && let Err(e) = restrict_dir_permissions(&dir)
    {
        log::warn!("restrict secrets dir permissions failed: {e}");
    }
    Ok(dir)
}

/// Unix:目录权限位改为 `0700`。
#[cfg(unix)]
fn restrict_dir_permissions(dir: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("chmod 0700 {}: {e}", dir.display()))
}

/// Windows:用 `icacls` 断开 ACL 继承;只处理目录本身,并逐个文件幂等补齐(旧实现会留下空 ACL)。
#[cfg(target_os = "windows")]
fn restrict_dir_permissions(dir: &std::path::Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let user = std::env::var("USERNAME").map_err(|_| "缺少 USERNAME 环境变量".to_string())?;
    let status = std::process::Command::new("icacls")
        .arg(dir)
        .args([
            "/inheritance:r",
            "/grant:r",
            &format!("{user}:(OI)(CI)F"),
            "/Q",
        ])
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| format!("运行 icacls 失败: {e}"))?;
    if !status.success() {
        return Err(format!("icacls 退出码 {:?}", status.code()));
    }
    // 修正历史遗留的空 ACL 文件(幂等,失败只告警)
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() && !grant_current_user(&p) {
                log::warn!("补齐密钥文件权限失败: {}", p.display());
            }
        }
    }
    Ok(())
}

/// Windows:给单个文件补当前用户完全控制(不带继承标记,避免空 ACL)。
#[cfg(target_os = "windows")]
fn grant_current_user(path: &std::path::Path) -> bool {
    use std::os::windows::process::CommandExt;
    let Ok(user) = std::env::var("USERNAME") else {
        return false;
    };
    std::process::Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r", &format!("{user}:F"), "/Q"])
        .creation_flags(0x0800_0000)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
fn grant_current_user(_path: &std::path::Path) -> bool {
    false
}

#[cfg(not(any(unix, target_os = "windows")))]
fn restrict_dir_permissions(_dir: &std::path::Path) -> Result<(), String> {
    Ok(())
}

/// 计算密钥文件路径(slot 0 沿用旧命名 `{id}.bin`,其余为 `{id}.{n}.bin`)。
/// provider_id 先做路径遍历白名单校验(CWE-22 防护,单点收敛)。
fn slot_path(provider_id: &str, slot: u32) -> Result<PathBuf, String> {
    crate::memory::validate_id(provider_id)?;
    let name = if slot == 0 {
        format!("{}.bin", provider_id)
    } else {
        format!("{}.{}.bin", provider_id, slot)
    };
    Ok(secrets_dir().join(name))
}

/// slot 0 的密钥文件路径(向后兼容旧调用点)。
fn secret_path(provider_id: &str) -> Result<PathBuf, String> {
    slot_path(provider_id, 0)
}

// ---------------- DPAPI(Windows) ----------------

#[cfg(target_os = "windows")]
#[path = "keychain/dpapi.rs"]
mod dpapi;

// ---------------- AES-GCM 回退(非 Windows / 旧格式兼容) ----------------

fn derive_key() -> [u8; 32] {
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unknown".into());
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "unknown".into());

    let mut h = Sha256::new();
    h.update(APP_SALT);
    h.update(b"|");
    h.update(user.as_bytes());
    h.update(b"|");
    h.update(host.as_bytes());
    let digest = h.finalize();
    let mut key = [0u8; 32];
    key.copy_from_slice(&digest);
    key
}

/// 非 Windows 平台的加密回退实现;Windows 上 DPAPI 已覆盖,故允许其“未使用”。
#[cfg_attr(target_os = "windows", allow(dead_code))]
fn aes_encrypt(provider_id: &str, api_key: &str) -> Result<String, String> {
    let key = derive_key();
    let cipher = Aes256Gcm::new((&key).into());

    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: api_key.as_bytes(),
                aad: provider_id.as_bytes(),
            },
        )
        .map_err(|e| format!("encrypt failed: {e}"))?;

    let mut blob = Vec::with_capacity(12 + ciphertext.len());
    blob.extend_from_slice(&nonce_bytes);
    blob.extend_from_slice(&ciphertext);
    Ok(B64.encode(&blob))
}

fn aes_decrypt(provider_id: &str, encoded: &str) -> Result<String, String> {
    let blob = B64
        .decode(encoded.trim())
        .map_err(|e| format!("base64 decode failed: {e}"))?;
    if blob.len() < 12 {
        return Err("secret file corrupted".into());
    }
    let (nonce_bytes, ciphertext) = blob.split_at(12);
    let nonce = Nonce::from_slice(nonce_bytes);

    let key = derive_key();
    let cipher = Aes256Gcm::new((&key).into());
    let plain = cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad: provider_id.as_bytes(),
            },
        )
        .map_err(|_| "decrypt failed (key mismatch or corrupted)".to_string())?;
    String::from_utf8(plain).map_err(|e| format!("utf-8 decode failed: {e}"))
}

// ---------------- 公开接口 ----------------

/// 加密并存储指定槽位的 API Key。Windows 优先 DPAPI,其他平台回退 AES-GCM。
pub fn store_slot(provider_id: &str, slot: u32, api_key: &str) -> Result<(), String> {
    // 目录创建 + 权限收紧(仅当前用户)
    ensure_secrets_dir()?;

    #[cfg(target_os = "windows")]
    let encoded = {
        let blob = dpapi::protect(api_key.as_bytes())?;
        format!("{}{}", DPAPI_PREFIX, B64.encode(&blob))
    };
    #[cfg(not(target_os = "windows"))]
    let encoded = aes_encrypt(provider_id, api_key)?;

    fs::write(slot_path(provider_id, slot)?, encoded)
        .map_err(|e| format!("write secret failed: {e}"))?;
    log::info!("api key stored for provider {} slot {}", provider_id, slot);
    Ok(())
}

/// 读取并解密指定槽位的 API Key。文件不存在返回 Ok(None)。
/// 自动识别 `dpapi:` 前缀新格式与旧 AES-GCM 格式。
pub fn load_slot(provider_id: &str, slot: u32) -> Result<Option<String>, String> {
    let p = slot_path(provider_id, slot)?;
    if !p.exists() {
        return Ok(None);
    }
    let encoded = match fs::read_to_string(&p) {
        Ok(v) => v,
        // 旧版本递归收紧权限可能留下空 ACL:补齐当前用户权限后重试一次
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && grant_current_user(&p) => {
            fs::read_to_string(&p).map_err(|e| format!("read secret failed: {e}"))?
        }
        Err(e) => return Err(format!("read secret failed: {e}")),
    };
    let trimmed = encoded.trim();

    let plain = if let Some(b64) = trimmed.strip_prefix(DPAPI_PREFIX) {
        #[cfg(target_os = "windows")]
        {
            let blob = B64
                .decode(b64)
                .map_err(|e| format!("base64 decode failed: {e}"))?;
            let bytes = dpapi::unprotect(&blob)?;
            String::from_utf8(bytes).map_err(|e| format!("utf-8 decode failed: {e}"))?
        }
        #[cfg(not(target_os = "windows"))]
        {
            return Err("DPAPI 密文仅能在原 Windows 用户会话解密".into());
        }
    } else {
        aes_decrypt(provider_id, trimmed)?
    };
    Ok(Some(plain))
}

/// 删除指定槽位的 Key(不存在时静默)。
pub fn delete_slot(provider_id: &str, slot: u32) -> Result<(), String> {
    let p = slot_path(provider_id, slot)?;
    if p.exists() {
        fs::remove_file(&p).map_err(|e| format!("remove secret failed: {e}"))?;
    }
    Ok(())
}

/// 列出某 provider 已存在 Key 的槽位号(升序)。slot 0 为历史遗留的单 Key 文件。
pub fn list_slots(provider_id: &str) -> Result<Vec<u32>, String> {
    crate::memory::validate_id(provider_id)?;
    let dir = secrets_dir();
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let legacy = format!("{}.bin", provider_id);
    let prefix = format!("{}.", provider_id);
    let mut slots: Vec<u32> = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if s == legacy {
            slots.push(0);
            continue;
        }
        // `{id}.{n}.bin`(id 不含点号,故解析唯一)
        if let Some(rest) = s.strip_prefix(&prefix)
            && let Some(n) = rest.strip_suffix(".bin")
            && let Ok(v) = n.parse::<u32>()
        {
            slots.push(v);
        }
    }
    slots.sort_unstable();
    slots.dedup();
    Ok(slots)
}

/// 加密并存储 API Key(slot 0)。
pub fn store(provider_id: &str, api_key: &str) -> Result<(), String> {
    store_slot(provider_id, 0, api_key)
}

/// 读取并解密 API Key(slot 0)。文件不存在返回 Ok(None)。
pub fn load(provider_id: &str) -> Result<Option<String>, String> {
    load_slot(provider_id, 0)
}

/// 删除某 provider 的全部 Key(所有槽位)。
pub fn remove(provider_id: &str) -> Result<(), String> {
    crate::memory::validate_id(provider_id)?;
    for slot in list_slots(provider_id)? {
        delete_slot(provider_id, slot)?;
    }
    // 兜底:即便 list_slots 未识别到文件名,也尝试直接删 slot 0
    let p = secret_path(provider_id)?;
    if p.exists() {
        fs::remove_file(&p).map_err(|e| format!("remove secret failed: {e}"))?;
    }
    Ok(())
}

/// 列出已存 Key 的 provider id 列表(含多槽位文件)。
pub fn list_stored() -> Result<Vec<String>, String> {
    let dir = secrets_dir();
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out: Vec<String> = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if let Some(s) = name.to_str()
            && let Some(stem) = s.strip_suffix(".bin")
        {
            // `{id}` 或 `{id}.{n}`,统一取点号前的 provider_id
            let pid = stem.split('.').next().unwrap_or(stem).to_string();
            if !pid.is_empty() {
                out.push(pid);
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

// ---------------- 通用值加解密(供 MCP headers 等非 provider 场景复用) ----------------

mod value;
pub use value::{decrypt_value, encrypt_value};

/// 防止模块未使用的死代码警告;db 模块在这里被引用来确保 data 目录初始化完成。
#[allow(dead_code)]
fn _ensure_db_init() {
    let _ = db::conn;
}

#[cfg(test)]
#[path = "keychain_tests.rs"]
mod tests;
