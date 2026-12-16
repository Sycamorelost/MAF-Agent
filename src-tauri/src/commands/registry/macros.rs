//! 命令注册的片段宏。
//!
//! 背景：`commands/mod.rs` 曾把全部 300+ 命令写在一张 `generate_handler!` 表里，
//! 单文件体积逼近 24 KiB 上限，新增命令无处登记。拆成"每域一个片段文件"后，
//! 每个片段用本宏声明自己的命令清单，`registry::all()` 按域组合分发。
//!
//! 为什么不是"在 `generate_handler!` 里再调片段宏"：`tauri::generate_handler!`
//! 是 proc macro，只接受路径列表，参数位置上的嵌套宏不会展开。因此改为
//! "每域各自生成一个 handler，按命令名把 `Invoke` 交给所属域"——注册集合、
//! 命令名、未命中返回 false 的语义都与原表完全一致。

/// 声明一个命令域。
///
/// 同一份清单同时产出三样东西，避免"注册表"与"名字表"两处维护而漂移：
/// - `COMMANDS`：本域注册的完整路径（供快照测试审计数量与名字）；
/// - `owns`：命令名（路径末段）是否属于本域；
/// - `dispatch`：命中则执行，未命中把 `Invoke` 原样交还上层。
macro_rules! define_commands {
    ($($path:path),* $(,)?) => {
        /// 本域注册的命令路径，顺序与 `generate_handler!` 一致。
        pub const COMMANDS: &[&str] = &[$(stringify!($path)),*];

        /// 命令名（完整路径的最后一段）是否属于本域。
        pub fn owns(command: &str) -> bool {
            COMMANDS
                .iter()
                .any(|path| path.rsplit("::").next() == Some(command))
        }

        /// 命中本域时执行命令；未命中原样交还 `Invoke`，让上层继续匹配。
        ///
        /// `Invoke` 约 936 字节，放 `Err` 会触发 `result_large_err`；这里只是把
        /// 它逐步传给下一个域（每次 IPC 一次），不存在频繁构造错误值的场景。
        #[allow(clippy::result_large_err)]
        pub fn dispatch(
            command: &str,
            invoke: ::tauri::ipc::Invoke<::tauri::Wry>,
        ) -> ::core::result::Result<bool, ::tauri::ipc::Invoke<::tauri::Wry>> {
            if owns(command) {
                Ok(handle(invoke))
            } else {
                Err(invoke)
            }
        }

        /// 参数里的命令拿的是 `AppHandle`（默认运行时），因此这里固定 `Wry`，
        /// 不能对 `R` 泛型化。
        fn handle(invoke: ::tauri::ipc::Invoke<::tauri::Wry>) -> bool {
            // `generate_handler!` 产出的闭包没有参数类型标注：先落到函数指针，
            // 给闭包一个期望类型，否则 `Invoke` 的泛型参数无法推断。
            let handler: fn(::tauri::ipc::Invoke<::tauri::Wry>) -> bool =
                ::tauri::generate_handler![$($path),*];
            handler(invoke)
        }
    };
}
