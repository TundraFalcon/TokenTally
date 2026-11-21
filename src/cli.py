# -*- coding: utf-8 -*-
"""命令行入口：scan（默认）/ check。"""
import argparse
import sys

from . import aggregate, config as cfg, discover, pricing
from .live import LiveStore
from .models import summarize
from .version import __version__


def fmt(n):
    n = float(n)
    if n >= 1e9:
        return "%.2fB" % (n / 1e9)
    if n >= 1e6:
        return "%.2fM" % (n / 1e6)
    if n >= 1e3:
        return "%.1fK" % (n / 1e3)
    return str(int(n))


def bar(value, maxv, width=34):
    if not maxv:
        return ""
    n = max(1, int(value / maxv * width))
    return "#" * n


def print_report(range_key="all", by="model", top=None):
    conf = cfg.get()
    top = top or conf["top_n"]
    store = LiveStore()
    store.scan()
    records, stats = store.records(), store.stats()
    rows = aggregate.filter_range(records, range_key)
    total = summarize(rows)
    models = pricing.load()

    print("TokenTally v%s" % __version__)
    print("=" * 64)
    print("本地库：", store.db_path)
    found_files = discover.discover()
    detected = discover.status_lines(found_files)
    print("平台探测：")
    for name, files in detected:
        mark = "OK" if files else "--"
        extra = ""
        if name in stats:
            extra = "  %d 条记录" % stats[name]["records"]
        print("  [%s] %-12s %d 个文件%s" % (mark, name, files, extra))
    print("")
    print("范围：%s  记录：%d  总量：%s  命中率：%.1f%%  请求：%d" % (
        range_key, len(rows), fmt(total["total"]), total["hit_rate"] * 100,
        total["requests"]))
    print("拆分：未缓存 %s / 缓存 %s / 输出 %s" % (
        fmt(total["uncached_in"]), fmt(total["cached_in"]), fmt(total["out"])))
    print("")

    groups = aggregate.group(rows, by)
    groups = groups[:top]
    maxv = groups[0]["total"] if groups else 0
    priced = unpriced = 0
    print("按%s（降序，前 %d）：" % (by, len(groups)))
    for g in groups:
        cost = pricing.cost(g, models)
        if cost is None:
            money = "  --  "
            unpriced += 1
        else:
            money = "$%8.2f" % cost
            priced += 1
        print("  %-24s %-34s %9s  %s" % (
            g["key"][:24], bar(g["total"], maxv), fmt(g["total"]), money))
    print("")
    print("定价：%d 个已定价，%d 个未定价（未定价不计入费用）" % (priced, unpriced))
    return total


def main(argv=None):
    p = argparse.ArgumentParser(prog="tokentally")
    p.add_argument("command", nargs="?", default="scan",
                   choices=["scan", "check", "web", "merge", "dbinfo"])
    p.add_argument("file", nargs="?", help="merge 命令的源数据库路径")
    p.add_argument("--range", default="all", choices=["day", "week", "month", "all"])
    p.add_argument("--by", default="model", choices=["model", "platform", "project"])
    p.add_argument("--top", type=int, default=None)
    p.add_argument("--port", type=int, default=8765, help="WebUI 本地端口（默认 8765）")
    p.add_argument("--interval", type=float, default=None, help="扫描间隔秒数（默认取配置）")
    p.add_argument("--no-browser", action="store_true", help="启动 WebUI 但不自动打开浏览器")
    p.add_argument("--database", default=None, help="本地聚合库路径（默认软件根目录 tokentally.jsonl）")
    args = p.parse_args(argv)
    if args.command == "check":
        print("version:", __version__)
        return 0
    if args.command == "web":
        from .server import run_web
        return run_web(port=args.port, interval=args.interval,
                       open_browser=not args.no_browser, db_path=args.database)
    if args.command in ("merge", "dbinfo"):
        from . import store_db
        if args.command == "dbinfo":
            info = store_db.summary(args.database)
            print("本地库：", store_db.db_path(args.database))
            for k in ("records", "models", "projects", "first_date", "last_date",
                      "tokens", "credit", "logged_usd"):
                print("  %-12s %s" % (k, info[k]))
            return 0
        if not args.file:
            print("用法：python -m src.cli merge <另一台电脑的 tokentally.jsonl>")
            return 2
        result = store_db.merge(args.file, args.database)
        print("源库：", result["source"])
        print("目标：", result["target"])
        print("源记录 %d 条，新增 %d 条，按 fingerprint 跳过 %d 条" % (
            result["source_records"], result["added"], result["skipped"]))
        return 0
    print_report(args.range, args.by, args.top)
    return 0


if __name__ == "__main__":
    sys.exit(main())
