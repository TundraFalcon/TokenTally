# -*- coding: utf-8 -*-
"""Codex 适配器：解析 ~/.codex/sessions/**/rollout-*.jsonl。"""
import datetime
import hashlib
import json
import time

from ..models import UsageRecord
from ..project import from_cwd

PLATFORM = "Codex"


def _local_date(ts):
    if not ts:
        return None
    try:
        dt = datetime.datetime.fromisoformat(str(ts).replace("Z", "+00:00"))
        return time.strftime("%Y-%m-%d", time.localtime(dt.timestamp()))
    except Exception:
        return str(ts)[:10] or None


def parse_file(path, max_mb=200):
    """产出 UsageRecord 列表。整文件只做只读打开。"""
    import os
    if os.path.getsize(path) > max_mb * 1024 * 1024:
        return []
    records = []
    turn_model = {}
    turn_project = {}
    last_model = None
    last_project = None
    with open(path, encoding="utf-8", errors="replace") as f:
        for line_no, line in enumerate(f, 1):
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
                    last_model = m
                    if tid:
                        turn_model[tid] = m
                cwd = pl.get("cwd")
                if cwd:
                    last_project = from_cwd(cwd)
                    if tid:
                        turn_project[tid] = last_project
            elif t == "token_usage_record":
                u = pl.get("usage") or {}
                tid = pl.get("turn_id")
                model = turn_model.get(tid) or last_model or "unknown"
                project = turn_project.get(tid) or last_project or "未归类"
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
                ))
    return records
