# -*- coding: utf-8 -*-
"""桌面入口：内嵌 WebView 承载本地面板，不依赖外部浏览器。

精简模式由界面调用桥接方法驱动：整扇窗口缩到小尺寸，并用 Win32 分层窗口
（WS_EX_LAYERED + LWA_ALPHA）做整窗半透明，透明度由设置里的滑块调节。
"""
import ctypes
import threading

from . import ui_settings
from .server import create_server
from .version import __version__

# 精简窗默认外形尺寸（逻辑像素，含标题栏与边框）
COMPACT_SIZE = (320, 470)
NORMAL_SIZE = (1180, 820)
WINDOW_TITLE = "TokenTally v%s · 实时用量账本" % __version__

_GWL_EXSTYLE = -20
_WS_EX_LAYERED = 0x00080000
_LWA_ALPHA = 0x00000002


def _hwnd(window):
    """取 WinForms 原生窗口句柄；拿不到时返回 None，调用方退回纯 CSS 方案。"""
    try:
        return int(window.native.Handle.ToInt64())
    except Exception:
        return None


def set_window_alpha(window, alpha):
    """整窗半透明：alpha 1.0 视为不透明。分层样式一旦加上就保留，避免重复切换闪烁。"""
    hwnd = _hwnd(window)
    if not hwnd:
        return False
    try:
        user32 = ctypes.windll.user32
        ex = user32.GetWindowLongW(hwnd, _GWL_EXSTYLE)
        if not ex & _WS_EX_LAYERED:
            user32.SetWindowLongW(hwnd, _GWL_EXSTYLE, ex | _WS_EX_LAYERED)
        value = max(0, min(255, int(round(float(alpha) * 255))))
        return bool(user32.SetLayeredWindowAttributes(hwnd, 0, value, _LWA_ALPHA))
    except Exception:
        return False


def _set_title(window, title):
    try:
        window.set_title(title)
    except Exception:
        pass


def _screen_size():
    try:
        import webview
        screen = webview.screens[0]
        if screen.width and screen.height:
            return int(screen.width), int(screen.height)
    except Exception:
        pass
    return 1920, 1080


class UiBridge:
    """前端可调用的窗口与设置接口（window.pywebview.api）。"""

    def __init__(self, width=NORMAL_SIZE[0], height=NORMAL_SIZE[1], compact=False):
        self._window = None  # 下划线前缀：pywebview 只暴露公开属性，避免递归遍历窗口对象
        self._normal = (int(width), int(height))
        self._anchor = (0, 0)
        self._compact = compact
        self._was_maximized = False

    def bind(self, window):
        self._window = window
        try:
            self._anchor = (int(window.x), int(window.y))
        except Exception:
            pass

    # ---- 窗口尺寸 ----
    def enter_compact(self, width=None, height=None):
        window = self._window
        if window is None:
            return {"ok": False, "reason": "no-window"}
        try:
            target_w = int(width or COMPACT_SIZE[0])
            target_h = int(height or COMPACT_SIZE[1])
            if not self._compact:
                self._normal = (int(window.width), int(window.height))
                self._anchor = (int(window.x), int(window.y))
                self._compact = True
                # 最大化状态下 SetWindowPos 不会生效，先还原再缩
                try:
                    if int(getattr(window.native, "WindowState", 0)) == 2:
                        self._was_maximized = True
                        window.restore()
                except Exception:
                    pass
            window.resize(target_w, target_h)
            sw, sh = _screen_size()
            x = min(max(0, self._anchor[0]), max(0, sw - target_w))
            y = min(max(0, self._anchor[1]), max(0, sh - target_h))
            window.move(x, y)
            alpha = ui_settings.load()["alpha"]
            applied = set_window_alpha(window, alpha)
            _set_title(window, "TokenTally v%s · 精简窗" % __version__)
            return {"ok": True, "width": target_w, "height": target_h,
                    "alpha": alpha, "alpha_applied": bool(applied)}
        except Exception as e:
            return {"ok": False, "reason": str(e)}

    def exit_compact(self):
        window = self._window
        if window is None:
            return {"ok": False, "reason": "no-window"}
        try:
            if not self._compact:
                return {"ok": True, "width": int(window.width), "height": int(window.height)}
            self._compact = False
            # 先还原不透明，再放大窗口，避免放大过程中看到穿透的桌面
            set_window_alpha(window, 1.0)
            _set_title(window, WINDOW_TITLE)
            if self._was_maximized:
                # 原先就是最大化：直接恢复最大化，不再按像素还原
                self._was_maximized = False
                window.maximize()
                return {"ok": True, "maximized": True}
            width = max(300, self._normal[0])
            height = max(380, self._normal[1])
            window.resize(width, height)
            sw, sh = _screen_size()
            x = min(max(0, self._anchor[0]), max(0, sw - width))
            y = min(max(0, self._anchor[1]), max(0, sh - height))
            window.move(x, y)
            return {"ok": True, "width": width, "height": height}
        except Exception as e:
            return {"ok": False, "reason": str(e)}

    def apply_alpha(self, value):
        """滑块拖动时实时生效，不落盘。"""
        if not self._compact or self._window is None:
            return {"ok": True, "alpha": ui_settings.load()["alpha"], "applied": False}
        alpha = ui_settings.sanitize({"alpha": value})["alpha"]
        ok = set_window_alpha(self._window, alpha)
        return {"ok": True, "alpha": alpha, "applied": bool(ok)}

    # ---- 设置读写 ----
    def load_settings(self):
        data = ui_settings.load()
        data["compact_size"] = {"width": COMPACT_SIZE[0], "height": COMPACT_SIZE[1]}
        data["desktop"] = True
        return data

    def save_settings(self, data):
        try:
            path = ui_settings.save(data if isinstance(data, dict) else {})
            return {"ok": True, "path": path, "settings": ui_settings.load()}
        except Exception as e:
            return {"ok": False, "reason": str(e)}


def run_desktop(port=0, compact=False, width=NORMAL_SIZE[0], height=NORMAL_SIZE[1]):
    server = create_server(host="127.0.0.1", port=port)
    actual = server.server_address[1]
    server.scanner.start()
    http_thread = threading.Thread(target=server.serve_forever, daemon=True)
    http_thread.start()

    # 上次退出时是精简窗就以小窗开场：窗口尺寸必须在这里定，页面内再缩会撞上显示时序
    saved = ui_settings.load()
    compact = bool(compact or saved["compact"])
    url = "http://127.0.0.1:%d/?oswin=1%s" % (actual, "&compact=1" if compact else "")
    try:
        import webview
    except Exception as e:  # 缺 WebView2 运行时时给出明确提示，而不是静默失败
        server.shutdown()
        server.server_close()
        server.scanner.stop()
        raise SystemExit("无法加载内嵌 WebView：%s\n请安装 Microsoft Edge WebView2 Runtime。" % e)

    bridge = UiBridge(width, height, compact=compact)
    start_w, start_h = COMPACT_SIZE if compact else (width, height)
    window = webview.create_window(
        WINDOW_TITLE,
        url=url,
        width=start_w,
        height=start_h,
        min_size=(300, 380),
        background_color="#0f1115",
        js_api=bridge,
    )
    bridge.bind(window)

    def post_start():
        if compact:
            bridge._normal = (width, height)
            set_window_alpha(window, saved["alpha"])
            _set_title(window, "TokenTally v%s · 精简窗" % __version__)

    try:
        webview.start(post_start)
    finally:
        try:
            server.shutdown()
        except Exception:
            pass
        server.server_close()
        server.scanner.stop()
    return 0
