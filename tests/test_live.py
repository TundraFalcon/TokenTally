# -*- coding: utf-8 -*-
"""实时增量扫描与 WebUI 快照测试。"""
import hashlib
import json
import os
import sys
import tempfile
import threading
import unittest
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from src.live import LiveStore
from src.server import create_server, load_html
from src.version import __version__


def cb_line(tid, model, cwd, ts="2026-11-21T10:00:00+08:00"):
    return json.dumps({
        "type": "turn_context", "timestamp": ts,
        "payload": {"turn_id": tid, "model": model, "cwd": cwd},
    }, ensure_ascii=False)


def cu_line(tid, ts, inp, cached, out):
    return json.dumps({
        "type": "token_usage_record", "timestamp": ts,
        "payload": {"turn_id": tid, "usage": {
            "input_tokens": inp, "cached_input_tokens": cached,
            "output_tokens": out}},
    }, ensure_ascii=False)


def wb_line(mid, ts, model, inp, cached, out):
    return json.dumps({
        "id": mid, "timestamp": ts,
        "providerData": {"model": model, "usage": {
            "inputTokens": inp,
            "inputTokensDetails": [{"cached_tokens": cached}],
            "outputTokens": out}},
    }, ensure_ascii=False)


class LiveStoreTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = self.tmp.name
        self.codex = os.path.join(root, "codex")
        self.wb = os.path.join(root, "wb", "h-Demo")
        os.makedirs(self.codex)
        os.makedirs(self.wb)
        self.cpath = os.path.join(self.codex, "rollout-a.jsonl")
        self.wpath = os.path.join(self.wb, "s.jsonl")
        with open(self.cpath, "w", encoding="utf-8") as f:
            f.write(cb_line("t1", "m1", "C:/work/Proj") + "\n")
            f.write(cu_line("t1", "2026-11-21T10:00:01+08:00", 100, 40, 10) + "\n")
        with open(self.wpath, "w", encoding="utf-8") as f:
            f.write(wb_line("1", 1763700000000, "m2", 200, 50, 20) + "\n")
        self.platforms = {
            "Codex": {"root": self.codex, "pattern": "*.jsonl", "enabled": True},
            "WorkBuddy": {"root": os.path.join(root, "wb"),
                          "pattern": "*.jsonl", "enabled": True},
        }
        self.store = LiveStore(platforms=self.platforms, max_mb=10)

    def tearDown(self):
        self.tmp.cleanup()

    def test_incremental_append_and_noop(self):
        first = self.store.scan()
        self.assertEqual(first["added"], 2)
        self.assertEqual(first["removed"], 0)
        rev = self.store.revision
        with open(self.cpath, "a", encoding="utf-8") as f:
            f.write(cu_line("t1", "2026-11-21T10:00:02+08:00", 300, 100, 30) + "\n")
        with open(self.wpath, "a", encoding="utf-8") as f:
            f.write(wb_line("2", 1763700060000, "m2", 400, 80, 40) + "\n")
        second = self.store.scan()
        self.assertEqual(second["added"], 2)
        self.assertGreater(self.store.revision, rev)
        rev2 = self.store.revision
        third = self.store.scan()
        self.assertEqual(third["added"], 0)
        self.assertEqual(self.store.revision, rev2)

    def test_partial_line_is_carried(self):
        self.store.scan()
        tail = cu_line("t1", "2026-11-21T10:00:03+08:00", 500, 200, 50)
        half = len(tail) // 2
        with open(self.cpath, "a", encoding="utf-8") as f:
            f.write(tail[:half])
        self.assertEqual(self.store.scan()["added"], 0)
        with open(self.cpath, "a", encoding="utf-8") as f:
            f.write(tail[half:] + "\n")
        self.assertEqual(self.store.scan()["added"], 1)

    def test_truncate_resets_file_records(self):
        self.store.scan()
        with open(self.cpath, "a", encoding="utf-8") as f:
            f.write(cu_line("t1", "2026-11-21T10:00:02+08:00", 300, 100, 30) + "\n")
        with open(self.wpath, "a", encoding="utf-8") as f:
            f.write(wb_line("2", 1763700060000, "m2", 400, 80, 40) + "\n")
        self.store.scan()
        self.assertEqual(len(self.store.records()), 4)
        with open(self.cpath, "w", encoding="utf-8") as f:
            f.write("")
        out = self.store.scan()
        self.assertEqual(out["removed"], 2)
        self.assertEqual(len(self.store.records()), 2)

    def test_snapshot_shape_and_order(self):
        self.store.scan()
        snap = self.store.snapshot(range_key="all", by="model", top=10)
        self.assertEqual(snap["version"], __version__)
        self.assertEqual(snap["by"], "model")
        self.assertGreater(snap["total"]["total"], 0)
        self.assertEqual(len(snap["bars"]), 2)
        self.assertTrue(snap["sources"])
        self.assertIsInstance(snap["daily"], list)

    def test_no_write_to_source(self):
        before = {}
        for p in (self.cpath, self.wpath):
            with open(p, "rb") as f:
                before[p] = hashlib.sha256(f.read()).hexdigest()
        self.store.scan()
        self.store.scan()
        for p, h in before.items():
            with open(p, "rb") as f:
                self.assertEqual(hashlib.sha256(f.read()).hexdigest(), h)


class WebUITest(unittest.TestCase):
    def test_html_has_no_external_resources(self):
        html = load_html()
        self.assertIn("TokenTally", html)
        self.assertNotIn("<script src=", html)
        self.assertNotIn("<link href=", html)
        self.assertNotIn("https://", html)
        self.assertNotIn("http://", html)

    def test_server_api(self):
        srv = create_server(port=0, interval=2)
        port = srv.server_address[1]
        th = threading.Thread(target=srv.serve_forever, daemon=True)
        th.start()
        try:
            with urllib.request.urlopen(
                    "http://127.0.0.1:%d/api/snapshot?range=all&by=project" % port,
                    timeout=15) as r:
                data = json.loads(r.read().decode("utf-8"))
            self.assertEqual(data["by"], "project")
            self.assertGreater(len(data["bars"]), 0)
            totals = [b["total"] for b in data["bars"]]
            self.assertEqual(totals, sorted(totals, reverse=True))
            req = urllib.request.Request(
                "http://127.0.0.1:%d/api/refresh?range=day" % port,
                data=b"", method="POST")
            with urllib.request.urlopen(req, timeout=15) as r:
                refreshed = json.loads(r.read().decode("utf-8"))
            self.assertEqual(refreshed["range"], "day")
        finally:
            srv.shutdown()
            srv.server_close()
            th.join(timeout=3)


if __name__ == "__main__":
    unittest.main()
