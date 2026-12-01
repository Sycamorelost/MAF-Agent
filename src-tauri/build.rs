fn main() {
    tauri_build::build();

    // tauri-winres 只为 bin 嵌入应用清单；lib 测试进程也依赖 ComCtl32 v6，
    // 缺少时 Windows 解析 TaskDialogIndirect 会以 0xc0000139 拒绝启动。
    // 该特性仅由 `cargo test` 别名启用，普通构建不会注入，避免与资源重复。
    if std::env::var_os("CARGO_FEATURE_TEST_MANIFEST").is_none()
        || std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
    {
        return;
    }

    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let manifest = out.join("comctl32.manifest");
    let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#;
    if std::fs::write(&manifest, xml).is_ok() {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
        // bin 的资源已含同一份清单，禁止链接器再生成以避免资源重复。
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    }
}
