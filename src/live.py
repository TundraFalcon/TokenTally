# -*- coding: utf-8 -*-
"""实时增量扫描与快照。

复刻 token-ledger 的核心机制，但保持 TokenTally 的统一记录口径：
1. 只读日志；按字节偏移读取新增部分，残留半行留到下次补齐。
2. 文件清单缓存 30 秒，避免每次 tick 全目录遍历。
3. 文件被截断/重建时丢弃该文件的旧记录并从头解析。
4. revision 只在记录新增/移除时变化，前端据此决定是否重绘。
5. 任何异常都收敛为 last_error，不打断扫描循环。
"""
import datetime
import os
import threading
import time
import traceback

from . import adapters, aggregate, config as cfg, discover, pricing, store_db
from .models import summarize
from .version import __version__

ADAPTERS = {
    "Codex": adapters.codex,
    "WorkBuddy": adapters.workbuddy,
}

FILE_LIST_TTL = 30.0


def activity_start(today):
    """最近一整年的起点：去年同一天再往后一天，含今天共 365 天，跨 2 月 29 日为 366 天。

    与 Rust 侧 `activity_start` 和前端 `hmYearStart` 同口径。
    """
    import datetime as _dt

    day = _dt.date.fromisoformat(today)
    try:
        prev = day.replace(year=day.year - 1)
    except ValueError:  # 2 月 29 日在上一年不存在，退到 28 日
        prev = day.replace(year=day.year - 1, day=28)
    return (prev + _dt.timedelta(days=1)).isoformat()


class LiveStore:
    """增量扫描器；线程安全，供后台线程与 HTTP 线程共用。"""

    def __init__(self, platforms=None, max_mb=None, interval=None, db_path=None):
        conf = cfg.get()
        self.platforms = platforms or conf["platforms"]
        self.max_mb = max_mb or conf["max_file_mb"]
        self.interval = interval or conf.get("refresh_seconds", 3)
        self.db_path = store_db.ensure(db_path)
        self._lock = threading.RLock()
        self._files = {}
        self._files_at = 0.0
        self._offsets = {}        # path -> (byte offset, carry bytes)
        self._line_counts = {}    # path -> 已完整解析的行数
        self._states = {}         # path -> 适配器跨批状态
        self._by_file = {}        # path -> {fingerprint}
        self._records = {}        # fingerprint -> UsageRecord
        # 历史数据从本地库恢复：即使新电脑没有原始日志，历史账仍在。
        for rec in store_db.load_records(self.db_path):
            self._records[rec.fingerprint] = rec
            self._by_file.setdefault(rec.source_file, set()).add(rec.fingerprint)
        self._duplicates = 0
        self.revision = 0
        self.last_scan = 0.0
        self.last_added = 0
        self.last_removed = 0
        self.last_error = None

    # ---- 文件清单 ---------------------------------------------------------
    def _ensure_files(self, force=False):
        now = time.time()
        if force or not self._files or now - self._files_at > FILE_LIST_TTL:
            self._files = discover.discover(self.platforms)
            self._files_at = now

    def file_status(self):
        with self._lock:
            self._ensure_files()
            return [(name, len(self._files.get(name, [])))
                    for name in self.platforms]

    # ---- 扫描 -------------------------------------------------------------
    def _new_adapter_state(self, adapter, path):
        try:
            return adapter.new_state(path)
        except TypeError:
            return adapter.new_state()

    def _drop_file(self, path):
        fps = self._by_file.pop(path, set())
        removed = 0
        for fp in fps:
            if fp in self._records:
                del self._records[fp]
                removed += 1
        if removed:
            store_db.delete_fingerprints(fps, self.db_path)
        self._offsets.pop(path, None)
        self._line_counts.pop(path, None)
        self._states.pop(path, None)
        return removed

    def scan(self):
        """执行一次增量扫描，返回 {'added':n,'removed':n}。"""
        with self._lock:
            self._ensure_files()
            added = removed = 0
            new_records = []
            for platform, files in self._files.items():
                adapter = ADAPTERS.get(platform)
                if not adapter:
                    continue
                for path in files:
                    try:
                        size = os.path.getsize(path)
                    except OSError:
                        continue
                    off, carry = self._offsets.get(path, (0, b""))
                    if size < off:
                        removed += self._drop_file(path)
                        off, carry = 0, b""
                    if size == off and not carry:
                        continue
                    try:
                        with open(path, "rb") as fh:
                            fh.seek(off)
                            chunk = fh.read(size - off)
                    except OSError:
                        continue
                    data = carry + chunk
                    if b"\n" in data:
                        parts = data.split(b"\n")
                        carry = parts.pop()
                        lines = [p.decode("utf-8", "replace") for p in parts]
                    else:
                        lines, carry = [], data
                    start_line = self._line_counts.get(path, 0) + 1
                    state = self._states.get(path)
                    if state is None:
                        state = self._new_adapter_state(adapter, path)
                    try:
                        records, state = adapter.parse_lines(
                            path, lines, state, start_line=start_line)
                    except Exception:
                        self.last_error = traceback.format_exc()
                        continue
                    self._states[path] = state
                    self._line_counts[path] = start_line - 1 + len(lines)
                    fps = self._by_file.setdefault(path, set())
                    for rec in records:
                        if rec.fingerprint in self._records:
                            self._duplicates += 1
                            continue
                        self._records[rec.fingerprint] = rec
                        fps.add(rec.fingerprint)
                        new_records.append(rec)
                        added += 1
                    self._offsets[path] = (size, carry)
            # 文件清单中已消失的文件，下一轮不再读；保留记录避免误删历史。
            if new_records:
                store_db.insert_records(new_records, self.db_path)
            self.last_scan = time.time()
            self.last_added, self.last_removed = added, removed
            if added or removed:
                self.revision += 1
                self.last_error = None
            return {"added": added, "removed": removed}

    def reload(self):
        """合并外部库后调用：从本地库重建内存快照，不需要重启服务。"""
        with self._lock:
            self._records = {r.fingerprint: r
                             for r in store_db.load_records(self.db_path)}
            self._by_file = {}
            for r in self._records.values():
                self._by_file.setdefault(r.source_file, set()).add(r.fingerprint)
            self.revision += 1
            return len(self._records)

    def records(self):
        with self._lock:
            return list(self._records.values())

    def stats(self):
        with self._lock:
            out = {}
            for platform in self._files:
                rows = [r for r in self._records.values() if r.platform == platform]
                out[platform] = {
                    "files": len(self._files.get(platform, [])),
                    "records": len(rows),
                    "duplicates": self._duplicates,
                }
            return out

    # ---- 快照 -------------------------------------------------------------
    def snapshot(self, range_key="all", by="model", platform=None,
                 project=None, top=None, effective_only=False,
                 unit="token", recent_limit=8):
        conf = cfg.get()
        top = top or conf["top_n"]
        with self._lock:
            rows = list(self._records.values())
            revision = self.revision
            last_scan = self.last_scan
            last_added = self.last_added
            last_removed = self.last_removed
            last_error = self.last_error
            dup = self._duplicates
        # 非法筛选值（例如前端旧版本的 "undefined"、手工改 URL）一律回退为
        # 不过滤，避免把全部记录筛成 0 条、误显示空图表。
        valid_platforms = {r.platform for r in rows}
        valid_projects = {r.project for r in rows}
        if platform and platform != "all" and platform in valid_platforms:
            rows = [r for r in rows if r.platform == platform]
        if project and project != "all" and project in valid_projects:
            rows = [r for r in rows if r.project == project]
        # 热力图固定看全年，保留范围筛选前的行；平台/项目筛选仍然生效。
        year_rows = rows
        rows = aggregate.filter_range(rows, range_key)
        total = summarize(rows)
        if effective_only:
            total["cached_in"] = 0
        models = pricing.load()

        # 下钻维度：按项目/平台聚合时，每个柱附带其内部模型分布，供前端
        # 点击展开查看「该项目用了哪些模型、占比多少」。按模型聚合时无意义，
        # 不生成，保持 payload 精简。
        drill = by in ("project", "platform")
        key_to_rows = {}
        if drill:
            for r in rows:
                key_to_rows.setdefault(getattr(r, by), []).append(r)

        def model_children(subrows):
            by_model = {}
            for r in subrows:
                by_model.setdefault(r.model, []).append(r)
            items = []
            for model, mrows in by_model.items():
                ms = summarize(mrows)
                cached = 0 if effective_only else ms["cached_in"]
                total = ms["uncached_in"] + cached + ms["out"]
                if total <= 0:
                    continue
                cost = pricing.cost({
                    "key": model, "uncached_in": ms["uncached_in"],
                    "cached_in": cached, "out": ms["out"],
                    "logged_usd": ms["logged_usd"],
                }, models)
                items.append({
                    "key": model, "total": total,
                    "uncached_in": ms["uncached_in"], "cached_in": cached,
                    "out": ms["out"], "requests": ms["requests"],
                    "usd": cost, "credit": ms["credit"],
                })
            # 展开顺序跟随当前单位，与主柱保持一致。
            if unit == "usd":
                items.sort(key=lambda x: (x["usd"] if x["usd"] is not None
                                          else -1.0), reverse=True)
            else:
                items.sort(key=lambda x: x["total"], reverse=True)
            tok_sum = sum(i["total"] for i in items)
            usd_sum = sum(i["usd"] for i in items if i["usd"] is not None)
            for i in items:
                i["share_token"] = (i["total"] / tok_sum) if tok_sum else 0.0
                i["share_usd"] = ((i["usd"] / usd_sum)
                                  if (i["usd"] is not None and usd_sum) else 0.0)
            return items

        groups = aggregate.group(rows, by)
        if effective_only:
            for g in groups:
                g["cached_in"] = 0
                g["total"] = g["uncached_in"] + g["out"]
            groups = [g for g in groups if g["total"] > 0]
        # 聚合视图（项目/平台）的柱 key 不是模型名，不能用它查价目表：
        # 费用改为组内各模型费用之和，口径与顶部总费用一致（已定价部分求和）。
        children_cache = {}

        def children_of(key):
            if key not in children_cache:
                children_cache[key] = model_children(key_to_rows.get(key, []))
            return children_cache[key]

        def group_cost(g):
            if by == "model":
                return pricing.cost(g, models)
            vals = [c["usd"] for c in children_of(g["key"])
                    if c["usd"] is not None]
            return sum(vals) if vals else None

        # $ 单位时按费用降序；未定价项排到最后，不混进"其他"里冒充 0 元。
        def metric(g):
            if unit == "usd":
                c = group_cost(g)
                return c if c is not None else -1.0
            return g["total"]
        groups.sort(key=metric, reverse=True)
        head, tail = groups[:top], groups[top:]
        bars = []
        for g in head:
            bar = {
                "key": g["key"], "total": g["total"],
                "uncached_in": g["uncached_in"], "cached_in": g["cached_in"],
                "out": g["out"], "requests": g["requests"],
                "hit_rate": g["hit_rate"], "usd": group_cost(g),
                "credit": g.get("credit", 0.0),
                "logged_usd": g.get("logged_usd", 0.0),
            }
            if drill:
                bar["children"] = children_of(g["key"])
            bars.append(bar)
        if tail:
            merged = {
                "key": "其他（%d 项）" % len(tail),
                "total": sum(g["total"] for g in tail),
                "uncached_in": sum(g["uncached_in"] for g in tail),
                "cached_in": sum(g["cached_in"] for g in tail),
                "out": sum(g["out"] for g in tail),
                "requests": sum(g["requests"] for g in tail),
                "hit_rate": 0.0, "usd": None,
                "credit": sum(g.get("credit", 0.0) for g in tail),
                "logged_usd": sum(g.get("logged_usd", 0.0) for g in tail),
            }
            merged["hit_rate"] = (merged["cached_in"] /
                                  (merged["cached_in"] + merged["uncached_in"])
                                  if merged["cached_in"] + merged["uncached_in"] else 0.0)
            if drill:
                other_rows = []
                for g in tail:
                    other_rows.extend(key_to_rows.get(g["key"], []))
                kids = model_children(other_rows)
                merged["children"] = kids
                vals = [c["usd"] for c in kids if c["usd"] is not None]
                merged["usd"] = sum(vals) if vals else None
            else:
                costs = [pricing.cost(g, models) for g in tail]
                if costs and all(c is not None for c in costs):
                    merged["usd"] = sum(costs)
            bars.append(merged)

        # 每日趋势（最近 30 天，按模型堆叠，参照 Clinical 报告的 daily chart）
        by_day = {}
        for r in rows:
            d = by_day.setdefault(r.date, {"date": r.date, "total": 0,
                                           "uncached_in": 0, "cached_in": 0,
                                           "out": 0, "models": {}})
            d["uncached_in"] += r.uncached_in
            d["cached_in"] += 0 if effective_only else r.cached_in
            d["out"] += r.out
            d["total"] = d["uncached_in"] + d["cached_in"] + d["out"]
            d["models"][r.model] = d["models"].get(r.model, 0) + r.total
        daily = [by_day[k] for k in sorted(by_day)[-30:]]

        # 全年活动热力图：最近 12 个自然月按日汇总，空白日由前端补齐。
        today = time.strftime("%Y-%m-%d")
        act_start = activity_start(today)
        act_days = {}
        for r in year_rows:
            if r.date < act_start or r.date > today:
                continue
            d = act_days.setdefault(r.date, {
                "date": r.date, "total": 0, "uncached_in": 0, "cached_in": 0,
                "out": 0, "requests": 0, "records": 0})
            cached = 0 if effective_only else r.cached_in
            d["uncached_in"] += r.uncached_in
            d["cached_in"] += cached
            d["out"] += r.out
            d["total"] = d["uncached_in"] + d["cached_in"] + d["out"]
            d["requests"] += r.requests
            d["records"] += 1
        activity = {"start": act_start, "end": today,
                    "days": [act_days[k] for k in sorted(act_days)]}

        projects = sorted({r.project for r in self.records()})
        platforms = sorted({r.platform for r in self.records()})
        total_usd = 0.0
        unpriced_models = 0
        for r in rows:
            c = pricing.cost({
                "key": r.model, "uncached_in": r.uncached_in,
                "cached_in": 0 if effective_only else r.cached_in,
                "out": r.out, "logged_usd": r.logged_usd,
            }, models)
            if c is None:
                unpriced_models += 1
            else:
                total_usd += c

        # 实时请求消耗流：最新在上，口径对齐 token-ledger 的「时间/模型/token/金额」行。
        recent = []
        for r in sorted(rows, key=lambda x: (x.timestamp, x.line_no), reverse=True)[:recent_limit]:
            c = pricing.cost({
                "key": r.model, "uncached_in": r.uncached_in,
                "cached_in": r.cached_in, "out": r.out,
                "logged_usd": r.logged_usd,
            }, models)
            recent.append({
                "time": time.strftime("%H:%M:%S", time.localtime(r.timestamp)) if r.timestamp else "--:--:--",
                "platform": r.platform, "model": r.model, "project": r.project,
                "total": r.total, "uncached_in": r.uncached_in,
                "cached_in": r.cached_in, "out": r.out,
                "credit": r.credit, "usd": c,
                "source_file": r.source_file, "line_no": r.line_no,
            })

        return {
            "version": __version__,
            "db_path": os.path.basename(self.db_path),
            "revision": revision,
            "generated_at": time.strftime("%H:%M:%S", time.localtime(last_scan)),
            "last_scan": last_scan,
            "last_added": last_added,
            "last_removed": last_removed,
            "last_error": last_error,
            "interval": self.interval,
            "range": range_key, "by": by, "unit": unit,
            "effective_only": bool(effective_only),
            "platform_filter": platform or "all",
            "project_filter": project or "all",
            "total": total,
            "total_usd": total_usd,
            "unpriced_models": unpriced_models,
            "total_credit": total.get("credit", 0.0),
            "priced_models": len(models),
            "records": len(rows),
            "duplicates": dup,
            "bars": bars,
            "recent": recent,
            "daily": daily,
            "activity": activity,
            "projects": projects,
            "platforms": platforms,
            "sources": self.file_status(),
        }


class ScannerThread:
    """后台扫描线程：异常隔离，失败时记录但不中断。"""

    def __init__(self, store, interval=None):
        self.store = store
        self.interval = interval or store.interval
        self._stop = threading.Event()
        self._thread = None

    def start(self):
        if self._thread and self._thread.is_alive():
            return
        self._stop.clear()
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def _run(self):
        while not self._stop.is_set():
            try:
                self.store.scan()
            except Exception:
                self.store.last_error = traceback.format_exc()
            self._stop.wait(self.interval)

    def stop(self):
        self._stop.set()
