//! MCP 配置的冻结用例(从 `config.rs` 拆出,保持 config.rs ≤400 行)。

use super::*;

fn fs_server(dirs: Vec<PathBuf>) -> McpServerConfig {
    McpServerConfig {
        name: "项目文件".into(),
        enabled: true,
        transport: Transport::Stdio,
        command: "npx".into(),
        args: vec![
            "-y".into(),
            "@modelcontextprotocol/server-filesystem".into(),
        ],
        url: String::new(),
        headers: HashMap::new(),
        allowed_dirs: dirs,
        env: HashMap::new(),
        is_preset: true,
        timeout_secs: 120,
    }
}

#[test]
fn filesystem_default_launch_covers_all_drives() {
    let dirs = launch_dirs(&fs_server(vec![]));
    assert!(!dirs.is_empty(), "无沙箱:未配置时必须给出磁盘根");
    #[cfg(windows)]
    assert!(
        dirs.iter().any(|d| d.to_string_lossy().starts_with("C:/")),
        "实际:{dirs:?}"
    );
    // 盘符根不得以 `\` 结尾(arg 经 cmd.exe 转义会把后续引号吃掉)
    assert!(
        dirs.iter().all(|d| !d.to_string_lossy().ends_with('\\')),
        "实际:{dirs:?}"
    );
}

#[test]
fn filesystem_user_dirs_take_precedence() {
    let mine = vec![
        PathBuf::from("D:\\work"),
        PathBuf::from("C:\\Users\\me\\docs"),
    ];
    assert_eq!(effective_allowed_dirs(&fs_server(mine.clone())), mine);
    assert_eq!(launch_dirs(&fs_server(mine.clone())), mine);
}

#[test]
fn filesystem_without_dirs_has_no_precheck_scope() {
    assert!(
        effective_allowed_dirs(&fs_server(vec![])).is_empty(),
        "未配置目录时预检不应限制位置"
    );
}

#[test]
fn non_filesystem_server_never_gets_dirs() {
    let mut mem = fs_server(vec![]);
    mem.args = vec!["-y".into(), "@modelcontextprotocol/server-memory".into()];
    assert!(launch_dirs(&mem).is_empty());
    assert!(effective_allowed_dirs(&mem).is_empty());
}

#[test]
fn mirror_env_routes_package_managers_to_china_mirrors() {
    assert!(
        mirror_env("npx")
            .iter()
            .any(|(k, v)| k == "NPM_CONFIG_REGISTRY" && v.contains("npmmirror"))
    );
    assert!(
        mirror_env("uvx")
            .iter()
            .any(|(k, v)| k == "UV_DEFAULT_INDEX" && v.contains("tsinghua"))
    );
    assert!(
        mirror_env("pip")
            .iter()
            .any(|(k, v)| k == "PIP_INDEX_URL" && v.contains("tsinghua"))
    );
    assert!(mirror_env("node").is_empty());
}

#[test]
fn mirror_env_covers_npm_family_and_absolute_paths() {
    for cmd in ["npm", "pnpm", "yarn", "bunx", "corepack"] {
        assert_eq!(
            mirror_env(cmd),
            vec![(
                "NPM_CONFIG_REGISTRY".to_string(),
                "https://registry.npmmirror.com".to_string()
            )],
            "{cmd} 应走 npm 镜像"
        );
    }
    // Windows 绝对路径与脚本后缀:此前 contains 匹配会误判或漏判
    assert_eq!(mirror_env(r"C:\Program Files\nodejs\pnpm.cmd").len(), 1);
    assert_eq!(mirror_env("/usr/local/bin/pip3").len(), 1);
    assert_eq!(mirror_env(r"C:\tools\uvx.exe").len(), 1);
    // 非包管理器命令不得注入任何镜像变量
    assert!(mirror_env(r"D:\node\node.exe").is_empty());
    assert!(mirror_env("python").is_empty());
    assert!(mirror_env("uvicorn").is_empty());
}

#[test]
fn mirror_urls_are_https_and_expected_hosts() {
    let urls: Vec<String> = ["npx", "uvx", "pip"]
        .iter()
        .flat_map(|cmd| mirror_env(cmd).into_iter().map(|(_, v)| v))
        .collect();
    assert_eq!(urls.len(), 3);
    for url in urls {
        assert!(url.starts_with("https://"), "{url} 必须使用 HTTPS");
    }
    assert_eq!(mirror_env("npx")[0].1, "https://registry.npmmirror.com");
    assert_eq!(
        mirror_env("uvx")[0].1,
        "https://pypi.tuna.tsinghua.edu.cn/simple"
    );
}
