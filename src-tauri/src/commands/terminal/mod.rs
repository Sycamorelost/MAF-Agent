//! Terminal commands —— 用户 PTY 终端的 Tauri command 层。

pub mod shell;

#[cfg(test)]
mod tests;

// 导出供外部模块使用;warning: unused import 是正常的,因为这些函数在 generate_handler 里被注册
#[allow(unused_imports)]
pub use shell::{
    terminal_create, terminal_input, terminal_list, terminal_list_shells, terminal_resize,
    terminal_stop,
};
