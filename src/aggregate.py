# -*- coding: utf-8 -*-
"""时间范围过滤与分组聚合。"""
import datetime

from .models import summarize


def range_start(range_key, today=None):
    today = today or datetime.date.today()
    if range_key == "day":
        return today
    if range_key == "week":
        return today - datetime.timedelta(days=today.weekday())
    if range_key == "month":
        return today.replace(day=1)
    return None


def filter_range(records, range_key, today=None):
    start = range_start(range_key, today)
    if not start:
        return list(records)
    s = start.isoformat()
    return [r for r in records if r.date >= s]


def group(records, field):
    buckets = {}
    for r in records:
        key = getattr(r, field)
        buckets.setdefault(key, []).append(r)
    out = []
    for key, rows in buckets.items():
        s = summarize(rows)
        if s["total"] == 0:
            continue
        out.append({"key": key, **s})
    out.sort(key=lambda x: x["total"], reverse=True)
    return out
