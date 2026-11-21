# -*- coding: utf-8 -*-
"""本地聚合库：单文件 JSONL，便于备份、转移与合并。

只存归一化后的消费记录，不存原始日志副本。去重键为 fingerprint，
合并两台电脑的数据时按该键跳过重复，天然幂等。

为什么不是 SQLite：实测本机 H: 盘在关闭连接后重开 SQLite 会报
"attempt to write a readonly database"（DELETE/MEMORY/WAL/OFF 均失败），
因此改用纯文本的追加式 JSONL，跨盘符更可靠，也能直接查看。
"""
import json
import os
import threading
import time

from . import config as cfg
from .models import UsageRecord

SCHEMA_VERSION = "1"
DEFAULT_DB = "tokentally.jsonl"
META_KEY = "_meta"
_LOCK = threading.RLock()


def db_path(path=None):
    if path:
        return path
    conf = cfg.get()
    return cfg.path(conf.get("local_store", conf.get("database", DEFAULT_DB)))


def _ensure_parent(path):
    parent = os.path.dirname(os.path.abspath(path))
    if parent and not os.path.isdir(parent):
        os.makedirs(parent, exist_ok=True)


def _write_rows(path, rows):
    """原子落盘：新建临时文件 → 移除旧文件 → 替换。

    某些网络盘/挂载盘不允许重开已有文件写入，但允许新建与 rename；
    这种方式在普通磁盘上也同样安全，避免半写文件。
    """
    _ensure_parent(path)
    # 临时名必须唯一：某些挂载盘不允许重开已有文件写入，固定名会导致二次启动失败。
    tmp = "%s.tmp.%d.%d" % (path, os.getpid(), int(time.time() * 1000))
    try:
        with open(tmp, "w", encoding="utf-8", newline="\n") as fh:
            meta = {META_KEY: {"schema_version": SCHEMA_VERSION}}
            fh.write(json.dumps(meta, ensure_ascii=False) + "\n")
            for d in rows:
                fh.write(json.dumps(d, ensure_ascii=False) + "\n")
        if os.path.exists(path):
            os.remove(path)
        os.replace(tmp, path)
    finally:
        if os.path.exists(tmp):
            try:
                os.remove(tmp)
            except OSError:
                pass


def ensure(path=None):
    p = db_path(path)
    with _LOCK:
        if not os.path.exists(p) or os.path.getsize(p) == 0:
            _write_rows(p, [])
    return p


def _iter_rows(path, readonly=True):
    if not os.path.exists(path):
        return
    with open(path, encoding="utf-8", errors="replace") as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                o = json.loads(line)
            except Exception:
                continue
            if isinstance(o, dict) and META_KEY in o:
                continue
            yield o


def _to_dict(r):
    return {
        "fingerprint": r.fingerprint, "date": r.date,
        "timestamp": float(r.timestamp or 0), "platform": r.platform,
        "model": r.model, "project": r.project, "requests": int(r.requests),
        "uncached_in": int(r.uncached_in), "cached_in": int(r.cached_in),
        "out": int(r.out), "credit": float(getattr(r, "credit", 0.0)),
        "logged_usd": float(getattr(r, "logged_usd", 0.0)),
        "source_file": r.source_file, "line_no": int(r.line_no),
    }


def _to_record(d):
    return UsageRecord(
        date=d.get("date", ""), platform=d.get("platform", ""),
        model=d.get("model", ""), project=d.get("project", "未归类"),
        requests=int(d.get("requests") or 0),
        uncached_in=int(d.get("uncached_in") or 0),
        cached_in=int(d.get("cached_in") or 0),
        out=int(d.get("out") or 0),
        source_file=d.get("source_file", ""), line_no=int(d.get("line_no") or 0),
        fingerprint=d.get("fingerprint", ""),
        timestamp=float(d.get("timestamp") or 0),
        credit=float(d.get("credit") or 0),
        logged_usd=float(d.get("logged_usd") or 0),
    )


def insert_records(records, path=None):
    p = ensure(path)
    records = list(records)
    if not records:
        return 0
    with _LOCK:
        rows = list(_iter_rows(p))
        existing = {d.get("fingerprint") for d in rows}
        fresh = [r for r in records if r.fingerprint not in existing]
        if not fresh:
            return 0
        rows.extend(_to_dict(r) for r in fresh)
        _write_rows(p, rows)
        return len(fresh)


def delete_fingerprints(fingerprints, path=None):
    p = ensure(path)
    fps = set(fingerprints)
    if not fps:
        return 0
    with _LOCK:
        rows = [d for d in _iter_rows(p) if d.get("fingerprint") not in fps]
        _rewrite(p, rows)
        return len(fps)


def _rewrite(path, rows):
    _write_rows(path, rows)


def load_records(path=None):
    p = ensure(path)
    with _LOCK:
        return [_to_record(d) for d in _iter_rows(p)]


def row_count(path=None):
    p = ensure(path)
    with _LOCK:
        return sum(1 for _ in _iter_rows(p))


def summary(path=None):
    p = ensure(path)
    with _LOCK:
        rows = list(_iter_rows(p))
    if not rows:
        return {"records": 0, "models": 0, "projects": 0, "first_date": None,
                "last_date": None, "tokens": 0, "credit": 0.0, "logged_usd": 0.0}
    dates = sorted(d.get("date", "") for d in rows if d.get("date"))
    return {
        "records": len(rows),
        "models": len({d.get("model") for d in rows}),
        "projects": len({d.get("project") for d in rows}),
        "first_date": dates[0] if dates else None,
        "last_date": dates[-1] if dates else None,
        "tokens": sum(int(d.get("uncached_in") or 0) + int(d.get("cached_in") or 0)
                      + int(d.get("out") or 0) for d in rows),
        "credit": sum(float(d.get("credit") or 0) for d in rows),
        "logged_usd": sum(float(d.get("logged_usd") or 0) for d in rows),
    }


def merge(source_path, target_path=None):
    """把另一份本地库合并进当前库；按 fingerprint 去重，返回统计。"""
    source = os.path.abspath(os.path.expanduser(source_path))
    target = db_path(target_path)
    if source == os.path.abspath(target):
        raise ValueError("源库和目标库是同一个文件")
    if not os.path.isfile(source):
        raise FileNotFoundError(source)
    with open(source, encoding="utf-8", errors="replace") as fh:
        head = fh.read(16)
    if head.startswith("SQLite format 3"):
        raise ValueError("源库是旧版 SQLite 格式，本版本已改用 JSONL；请导出后重新导入")
    rows = list(_iter_rows(source))
    if not rows:
        raise ValueError("源库没有可合并的记录")
    target = ensure(target)
    with _LOCK:
        current = list(_iter_rows(target))
        existing = {d.get("fingerprint") for d in current}
        fresh = [d for d in rows if d.get("fingerprint") not in existing]
        if fresh:
            current.extend(fresh)
            _write_rows(target, current)
    return {"source": source, "target": target, "source_records": len(rows),
            "added": len(fresh), "skipped": len(rows) - len(fresh)}
