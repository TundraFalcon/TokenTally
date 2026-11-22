# -*- coding: utf-8 -*-
"""配置加载：默认配置内嵌，exe 同目录可放 config.json 覆盖。"""
import json
import os

from . import paths

_CACHE = None


def get():
    global _CACHE
    if _CACHE is None:
        with open(paths.resource_path("config.json"), encoding="utf-8") as f:
            _CACHE = json.load(f)
    return _CACHE


def root():
    """可写根目录：源码为项目根，exe 为 exe 所在目录。"""
    return paths.APP_DIR


def path(name):
    return paths.app_path(name)


def resource(name):
    return paths.resource_path(name)
