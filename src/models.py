# -*- coding: utf-8 -*-
"""统一数据模型。"""
from dataclasses import dataclass


@dataclass
class UsageRecord:
    date: str
    platform: str
    model: str
    project: str
    requests: int
    uncached_in: int
    cached_in: int
    out: int
    source_file: str
    line_no: int
    fingerprint: str

    @property
    def total(self):
        return self.uncached_in + self.cached_in + self.out


def summarize(records):
    u = sum(r.uncached_in for r in records)
    c = sum(r.cached_in for r in records)
    o = sum(r.out for r in records)
    return {
        "requests": sum(r.requests for r in records),
        "uncached_in": u,
        "cached_in": c,
        "out": o,
        "total": u + c + o,
        "hit_rate": (c / (c + u)) if (c + u) else 0.0,
    }
