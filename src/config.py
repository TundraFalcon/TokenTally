# -*- coding: utf-8 -*-
"""配置加载。"""
import json
import os

_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
_CACHE = None


def get():
    global _CACHE
    if _CACHE is None:
        with open(os.path.join(_ROOT, "config.json"), encoding="utf-8") as f:
            _CACHE = json.load(f)
    return _CACHE


def root():
    return _ROOT


def path(name):
    return os.path.join(_ROOT, name)
