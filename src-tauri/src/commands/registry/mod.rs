//! Tauri 命令注册：按域拆分 + 组合分发。
//!
//! `commands/mod.rs` 只保留模块声明与本模块入口；命令清单分散在 `registry/*.rs`。
//! 新增命令：在对应域文件里加一行 `crate::commands::xxx::yyy,`，
//! 然后更新 `commands.snapshot.txt`（`registry::tests` 会提示）。

#[macro_use]
mod macros;

pub mod attachment;
pub mod core;
pub mod dev;
pub mod island;
pub mod mcp;
pub mod memory;
pub mod provider;
pub mod session;
pub mod system;
pub mod workflow;

#[cfg(test)]
mod tests;

use tauri::ipc::Invoke;

/// 注册全部命令；未命中任何域时返回 `false`（与 `generate_handler!` 原语义一致）。
///
/// 运行时固定为 `Wry`：命令签名里用的是 `tauri::AppHandle`（默认运行时）。
pub fn all(invoke: Invoke<tauri::Wry>) -> bool {
    let command = invoke.message.command().to_owned();
    let mut rest = invoke;
    macro_rules! step {
        ($domain:ident) => {
            match $domain::dispatch(&command, rest) {
                Ok(handled) => return handled,
                Err(back) => rest = back,
            }
        };
    }
    step!(session);
    step!(memory);
    step!(core);
    step!(attachment);
    step!(provider);
    step!(workflow);
    step!(system);
    step!(island);
    step!(mcp);
    step!(dev);
    drop(rest);
    false
}
