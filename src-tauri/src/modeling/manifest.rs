//! 复现清单 `model_manifest.json`（S1-6）。
//!
//! 记录脚本入口、依赖、种子、输入/输出文件 sha256、运行命令与环境说明，并提供
//! `verify`：重算每个文件的 sha256 与清单比对——两次重跑哈希不一致就是不可复现。

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::Issue;

pub(crate) const MANIFEST_NAME: &str = "model_manifest.json";

/// 单个被记录的文件。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    pub(crate) path: String,
    pub(crate) sha256: String,
    pub(crate) bytes: u64,
}

fn hash_file(path: &Path) -> Result<(String, u64), String> {
    let mut file =
        std::fs::File::open(path).map_err(|e| format!("打开文件失败 `{}`: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = file
            .read(&mut buf)
            .map_err(|e| format!("读取文件失败 `{}`: {e}", path.display()))?;
        if read == 0 {
            break;
        }
        total += read as u64;
        hasher.update(&buf[..read]);
    }
    Ok((format!("{:x}", hasher.finalize()), total))
}

/// 相对工作区记录路径，便于整包搬迁后仍可核对。
fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
        .replace('\\', "/")
}

fn entry(root: &Path, raw: &str) -> Result<Entry, String> {
    let abs = crate::fs::paths::ensure_within(root, Path::new(raw))?;
    if !abs.is_file() {
        return Err(format!("清单里的文件不存在：{raw}"));
    }
    let (sha256, bytes) = hash_file(&abs)?;
    Ok(Entry {
        path: rel(root, &abs),
        sha256,
        bytes,
    })
}

/// 构建清单输入。
#[derive(Debug, Clone, Default)]
pub(crate) struct Build {
    pub(crate) scripts: Vec<String>,
    pub(crate) inputs: Vec<String>,
    pub(crate) outputs: Vec<String>,
    pub(crate) dependencies: Vec<String>,
    pub(crate) seed: u64,
    pub(crate) run_command: String,
}

impl Build {
    fn is_empty(&self) -> bool {
        self.scripts.is_empty() && self.inputs.is_empty() && self.outputs.is_empty()
    }
}

/// 生成并写入清单；返回 (清单路径, 清单内容)。
pub(crate) fn write(root: &Path, build: &Build) -> Result<(PathBuf, Value), String> {
    if build.is_empty() {
        return Err("manifest 至少需要一组文件（scripts / inputs / outputs）".into());
    }
    if build.run_command.trim().is_empty() {
        return Err(
            "run_command 不能为空：复现清单必须写清「怎么跑」，例如 `python model.py --seed 0`"
                .into(),
        );
    }
    // 记录相对路径前先规范化根目录（Windows 上 canonicalize 会带 \\?\ 前缀）。
    let canon_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let collect = |raw: &[String]| -> Result<Vec<Value>, String> {
        raw.iter()
            .map(|item| {
                let e = entry(&canon_root, item)?;
                Ok(json!({ "path": e.path, "sha256": e.sha256, "bytes": e.bytes }))
            })
            .collect()
    };
    let scripts = collect(&build.scripts)?;
    let inputs = collect(&build.inputs)?;
    let outputs = collect(&build.outputs)?;
    let manifest = json!({
        "schema": "model_manifest/v1",
        "created_at": chrono::Local::now().to_rfc3339(),
        "seed": build.seed,
        "run_command": build.run_command.trim(),
        "dependencies": build.dependencies,
        "scripts": scripts,
        "inputs": inputs,
        "outputs": outputs,
        "environment": {
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "app_version": env!("CARGO_PKG_VERSION"),
        },
        "notes": [
            "重新运行后请再次生成清单：任一 sha256 变化都说明结果不可复现",
            "中间产物（图表/日志）也建议登记到 outputs，避免只留结论不留证据",
        ],
    });
    let path = root.join(MANIFEST_NAME);
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| format!("清单序列化失败: {e}"))?;
    std::fs::write(&path, bytes).map_err(|e| format!("写入清单失败 `{}`: {e}", path.display()))?;
    Ok((path, manifest))
}

/// 重算清单里所有文件的哈希并比对。
pub(crate) fn verify(root: &Path) -> Result<Vec<Issue>, String> {
    let path = root.join(MANIFEST_NAME);
    let text = std::fs::read_to_string(&path).map_err(|e| {
        format!(
            "读不到复现清单 `{}`（先执行 manifest 动作生成）: {e}",
            path.display()
        )
    })?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("复现清单不是合法 JSON: {e}"))?;
    let mut issues = Vec::new();
    let mut total = 0usize;
    for key in ["scripts", "inputs", "outputs"] {
        let Some(items) = value.get(key).and_then(Value::as_array) else {
            issues.push(Issue::error("manifest", format!("清单缺少 {key} 段")));
            continue;
        };
        for item in items {
            let raw = item.get("path").and_then(Value::as_str).unwrap_or("");
            let expect = item.get("sha256").and_then(Value::as_str).unwrap_or("");
            if raw.is_empty() || expect.is_empty() {
                issues.push(Issue::error(
                    "manifest",
                    format!("{key} 段存在缺少 path/sha256 的条目"),
                ));
                continue;
            }
            total += 1;
            let abs = root.join(raw);
            if !abs.is_file() {
                issues.push(Issue::error(
                    "manifest",
                    format!("{key} 里登记的文件已不存在：{raw}"),
                ));
                continue;
            }
            match hash_file(&abs) {
                Ok((actual, _)) => {
                    if actual != expect {
                        issues.push(Issue::error(
                            "manifest",
                            format!(
                                "{raw} 哈希不一致（清单 {}…≠ 当前 {}…）：结果不可复现",
                                &expect[..expect.len().min(12)],
                                &actual[..12]
                            ),
                        ));
                    }
                }
                Err(e) => issues.push(Issue::error("manifest", e)),
            }
        }
    }
    if total == 0 {
        issues.push(Issue::error("manifest", "清单里没有任何文件哈希"));
    }
    Ok(issues)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maf-manifest-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_then_verify_roundtrip() {
        let root = temp_root("ok");
        std::fs::write(root.join("model.py"), "print(1)\n").unwrap();
        std::fs::write(root.join("out.json"), "{\"x\":1}").unwrap();
        let build = Build {
            scripts: vec!["model.py".into()],
            outputs: vec!["out.json".into()],
            seed: 42,
            run_command: "python model.py".into(),
            ..Build::default()
        };
        let (path, value) = write(&root, &build).unwrap();
        assert!(path.is_file());
        assert_eq!(value["seed"], json!(42));
        assert_eq!(value["scripts"][0]["path"], json!("model.py"));
        assert!(verify(&root).unwrap().is_empty());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn changed_file_is_reported() {
        let root = temp_root("changed");
        std::fs::write(root.join("model.py"), "print(1)\n").unwrap();
        let build = Build {
            scripts: vec!["model.py".into()],
            run_command: "python model.py".into(),
            ..Build::default()
        };
        write(&root, &build).unwrap();
        std::fs::write(root.join("model.py"), "print(2)\n").unwrap();
        let issues = verify(&root).unwrap();
        assert!(
            issues.iter().any(|i| i.message.contains("哈希不一致")),
            "{issues:?}"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn empty_build_and_missing_files_are_rejected() {
        let root = temp_root("empty");
        assert!(write(&root, &Build::default()).is_err());
        let build = Build {
            scripts: vec!["missing.py".into()],
            run_command: "python missing.py".into(),
            ..Build::default()
        };
        assert!(write(&root, &build).is_err());
        let no_command = Build {
            scripts: vec!["model.py".into()],
            ..Build::default()
        };
        std::fs::write(root.join("model.py"), "x").unwrap();
        assert!(write(&root, &no_command).is_err());
        assert!(verify(&root).is_err());
        std::fs::remove_dir_all(&root).ok();
    }
}
