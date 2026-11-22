# -*- coding: utf-8 -*-
"""运行期路径：区分「可写目录」与「打包资源目录」。

- 源码运行：两者都是项目根目录。
- 单文件 exe：可写目录是 exe 所在目录（本地库、可选配置），
  资源目录是 PyInstaller 解包出的临时目录（内嵌模板与默认配置）。
"""
import os
import sys

FROZEN = bool(getattr(sys, "frozen", False))
APP_DIR = os.path.dirname(os.path.abspath(sys.executable)) if FROZEN else \
    os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RESOURCE_DIR = getattr(sys, "_MEIPASS", APP_DIR)


def app_path(name):
    """可写路径：始终落在 exe / 项目根目录。"""
    return os.path.join(APP_DIR, name)


def resource_path(name):
    """只读资源：优先使用 exe 同目录的外部覆盖文件，其次用内嵌资源。"""
    external = os.path.join(APP_DIR, name)
    if os.path.exists(external):
        return external
    return os.path.join(RESOURCE_DIR, name)
