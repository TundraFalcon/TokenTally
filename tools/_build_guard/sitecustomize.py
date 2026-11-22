# -*- coding: utf-8 -*-
"""仅构建期生效：让 platform 的 WMI 查询快速失败。

本机 WMI 查询会无限等待，PyInstaller 的隔离子进程在导入
webview / PyInstaller.compat 时会调用 platform.system() / win32_ver()，
从而卡死构建。通过 PYTHONPATH 注入本文件，使主进程与所有子进程
在启动时都打上补丁；正常运行时不会加载。
"""
import platform
import sys

if sys.platform.startswith("win"):
    def _no_wmi(*args, **kwargs):
        raise OSError("WMI disabled during build")

    try:
        platform._wmi_query = _no_wmi
        platform.win32_ver = lambda *a, **k: ("10", "10.0.0", "", "")
    except Exception:
        pass
