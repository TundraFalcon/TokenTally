//! 构建脚本：把图标与版本信息写进 PE 资源（GNU 目标用 windres）。
//!
//! 本机没有 gcc，windres 默认会调用 `gcc -E` 预处理 rc 而失败，
//! 所以这里先用 rustc 编一个极简预处理器（tools/pp.rs，原样输出 rc），
//! 再让 windres 以 `--preprocessor` 方式调用它。

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// 把三份内嵌资源压缩成 zstd 单帧写进 OUT_DIR。
///
/// 直接 `include_str!` 会让 87KB 明文全部落在 `.rdata`，压缩后只剩二十几 KB，
/// 运行时用同一个 `ruzstd` 解码器展开（首次访问缓存在 OnceLock 里）。
fn pack_assets(manifest: &PathBuf, out: &PathBuf) {
    let items: [(&str, &str); 3] = [
        ("../templates/webui/index.html", "app.html.zst"),
        ("../config.json", "app.config.zst"),
        ("../pricing.json", "app.pricing.zst"),
    ];
    for (rel, name) in items {
        let src = manifest.join(rel);
        println!("cargo:rerun-if-changed={}", src.display());
        let Ok(raw) = fs::read(&src) else {
            println!("cargo:warning=缺少内嵌资源 {rel}");
            continue;
        };
        let packed = ruzstd::encoding::compress_to_vec(
            std::io::Cursor::new(&raw),
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        let dst = out.join(name);
        if fs::write(&dst, &packed).is_err() {
            println!("cargo:warning=写入 {name} 失败");
        }
        println!(
            "cargo:warning=内嵌资源 {rel}: {} → {} 字节",
            raw.len(),
            packed.len()
        );
    }
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=tools/pp.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    pack_assets(&manifest_dir, &out_dir);
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = out_dir;
    let manifest = manifest_dir;
    let ico = manifest.join("assets/app.ico");
    if !ico.is_file() {
        println!("cargo:warning=缺少图标文件，跳过资源嵌入");
        return;
    }
    let ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let quad = {
        let mut parts: Vec<String> = ver.split('.').map(|s| s.to_string()).collect();
        while parts.len() < 4 {
            parts.push("0".into());
        }
        parts.join(",")
    };
    let rc = out.join("app.rc");
    let body = format!(
        "1 ICON \"{icon}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {quad}\n\
         PRODUCTVERSION {quad}\n\
         FILEOS 0x40004\n\
         FILETYPE 0x1\n\
         BEGIN\n\
         BLOCK \"StringFileInfo\"\n\
         BEGIN\n\
         BLOCK \"080404b0\"\n\
         BEGIN\n\
         VALUE \"FileDescription\", \"TokenTally - AI 用量账本\"\n\
         VALUE \"FileVersion\", \"{ver}\"\n\
         VALUE \"ProductName\", \"TokenTally\"\n\
         VALUE \"ProductVersion\", \"{ver}\"\n\
         VALUE \"OriginalFilename\", \"TokenTally.exe\"\n\
         END\n\
         END\n\
         BLOCK \"VarFileInfo\"\n\
         BEGIN\n\
         VALUE \"Translation\", 0x804, 1200\n\
         END\n\
         END\n",
        // rc 字符串里反斜杠是转义符，路径统一用正斜杠
        icon = ico.display().to_string().replace('\\', "/"),
        quad = quad,
        ver = ver
    );
    if fs::write(&rc, body).is_err() {
        println!("cargo:warning=写入 rc 失败");
        return;
    }

    let pp_src = manifest.join("tools/pp.rs");
    let pp = out.join("pp.exe");
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let pp_ok = if pp_src.is_file() {
        Command::new(&rustc)
            .arg("-O")
            .arg("-C")
            .arg("panic=abort")
            .arg("-C")
            .arg("strip=symbols")
            .arg("-o")
            .arg(&pp)
            .arg(&pp_src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        false
    };

    let obj = out.join("app_res.o");
    let mut cmd = Command::new("windres");
    cmd.arg("-i")
        .arg(&rc)
        .arg("-o")
        .arg(&obj)
        .arg("-O")
        .arg("coff")
        .arg("-c")
        .arg("65001");
    if pp_ok {
        cmd.arg("--preprocessor").arg(&pp);
    }
    match cmd.status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg={}", obj.display()),
        _ => println!("cargo:warning=windres 不可用，跳过图标嵌入"),
    }
}
