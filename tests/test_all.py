# -*- coding: utf-8 -*-
"""TokenTally 单元测试 + 真实日志集成测试。"""
import datetime
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from src import aggregate, paths, pricing, project
from src.models import UsageRecord, summarize


def rec(date, model="m1", platform="Codex", proj="p", u=10, c=90, o=5):
    return UsageRecord(date, platform, model, proj, 1, u, c, o, "f", 1, "x")


class ProjectTest(unittest.TestCase):
    def test_from_cwd(self):
        self.assertEqual(project.from_cwd("C:\\Users\\hp\\DevShield"), "DevShield")
        self.assertEqual(project.from_cwd(""), "未归类")

    def test_from_workbuddy_dir(self):
        self.assertEqual(project.from_workbuddy_dir("h-token totaly"), "token totaly")
        self.assertEqual(project.from_workbuddy_dir("h-DevShield"), "DevShield")
        self.assertEqual(project.from_workbuddy_dir("c-Users-hp-WorkBuddy-Claw"), "Claw")
        self.assertEqual(
            project.from_workbuddy_dir("c-Users-hp-WorkBuddy-2026-11-03-23-12-04"),
            "WorkBuddy",
        )


class AggregateTest(unittest.TestCase):
    def test_range_start(self):
        today = datetime.date(2026, 11, 21)
        self.assertEqual(aggregate.range_start("day", today), today)
        self.assertEqual(aggregate.range_start("week", today).isoformat(), "2026-11-16")
        self.assertEqual(aggregate.range_start("month", today).isoformat(), "2026-11-01")
        self.assertIsNone(aggregate.range_start("all", today))

    def test_filter_and_group(self):
        rows = [rec("2026-11-20"), rec("2026-11-21"), rec("2026-11-01")]
        today = datetime.date(2026, 11, 21)
        self.assertEqual(len(aggregate.filter_range(rows, "day", today)), 1)
        self.assertEqual(len(aggregate.filter_range(rows, "month", today)), 3)
        g = aggregate.group(rows, "model")
        self.assertEqual(len(g), 1)
        self.assertEqual(g[0]["total"], 315)

    def test_zero_total_excluded(self):
        rows = [rec("2026-11-21", u=0, c=0, o=0)]
        self.assertEqual(aggregate.group(rows, "model"), [])


class PricingTest(unittest.TestCase):
    def test_cost(self):
        models = {"m1": {"input": 1.0, "cached_input": 0.1, "output": 2.0}}
        row = {"key": "m1", "uncached_in": 1_000_000, "cached_in": 2_000_000, "out": 500_000}
        self.assertAlmostEqual(pricing.cost(row, models), 1.0 + 0.2 + 1.0)

    def test_unknown_is_none(self):
        self.assertIsNone(pricing.cost({"key": "unknown", "uncached_in": 1, "cached_in": 0, "out": 0}, {}))

    def test_logged_usd_wins(self):
        models = {"m1": {"input": 99.0, "cached_input": 99.0, "output": 99.0}}
        row = {"key": "m1", "uncached_in": 1_000_000, "cached_in": 0,
               "out": 0, "logged_usd": 1.25}
        self.assertAlmostEqual(pricing.cost(row, models), 1.25)


class PathsTest(unittest.TestCase):
    def test_app_dir_in_source_mode(self):
        root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        self.assertEqual(os.path.abspath(paths.APP_DIR), root)

    def test_bundled_resources_exist(self):
        self.assertTrue(os.path.isfile(paths.resource_path("config.json")))
        self.assertTrue(os.path.isfile(paths.resource_path("pricing.json")))
        self.assertTrue(os.path.isfile(
            paths.resource_path(os.path.join("templates", "webui", "index.html"))))


class IntegrationTest(unittest.TestCase):
    def test_real_logs(self):
        from src.normalize import collect
        records, stats = collect()
        self.assertIn("Codex", stats)
        self.assertIn("WorkBuddy", stats)
        self.assertGreater(stats["Codex"]["files"], 0)
        self.assertGreater(stats["WorkBuddy"]["files"], 0)
        self.assertGreater(len(records), 0)
        total = summarize(records)["total"]
        # 平台会裁剪旧会话：本机 Codex + WorkBuddy 现存 38 个文件、4929 条记录、
        # 合计 5.66 亿 token，历史累计已低于 10 亿。阈值只防解析整体崩坏
        # （把总量算成接近 0），不锁死具体体量。
        self.assertGreater(total, 1e8)
        for r in records:
            self.assertTrue(r.source_file)
            self.assertGreater(r.line_no, 0)
            self.assertTrue(r.date)


if __name__ == "__main__":
    unittest.main()
