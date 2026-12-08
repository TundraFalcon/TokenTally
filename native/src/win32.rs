//! Win32 窗口控制：整窗缩放与整窗半透明（分层窗口 LWA_ALPHA）。
//!
//! 为什么不用 CSS：WebView2 里 `transparent` 只透到 WinForms 背景，
//! `backdrop-filter` 也无法穿透到桌面，只有窗口级 alpha 能真正透出桌面。

use crate::store::Shared;
use std::sync::Arc;

type Hwnd = isize;

const GWL_EXSTYLE: i32 = -20;
const WS_EX_LAYERED: isize = 0x0008_0000;
const LWA_ALPHA: u32 = 0x0000_0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SW_MAXIMIZE: i32 = 3;
const SW_RESTORE: i32 = 9;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const WM_CLOSE: u32 = 0x0010;
const WM_NCLBUTTONDOWN: u32 = 0x00A1;
const HTCAPTION: usize = 2;

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

extern "system" {
    fn GetWindowRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
    fn SetLayeredWindowAttributes(hwnd: Hwnd, color: u32, alpha: u8, flags: u32) -> i32;
    fn SetWindowTextW(hwnd: Hwnd, text: *const u16) -> i32;
    fn IsZoomed(hwnd: Hwnd) -> i32;
    fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn ReleaseCapture() -> i32;
    fn SendMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn PostMessageW(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> i32;
}

/// 无边框窗口的自绘标题区拖动：交回系统接管，拖动期间由 Windows 处理
/// 光标与屏幕边缘吸附。`SendMessageW` 会阻塞到拖动结束，调用方应放到
/// 独立线程，避免占住 HTTP 连接。
pub fn start_drag(hwnd: Hwnd) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        ReleaseCapture();
        SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, 0);
    }
}

/// 无边框窗口没有系统关闭按钮，由页面上的 × 触发。
pub fn close(hwnd: Hwnd) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
}

/// 无边框窗口的边缘缩放：`dir` 取 HTLEFT(10)…HTBOTTOMRIGHT(17)，
/// 页面在窗口四边/四角按下时传入对应值，交回系统处理缩放。
pub fn start_resize(hwnd: Hwnd, dir: usize) {
    if hwnd == 0 || !(10..=17).contains(&dir) {
        return;
    }
    unsafe {
        ReleaseCapture();
        SendMessageW(hwnd, WM_NCLBUTTONDOWN, dir, 0);
    }
}

pub fn window_rect(hwnd: Hwnd) -> Option<Rect> {
    if hwnd == 0 {
        return None;
    }
    let mut r = Rect::default();
    if unsafe { GetWindowRect(hwnd, &mut r) } == 0 {
        return None;
    }
    Some(r)
}

/// 直接指定**整窗外框**尺寸（不移动），用于启动即为精简窗的场景。
pub fn resize_outer(hwnd: Hwnd, w: i32, h: i32) {
    if hwnd == 0 {
        return;
    }
    let Some(r) = window_rect(hwnd) else { return };
    let (x, y) = clamp_to_screen(r.left, r.top, w, h);
    unsafe {
        SetWindowPos(hwnd, 0, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

pub fn set_title(hwnd: Hwnd, text: &str) {
    if hwnd == 0 {
        return;
    }
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SetWindowTextW(hwnd, wide.as_ptr()) };
}

/// 整窗不透明度：0.55–1.0，1.0 时仍保留分层样式只为避免反复增删导致闪烁。
pub fn set_alpha(hwnd: Hwnd, alpha: f64) -> bool {
    if hwnd == 0 {
        return false;
    }
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    if ex & WS_EX_LAYERED == 0 {
        unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED) };
    }
    let byte = (alpha.clamp(0.05, 1.0) * 255.0).round() as u8;
    unsafe { SetLayeredWindowAttributes(hwnd, 0, byte, LWA_ALPHA) != 0 }
}

fn clamp_to_screen(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    (x.clamp(0, (sw - w).max(0)), y.clamp(0, (sh - h).max(0)))
}

/// 进入精简窗：记住原尺寸/位置，整窗缩到 w×h，并设半透明。
pub fn enter_compact(shared: &Arc<Shared>, w: i32, h: i32, alpha: f64) -> bool {
    let hwnd = *shared.hwnd.lock().unwrap();
    let Some(rect) = window_rect(hwnd) else {
        return false;
    };
    let maximized = unsafe { IsZoomed(hwnd) } != 0;
    {
        let mut normal = shared.normal.lock().unwrap();
        if normal.is_none() {
            *normal = Some((rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top));
        }
        *shared.was_max.lock().unwrap() = maximized;
    }
    if maximized {
        unsafe { ShowWindow(hwnd, SW_RESTORE) };
    }
    let (x, y) = clamp_to_screen(rect.left, rect.top, w, h);
    unsafe {
        SetWindowPos(hwnd, 0, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    set_alpha(hwnd, alpha);
    set_title(hwnd, &format!("TokenTally v{} · 精简窗", crate::VERSION));
    *shared.compact.lock().unwrap() = true;
    true
}

/// 退出精简窗：还原不透明、原尺寸与位置；进入前是最大化则恢复最大化。
pub fn exit_compact(shared: &Arc<Shared>) -> (i32, i32) {
    let hwnd = *shared.hwnd.lock().unwrap();
    set_alpha(hwnd, 1.0);
    let saved = *shared.normal.lock().unwrap();
    let was_max = *shared.was_max.lock().unwrap();
    *shared.compact.lock().unwrap() = false;
    let (x, y, w, h) = saved.unwrap_or((0, 0, 1180, 820));
    set_title(hwnd, &format!("TokenTally v{} · 实时用量账本", crate::VERSION));
    if was_max {
        unsafe {
            SetWindowPos(hwnd, 0, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            ShowWindow(hwnd, SW_MAXIMIZE);
        }
        let r = window_rect(hwnd).unwrap_or(Rect::default());
        return (r.right - r.left, r.bottom - r.top);
    }
    let (cx, cy) = clamp_to_screen(x, y, w, h);
    unsafe {
        SetWindowPos(hwnd, 0, cx, cy, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    (w, h)
}
