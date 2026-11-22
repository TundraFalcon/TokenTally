# -*- coding: utf-8 -*-
"""界面偏好持久化：半透明度、界面密度、精简窗位置。

pywebview 默认 private_mode 会清空 localStorage，因此偏好落盘为 JSON；
优先写 exe/项目根目录，不可写时回退到 %LOCALAPPDATA%\\TokenTally。
"""
import json
import os
import tempfile

from . import paths

DEFAULTS = {
    "alpha": 0.88,      # 精简窗不透明度：0.55–1.0
    "density": "compact",  # compact / cozy
    "compact": False,   # 上次退出时的窗口模式：True=以精简窗启动
    "pos": None,        # 精简窗位置（逻辑像素）
}


def _candidates():
    yield paths.app_path("settings.json")
    base = os.environ.get("LOCALAPPDATA") or tempfile.gettempdir()
    yield os.path.join(base, "TokenTally", "settings.json")


def sanitize(raw):
    out = dict(DEFAULTS)
    if not isinstance(raw, dict):
        return out
    try:
        alpha = float(raw.get("alpha", out["alpha"]))
    except (TypeError, ValueError):
        alpha = out["alpha"]
    # 与界面滑块一致：低于 0.55 桌面内容会盖过文字，夹到可读区间
    out["alpha"] = round(min(1.0, max(0.55, alpha)), 2)
    density = raw.get("density")
    out["density"] = density if density in ("compact", "cozy") else "compact"
    out["compact"] = bool(raw.get("compact"))
    pos = raw.get("pos")
    if isinstance(pos, dict):
        try:
            out["pos"] = {"x": int(pos["x"]), "y": int(pos["y"])}
        except (KeyError, TypeError, ValueError):
            out["pos"] = None
    return out


def load():
    for path in _candidates():
        if os.path.isfile(path):
            try:
                with open(path, encoding="utf-8") as fh:
                    return sanitize(json.load(fh))
            except Exception:
                break
    return dict(DEFAULTS)


def save(data):
    """合并写入：只覆盖传入的键，返回实际落盘路径。"""
    merged = load()
    if isinstance(data, dict):
        merged.update(data)
    clean = sanitize(merged)
    last = None
    for path in _candidates():
        try:
            folder = os.path.dirname(path)
            if folder:
                os.makedirs(folder, exist_ok=True)
            with open(path, "w", encoding="utf-8") as fh:
                json.dump(clean, fh, ensure_ascii=False, indent=2)
            return path
        except Exception as e:  # exe 放在只读目录时继续尝试下一个位置
            last = e
    raise RuntimeError("设置无法保存：%s" % last)
