# -*- coding: utf-8 -*-
"""WorkBuddy 适配器：解析 ~/.workbuddy/projects/**/*.jsonl。

parse_file 供全量扫描使用；parse_lines 供实时增量扫描使用。
两者共用同一套行解析逻辑，确保全量与增量口径一致。
"""
import hashlib
import json
import os
import time

from ..models import UsageRecord
from ..project import from_workbuddy_dir

PLATFORM = "WorkBuddy"


def new_state(path):
    """增量扫描需要跨批保留的会话上下文。"""
    return {
        "seen": set(),
        "project": from_workbuddy_dir(os.path.basename(os.path.dirname(path))),
    }


def parse_lines(path, lines, state=None, start_line=1):
    st = state if state is not None else new_state(path)
    records = []
    seen = st["seen"]
    project = st["project"]
    line_no = start_line - 1
    for line in lines:
        line_no += 1
        if '"usage"' not in line or '"model"' not in line:
            continue
        try:
            o = json.loads(line)
        except Exception:
            continue
        pd = o.get("providerData") or {}
        u, m = pd.get("usage"), pd.get("model")
        if not isinstance(u, dict) or not m:
            continue
        key = (o.get("id"), m, u.get("totalTokens"))
        if key in seen:
            continue
        seen.add(key)
        ts = o.get("timestamp") or 0
        try:
            ts_sec = float(ts) / 1000
            d = time.strftime("%Y-%m-%d", time.localtime(ts_sec))
        except Exception:
            continue
        # rawUsage 里有官方实扣积分；opencode 网关若回传 list_cost，则是真实美元成本。
        ru = pd.get("rawUsage") or {}
        try:
            credit = float(ru.get("credit") or 0)
        except (TypeError, ValueError):
            credit = 0.0
        oc = ru.get("opencode") or {}
        try:
            logged_usd = float(oc.get("list_cost") or 0) if isinstance(oc, dict) else 0.0
        except (TypeError, ValueError):
            logged_usd = 0.0
        inp = int(u.get("inputTokens") or u.get("input_tokens") or 0)
        out = int(u.get("outputTokens") or u.get("output_tokens") or 0)
        cached = 0
        det = u.get("inputTokensDetails") or []
        if isinstance(det, list) and det and isinstance(det[0], dict):
            cached = int(det[0].get("cached_tokens") or 0)
        uncached = max(inp - cached, 0)
        fp = hashlib.sha1(
            ("%s|%s|%s|%s|%s|%s|%s|%s" % (
                PLATFORM, os.path.abspath(path), line_no, d, m,
                uncached, cached, out)).encode("utf-8")
        ).hexdigest()
        records.append(UsageRecord(
            date=d, platform=PLATFORM, model=m, project=project,
            requests=1, uncached_in=uncached, cached_in=cached, out=out,
            source_file=os.path.abspath(path), line_no=line_no, fingerprint=fp,
            timestamp=ts_sec, credit=credit, logged_usd=logged_usd,
        ))
    return records, st


def parse_file(path, max_mb=200):
    if os.path.getsize(path) > max_mb * 1024 * 1024:
        return []
    with open(path, encoding="utf-8", errors="replace") as f:
        records, _ = parse_lines(path, f)
    return records
