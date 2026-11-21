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

from . import adapters, aggregate, config as cfg, discover, pricing
from .models import summarize
from .version import __version__

ADAPTERS = {
    "Codex": adapters.codex,
    "WorkBuddy": adapters.workbuddy,
}

FILE_LIST_TTL = 30.0


class LiveStore:
    """增量扫描器；线程安全，供后台线程与 HTTP 线程共用。"""

    def __init__(self, platforms=None, max_mb=None, interval=None):
        conf = cfg.get()
        self.platforms = platforms or conf["platforms"]
        self.max_mb = max_mb or conf["max_file_mb"]
        self.interval = interval or conf.get("refresh_seconds", 3)
        self._lock = threading.RLock()
        self._files = {}
        self._files_at = 0.0
        self._offsets = {}        # path -> (byte offset, carry bytes)
        self._line_counts = {}    # path -> 已完整解析的行数
        self._states = {}         # path -> 适配器跨批状态
        self._by_file = {}        # path -> {fingerprint}
        self._records = {}        # fingerprint -> UsageRecord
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
        removed = 0
        for fp in self._by_file.pop(path, ()):
            if fp in self._records:
                del self._records[fp]
                removed += 1
        self._offsets.pop(path, None)
        self._line_counts.pop(path, None)
        self._states.pop(path, None)
        return removed

    def scan(self):
        """执行一次增量扫描，返回 {'added':n,'removed':n}。"""
        with self._lock:
            self._ensure_files()
            added = removed = 0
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
                        added += 1
                    self._offsets[path] = (size, carry)
            # 文件清单中已消失的文件，下一轮不再读；保留记录避免误删历史。
            self.last_scan = time.time()
            self.last_added, self.last_removed = added, removed
            if added or removed:
                self.revision += 1
                self.last_error = None
            return {"added": added, "removed": removed}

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
                 project=None, top=None, effective_only=False):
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
        if platform and platform != "all":
            rows = [r for r in rows if r.platform == platform]
        if project and project != "all":
            rows = [r for r in rows if r.project == project]
        rows = aggregate.filter_range(rows, range_key)
        total = summarize(rows)
        if effective_only:
            total["cached_in"] = 0
        models = pricing.load()

        groups = aggregate.group(rows, by)
        if effective_only:
            for g in groups:
                g["cached_in"] = 0
                g["total"] = g["uncached_in"] + g["out"]
            groups = [g for g in groups if g["total"] > 0]
            groups.sort(key=lambda x: x["total"], reverse=True)
        head, tail = groups[:top], groups[top:]
        bars = []
        for g in head:
            cost = pricing.cost(g, models)
            bars.append({
                "key": g["key"], "total": g["total"],
                "uncached_in": g["uncached_in"], "cached_in": g["cached_in"],
                "out": g["out"], "requests": g["requests"],
                "hit_rate": g["hit_rate"], "usd": cost,
            })
        if tail:
            merged = {
                "key": "其他（%d 项）" % len(tail),
                "total": sum(g["total"] for g in tail),
                "uncached_in": sum(g["uncached_in"] for g in tail),
                "cached_in": sum(g["cached_in"] for g in tail),
                "out": sum(g["out"] for g in tail),
                "requests": sum(g["requests"] for g in tail),
                "hit_rate": 0.0, "usd": None,
            }
            merged["hit_rate"] = (merged["cached_in"] /
                                  (merged["cached_in"] + merged["uncached_in"])
                                  if merged["cached_in"] + merged["uncached_in"] else 0.0)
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

        projects = sorted({r.project for r in self.records()})
        platforms = sorted({r.platform for r in self.records()})
        total_usd = None
        if not effective_only:
            costs = []
            for r in rows:
                c = pricing.cost({"key": r.model, "uncached_in": r.uncached_in,
                                  "cached_in": r.cached_in, "out": r.out}, models)
                if c is None:
                    total_usd = None
                    break
                costs.append(c)
            else:
                total_usd = sum(costs)

        return {
            "version": __version__,
            "revision": revision,
            "generated_at": time.strftime("%H:%M:%S", time.localtime(last_scan)),
            "last_scan": last_scan,
            "last_added": last_added,
            "last_removed": last_removed,
            "last_error": last_error,
            "interval": self.interval,
            "range": range_key, "by": by,
            "effective_only": bool(effective_only),
            "platform_filter": platform or "all",
            "project_filter": project or "all",
            "total": total,
            "total_usd": total_usd,
            "priced_models": len(models),
            "records": len(rows),
            "duplicates": dup,
            "bars": bars,
            "daily": daily,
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
