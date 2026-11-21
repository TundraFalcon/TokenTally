# -*- coding: utf-8 -*-
"""本地 WebUI 服务：只监听 127.0.0.1，无外部资源、无遥测。"""
import json
import os
import threading
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

from .live import LiveStore, ScannerThread
from .version import __version__

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HTML_PATH = os.path.join(ROOT, "templates", "webui", "index.html")


def load_html():
    with open(HTML_PATH, encoding="utf-8") as fh:
        return fh.read()


class Handler(BaseHTTPRequestHandler):
    server_version = "TokenTally/" + __version__

    def log_message(self, fmt, *args):
        pass  # 本地工具不写访问日志

    def _send(self, code, body, ctype):
        data = body.encode("utf-8") if isinstance(body, str) else body
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)

    def _snapshot(self):
        q = parse_qs(urlparse(self.path).query)
        get = lambda k, d=None: (q.get(k) or [d])[0]
        top = get("top")
        return self.server.store.snapshot(
            range_key=get("range", "all"),
            by=get("by", "model"),
            platform=get("platform", "all"),
            project=get("project", "all"),
            top=int(top) if top else None,
            effective_only=get("effective", "0") == "1",
            unit=get("unit", "token"),
        )

    def do_GET(self):
        path = urlparse(self.path).path
        if path in ("/", "/index.html"):
            self._send(200, self.server.html, "text/html; charset=utf-8")
        elif path == "/api/snapshot":
            self._send(200, json.dumps(self._snapshot(), ensure_ascii=False),
                       "application/json; charset=utf-8")
        elif path == "/health":
            self._send(200, json.dumps({"ok": True, "version": __version__}),
                       "application/json; charset=utf-8")
        else:
            self._send(404, "not found", "text/plain; charset=utf-8")

    def do_POST(self):
        path = urlparse(self.path).path
        if path == "/api/refresh":
            self.server.store.scan()
            self._send(200, json.dumps(self._snapshot(), ensure_ascii=False),
                       "application/json; charset=utf-8")
            return
        if path == "/api/reload":
            self.server.store.reload()
            self._send(200, json.dumps(self._snapshot(), ensure_ascii=False),
                       "application/json; charset=utf-8")
            return
        if path == "/api/merge":
            try:
                n = int(self.headers.get("Content-Length", 0))
                body = json.loads(self.rfile.read(n).decode("utf-8"))
                from . import store_db
                result = store_db.merge(body["source"], self.server.store.db_path)
                self.server.store.reload()
                result["snapshot"] = self._snapshot()
                self._send(200, json.dumps(result, ensure_ascii=False),
                           "application/json; charset=utf-8")
            except Exception as e:
                self._send(400, json.dumps({"error": str(e)}, ensure_ascii=False),
                           "application/json; charset=utf-8")
            return
        self._send(404, "not found", "text/plain; charset=utf-8")


def create_server(host="127.0.0.1", port=8765, interval=None, db_path=None):
    store = LiveStore(interval=interval, db_path=db_path)
    store.scan()
    scanner = ScannerThread(store, interval=interval)
    server = ThreadingHTTPServer((host, port), Handler)
    server.store = store
    server.scanner = scanner
    server.html = load_html()
    return server


def run_web(host="127.0.0.1", port=8765, interval=None, open_browser=True, db_path=None):
    server = create_server(host, port, interval, db_path)
    server.scanner.start()
    url = "http://%s:%d/" % (host, port)
    print("TokenTally v%s 实时面板已启动：%s" % (__version__, url))
    print("按 Ctrl+C 停止。")
    if open_browser:
        threading.Timer(0.4, lambda: webbrowser.open(url)).start()
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.scanner.stop()
        server.server_close()
    return 0
