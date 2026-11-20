# -*- coding: utf-8 -*-
"""项目分类：从日志路径元数据提取项目名。"""
import ntpath
import re

UNCLASSIFIED = "未归类"
_TAIL_TIMESTAMP = re.compile(r"-\d{4}-\d{2}-\d{2}-\d{2}-\d{2}-\d{2}$")


def _last_component(path):
    if not path:
        return ""
    return ntpath.basename(str(path).replace("/", "\\")) or ""


def from_cwd(cwd):
    """Codex: 取 turn_context.payload.cwd 的末级目录名。"""
    name = _last_component(cwd)
    return name if name else UNCLASSIFIED


def from_workbuddy_dir(dirname):
    """WorkBuddy: 目录名形如 h-token totaly / c-Users-hp-X-Claw。"""
    if not dirname:
        return UNCLASSIFIED
    s = str(dirname)
    for prefix in ("h-", "c-", "d-", "e-", "f-"):
        if s.startswith(prefix):
            rest = s[2:]
            break
    else:
        rest = s
    if not rest:
        return UNCLASSIFIED
    # 时间戳型目录 c-Users-hp-WorkBuddy-2026-11-03-23-12-04 剥掉末尾时间戳
    rest = _TAIL_TIMESTAMP.sub("", rest)
    if not rest:
        return UNCLASSIFIED
    # "Users-hp-WorkBuddy-Claw" 这类取最后一段；"token totaly" 含空格保留整串
    parts = rest.split("-")
    if len(parts) > 1 and " " not in rest:
        return parts[-1] or UNCLASSIFIED
    return rest
