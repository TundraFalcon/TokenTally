# -*- coding: utf-8 -*-
"""Codex 适配器：解析 ~/.codex/sessions/**/rollout-*.jsonl。

parse_file 供全量扫描使用；parse_lines 供实时增量扫描使用。
两者共用同一套行解析逻辑，确保全量与增量口径一致。
"""
import datetime
import hashlib
import json
import os
import time

from ..models import UsageRecord
from ..project import from_cwd

PLATFORM = "Codex"


def _epoch(ts):
    if not ts:
        return 0.0
    try:
        dt = datetime.datetime.fromisoformat(str(ts).replace("Z", "+00:00"))
        return dt.timestamp()
    except Exception:
        return 0.0


def _local_date(ts):
    if not ts:
        return None
    try:
        return time.strftime("%Y-%m-%d", time.localtime(_epoch(ts))) if _epoch(ts) else str(ts)[:10] or None
    except Exception:
        return str(ts)[:10] or None


def new_state():
    """增量扫描需要跨批保留的会话上下文。"""
    return {
        "turn_model": {},
        "turn_project": {},
        "last_model": None,
        "last_project": None,
    }


def parse_lines(path, lines, state=None, start_line=1):
    """解析一批行，返回 (records, state)。

    lines 为可迭代的字符串（不含换行亦可）；start_line 是首批行号，
    增量扫描据此生成稳定 fingerprint。
    """
    st = state if state is not None else new_state()
    records = []
    line_no = start_line - 1
    for line in lines:
        line_no += 1
        if "turn_context" not in line and "token_usage_record" not in line:
            continue
        try:
            o = json.loads(line)
        except Exception:
            continue
        t = o.get("type")
        pl = o.get("payload") or {}
        if t == "turn_context":
            tid = pl.get("turn_id")
            m = pl.get("model")
            if m:
                st["last_model"] = m
                if tid:
                    st["turn_model"][tid] = m
            cwd = pl.get("cwd")
            if cwd:
                st["last_project"] = from_cwd(cwd)
                if tid:
                    st["turn_project"][tid] = st["last_project"]
        elif t == "token_usage_record":
            u = pl.get("usage") or {}
            tid = pl.get("turn_id")
            model = st["turn_model"].get(tid) or st["last_model"] or "unknown"
            project = st["turn_project"].get(tid) or st["last_project"] or "未归类"
            d = _local_date(o.get("timestamp"))
            if not d:
                continue
            inp = int(u.get("input_tokens") or 0)
            cached = int(u.get("cached_input_tokens") or 0)
            out = int(u.get("output_tokens") or 0)
            if not (inp or cached or out):
                continue
            uncached = max(inp - cached, 0)
            fp = hashlib.sha1(
                ("%s|%s|%s|%s|%s|%s|%s|%s|%s" % (
                    PLATFORM, os.path.abspath(path), line_no, d, model,
                    project, uncached, cached, out)).encode("utf-8")
            ).hexdigest()
            records.append(UsageRecord(
                date=d, platform=PLATFORM, model=model, project=project,
                requests=1, uncached_in=uncached, cached_in=cached, out=out,
                source_file=os.path.abspath(path), line_no=line_no, fingerprint=fp,
                timestamp=_epoch(o.get("timestamp")),
            ))
    return records, st


def parse_file(path, max_mb=200):
    """产出 UsageRecord 列表。整文件只做只读打开。"""
    if os.path.getsize(path) > max_mb * 1024 * 1024:
        return []
    with open(path, encoding="utf-8", errors="replace") as f:
        records, _ = parse_lines(path, f)
    return records
