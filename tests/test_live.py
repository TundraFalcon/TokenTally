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

from src import store_db
from src.live import LiveStore
from src.models import UsageRecord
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
        self.db = os.path.join(root, "test.db")
        self.store = LiveStore(platforms=self.platforms, max_mb=10, db_path=self.db)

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

    def test_project_children_and_shares(self):
        """按项目/平台聚合时每个柱带模型下钻明细，占比归一；按模型视图不带。"""
        self.store.scan()
        proj = self.store.snapshot(range_key="all", by="project", top=10)
        self.assertGreater(len(proj["bars"]), 0)
        for bar in proj["bars"]:
            kids = bar.get("children")
            self.assertIsInstance(kids, list)
            self.assertGreater(len(kids), 0)
            for c in kids:
                for field in ("key", "total", "usd", "share_token", "share_usd"):
                    self.assertIn(field, c)
            self.assertAlmostEqual(sum(c["share_token"] for c in kids), 1.0, places=6)
        # 「其他（N 项）」合并柱同样带明细
        one = self.store.snapshot(range_key="all", by="project", top=1)
        if len(one["bars"]) > 1:
            self.assertIsInstance(one["bars"][-1].get("children"), list)
        # 按模型聚合无需下钻，保持 payload 精简
        model = self.store.snapshot(range_key="all", by="model", top=10)
        self.assertTrue(all("children" not in b for b in model["bars"]))
        # 平台维度同样可下钻
        plat = self.store.snapshot(range_key="all", by="platform", top=10)
        self.assertTrue(all(isinstance(b.get("children"), list) for b in plat["bars"]))

    def test_invalid_filter_falls_back_to_all(self):
        """非法筛选值（如旧版产生的 undefined）不得把记录筛成 0。"""
        self.store.scan()
        base = self.store.snapshot(range_key="all", by="model", top=10)
        self.assertGreater(base["records"], 0)
        for bad in ("undefined", "null", "", "不存在"):
            snap = self.store.snapshot(range_key="all", by="model", top=10,
                                       platform=bad, project=bad)
            self.assertEqual(snap["records"], base["records"], "platform=%r" % bad)
            self.assertEqual(len(snap["bars"]), len(base["bars"]))
        # 合法值仍应精确过滤
        ok = self.store.snapshot(range_key="all", by="model", top=10, platform="Codex")
        self.assertEqual(ok["records"], 1)
        self.assertEqual(ok["bars"][0]["key"], "m1")

    def test_db_persists_and_restores(self):
        self.store.scan()
        self.assertEqual(store_db.row_count(self.db), 2)
        restored = LiveStore(platforms=self.platforms, max_mb=10, db_path=self.db)
        self.assertEqual(len(restored.records()), 2)

    def test_merge_is_idempotent_by_fingerprint(self):
        self.store.scan()
        existing = self.store.records()[0]
        extra = UsageRecord("2026-11-21", "WorkBuddy", "m3", "Demo", 1,
                            10, 20, 5, "f", 99, "extra-fp", 1763700100, 2.0, 0)
        src = os.path.join(self.tmp.name, "other.db")
        store_db.insert_records([existing, extra], src)
        result = store_db.merge(src, self.db)
        self.assertEqual(result["added"], 1)
        self.assertEqual(result["skipped"], 1)
        self.assertEqual(store_db.row_count(self.db), 3)
        self.store.reload()
        self.assertEqual(len(self.store.records()), 3)

    def test_usd_unit_and_recent_stream(self):
        priced = UsageRecord("2026-11-21", "Codex", "deepseek-v4.1-flash", "PricedOnly",
                             1, 1_000_000, 0, 0, "f", 7, "priced-fp",
                             1763700200, 1.5, 0)
        store_db.insert_records([priced], self.db)
        self.store.reload()
        snap = self.store.snapshot(unit="usd", project="PricedOnly", by="model")
        self.assertEqual(snap["unit"], "usd")
        self.assertIsNotNone(snap["total_usd"])
        self.assertGreater(snap["total_usd"], 0)
        self.assertEqual(snap["bars"][0]["key"], "deepseek-v4.1-flash")
        self.assertGreater(len(snap["recent"]), 0)
        self.assertEqual(snap["recent"][0]["credit"], 1.5)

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
        self.assertIn("compactWin", html)
        self.assertIn("compactTabs", html)
        self.assertIn('data-v="bars"', html)
        self.assertIn('data-v="recent"', html)
        self.assertIn("function snapPos", html)
        self.assertIn("window.innerWidth*window.innerHeight/8", html)
        self.assertIn("backdrop-filter", html)
        self.assertNotIn("<script src=", html)
        self.assertNotIn("<link href=", html)
        self.assertNotIn("https://", html)
        self.assertNotIn("http://", html)

    def test_server_api(self):
        with tempfile.TemporaryDirectory() as td:
            srv = create_server(port=0, interval=2,
                                db_path=os.path.join(td, "api.db"))
            port = srv.server_address[1]
            th = threading.Thread(target=srv.serve_forever, daemon=True)
            th.start()
            try:
                with urllib.request.urlopen(
                        "http://127.0.0.1:%d/api/snapshot?range=all&by=project&unit=usd" % port,
                        timeout=15) as r:
                    data = json.loads(r.read().decode("utf-8"))
                self.assertEqual(data["by"], "project")
                self.assertEqual(data["unit"], "usd")
                self.assertGreater(len(data["bars"]), 0)
                self.assertIsInstance(data["recent"], list)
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
