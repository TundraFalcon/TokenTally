# -*- coding: utf-8 -*-
"""费用计算：单价表外置，未知模型标为未定价。"""
import json
import os

from . import config as cfg


def load(path=None):
    p = path or cfg.resource("pricing.json")
    with open(p, encoding="utf-8") as f:
        data = json.load(f)
    return data.get("models", {})


def price_of(models, model):
    return models.get(model)


def cost(row, models):
    # 日志里若有网关回传的真实美元成本，优先采用；不用估算覆盖实测。
    logged = float(row.get("logged_usd") or 0)
    if logged:
        return logged
    p = price_of(models, row["key"] if "key" in row else row.get("model"))
    if not p:
        return None
    return (row["uncached_in"] / 1e6 * float(p.get("input", 0))
            + row["cached_in"] / 1e6 * float(p.get("cached_input", 0))
            + row["out"] / 1e6 * float(p.get("output", 0)))
