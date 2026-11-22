# -*- coding: utf-8 -*-
"""桌面入口：内嵌 WebView 承载本地面板，不依赖外部浏览器。"""
import threading

from .server import create_server
from .version import __version__


def run_desktop(port=0, compact=False, width=1180, height=820):
    server = create_server(host="127.0.0.1", port=port)
    actual = server.server_address[1]
    server.scanner.start()
    http_thread = threading.Thread(target=server.serve_forever, daemon=True)
    http_thread.start()

    url = "http://127.0.0.1:%d/%s" % (actual, "?compact=1" if compact else "")
    try:
        import webview
    except Exception as e:  # 缺 WebView2 运行时时给出明确提示，而不是静默失败
        server.shutdown()
        server.server_close()
        server.scanner.stop()
        raise SystemExit("无法加载内嵌 WebView：%s\n请安装 Microsoft Edge WebView2 Runtime。" % e)

    webview.create_window(
        "TokenTally v%s · 实时用量账本" % __version__,
        url=url,
        width=width,
        height=height,
        min_size=(720, 520),
        background_color="#0f1115",
    )
    try:
        webview.start()
    finally:
        try:
            server.shutdown()
        except Exception:
            pass
        server.server_close()
        server.scanner.stop()
    return 0
