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
    timestamp: float = 0.0     # epoch 秒；用于实时请求流排序
    credit: float = 0.0        # WorkBuddy rawUsage.credit 实扣积分
    logged_usd: float = 0.0    # 日志里若带真实美元成本则优先采用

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
        "credit": sum(getattr(r, "credit", 0.0) for r in records),
        "logged_usd": sum(getattr(r, "logged_usd", 0.0) for r in records),
    }
