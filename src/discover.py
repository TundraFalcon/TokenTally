# -*- coding: utf-8 -*-
"""平台自动发现：按配置探测本机已存在的日志目录。"""
import glob
import os

from . import config as cfg


def discover(platforms=None):
    """返回 {平台: [文件路径]}。只列出实际存在文件的平台。"""
    platforms = platforms or cfg.get()["platforms"]
    result = {}
    for name, spec in platforms.items():
        if not spec.get("enabled", True):
            continue
        root = os.path.expanduser(spec["root"])
        pattern = os.path.join(root, "**", spec["pattern"])
        files = [p for p in glob.glob(pattern, recursive=True) if os.path.isfile(p)]
        if files:
            result[name] = sorted(files)
    return result


def status_lines(found, all_platforms=None):
    """返回面向人的探测状态。"""
    all_platforms = all_platforms or cfg.get()["platforms"]
    lines = []
    for name in all_platforms:
        n = len(found.get(name, []))
        lines.append((name, n))
    return lines
