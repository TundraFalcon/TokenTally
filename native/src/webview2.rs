//! WebView2 加载器桥接。
//!
//! wry 调用 `CreateCoreWebView2EnvironmentWithOptions` 启动内核，这个符号通常
//! 来自 `WebView2Loader.dll`。若直接链接它，exe 启动时就要求同目录存在该 DLL，
//! 无法做成单文件；因此这里改为：
//!   1. 编译期把官方加载器内嵌进 exe；
//!   2. 运行时释放到 %LOCALAPPDATA%\TokenTally\；
//!   3. 用 GetProcAddress 动态取函数并转发。
//!
//! 动态调用绕开了导入表，单文件交付不再需要旁边的 DLL，也没有解包开销。

use std::ffi::c_void;
use std::sync::OnceLock;

const LOADER: &[u8] = include_bytes!("../vendor/WebView2Loader.dll");

type CreateEnvFn = unsafe extern "system" fn(
    *const u16,  // browserExecutableFolder
    *const u16,  // userDataFolder
    *mut c_void, // ICoreWebView2EnvironmentOptions
    *mut c_void, // 完成回调
) -> i32;

extern "system" {
    fn LoadLibraryExW(path: *const u16, file: isize, flags: u32) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> *const c_void;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn trace(msg: &str) {
    use std::io::Write as _;
    let path = std::env::temp_dir().join("tt-wv2.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{}", msg);
    }
}

fn loader_path() -> Option<std::path::PathBuf> {
    let base = std::env::var("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("TokenTally");
    if let Err(e) = std::fs::create_dir_all(&base) {
        trace(&format!("create_dir_all 失败 {}: {}", base.display(), e));
        return None;
    }
    let dll = base.join("WebView2Loader.dll");
    let need_write = std::fs::metadata(&dll)
        .map(|m| m.len() != LOADER.len() as u64)
        .unwrap_or(true);
    if need_write {
        if let Err(e) = std::fs::write(&dll, LOADER) {
            trace(&format!("写加载器失败 {}: {}", dll.display(), e));
            return None;
        }
    }
    trace(&format!("加载器就绪 {} ({} 字节)", dll.display(), LOADER.len()));
    Some(dll)
}

fn real_fn() -> Option<CreateEnvFn> {
    static FN: OnceLock<Option<usize>> = OnceLock::new();
    let addr = *FN.get_or_init(|| {
        let dll = loader_path()?;
        let path = wide(&dll.to_string_lossy());
        let module = unsafe { LoadLibraryExW(path.as_ptr(), 0, 0x0000_0008) };
        if module == 0 {
            trace(&format!("LoadLibraryExW 失败 err={}", std::io::Error::last_os_error()));
            return None;
        }
        let sym =
            unsafe { GetProcAddress(module, b"CreateCoreWebView2EnvironmentWithOptions\0".as_ptr()) };
        if sym.is_null() {
            trace("GetProcAddress 失败");
            None
        } else {
            trace(&format!("取得导出 0x{:x}", sym as usize));
            Some(sym as usize)
        }
    });
    addr.map(|a| unsafe { std::mem::transmute::<usize, CreateEnvFn>(a) })
}

/// 与 WebView2Loader.dll 同名同签名的导出：转发到官方加载器。
#[no_mangle]
pub extern "system" fn CreateCoreWebView2EnvironmentWithOptions(
    browser_executable_folder: *const u16,
    user_data_folder: *const u16,
    options: *mut c_void,
    handler: *mut c_void,
) -> i32 {
    match real_fn() {
        Some(f) => unsafe { f(browser_executable_folder, user_data_folder, options, handler) },
        // E_FAIL：上层据此提示安装 WebView2 运行时
        None => 0x8000_4005u32 as i32,
    }
}
