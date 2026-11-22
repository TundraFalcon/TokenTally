//! 桌面窗口：tao 建窗 + wry 内嵌 WebView2（系统自带运行时）。
//!
//! 相比 PyInstaller 打包，这里没有解包步骤，窗口首屏几百毫秒内出现。

use crate::store::Shared;
use crate::win32;
use std::sync::Arc;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::platform::windows::WindowExtWindows;
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

pub fn run(
    shared: Arc<Shared>,
    url: String,
    compact_boot: bool,
    width: i32,
    height: i32,
) -> Result<(), String> {
    // url 已由调用方带好 oswin/compact 参数，这里只负责建窗
    let event_loop = EventLoop::new();
    let title = if compact_boot {
        format!("TokenTally v{} · 精简窗", crate::VERSION)
    } else {
        format!("TokenTally v{} · 实时用量账本", crate::VERSION)
    };
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(LogicalSize::new(width as f64, height as f64))
        .with_min_inner_size(LogicalSize::new(300.0, 380.0))
        .build(&event_loop)
        .map_err(|e| format!("创建窗口失败：{}", e))?;

    let hwnd = window.hwnd();
    *shared.hwnd.lock().unwrap() = hwnd;
    *shared.compact.lock().unwrap() = compact_boot;
    if compact_boot {
        win32::set_alpha(hwnd, crate::ui_settings::load().alpha);
    }

    if compact_boot {
        // tao 的 inner_size 是客户区，这里按整窗外框校正到 320×470
        win32::resize_outer(hwnd, width, height);
    }

    let _webview = WebViewBuilder::new()
        .with_url(url)
        .build(&window)
        .map_err(|e| format!("创建内嵌浏览器失败：{}\n请确认已安装 Microsoft Edge WebView2 Runtime。", e))?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
