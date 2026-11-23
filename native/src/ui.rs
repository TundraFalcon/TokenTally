//! 桌面窗口：tao 建窗 + wry 内嵌 WebView2（系统自带运行时）。
//!
//! 相比 PyInstaller 打包，这里没有解包步骤，窗口首屏几百毫秒内出现。
//! HTTP 线程通过 EventLoopProxy 请求主线程弹出独立的「工作区」子窗口。

use crate::store::Shared;
use crate::win32;
use std::sync::Arc;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowExtWindows;
use tao::window::{Window, WindowBuilder, WindowId};
use wry::{WebView, WebViewBuilder};

pub enum UserEvent {
    OpenWorkspace,
}

pub type Proxy = EventLoopProxy<UserEvent>;
pub type UiEventLoop = EventLoop<UserEvent>;

pub fn new_event_loop() -> UiEventLoop {
    EventLoopBuilder::<UserEvent>::with_user_event().build()
}

fn build_webview(window: &tao::window::Window, url: &str) -> Result<WebView, String> {
    WebViewBuilder::new()
        .with_url(url)
        .build(window)
        .map_err(|e| {
            format!(
                "创建内嵌浏览器失败：{}\n请确认已安装 Microsoft Edge WebView2 Runtime。",
                e
            )
        })
}

pub fn run(
    shared: Arc<Shared>,
    url: String,
    workspace_url: String,
    compact_boot: bool,
    width: i32,
    height: i32,
    event_loop: UiEventLoop,
    proxy: Proxy,
) -> Result<(), String> {
    let _ = proxy; // 保持代理存活；HTTP 线程持有它的克隆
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
    let main_id = window.id();

    let hwnd = window.hwnd();
    *shared.hwnd.lock().unwrap() = hwnd;
    *shared.compact.lock().unwrap() = compact_boot;
    if compact_boot {
        win32::set_alpha(hwnd, crate::ui_settings::load().alpha);
        // tao 的 inner_size 是客户区，这里按整窗外框校正到 320×470
        win32::resize_outer(hwnd, width, height);
    }

    let _webview = build_webview(&window, &url)?;

    let mut child: Option<(WindowId, Window, WebView)> = None;
    event_loop.run(move |event, el, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::OpenWorkspace) => {
                if child.is_some() {
                    return;
                }
                let win = WindowBuilder::new()
                    .with_title(format!("TokenTally v{} · 工作区分类", crate::VERSION))
                    .with_inner_size(LogicalSize::new(1060.0, 780.0))
                    .with_min_inner_size(LogicalSize::new(520.0, 420.0))
                    .build(el);
                let Ok(win) = win else { return };
                match build_webview(&win, &workspace_url) {
                    Ok(view) => child = Some((win.id(), win, view)),
                    Err(e) => {
                        crate::notify("工作区窗口打开失败", &e);
                    }
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                if window_id == main_id {
                    *control_flow = ControlFlow::Exit;
                } else if child.as_ref().map(|(id, _, _)| *id) == Some(window_id) {
                    child = None;
                }
            }
            _ => {}
        }
    });
}
