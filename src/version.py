# -*- coding: utf-8 -*-
"""TokenTally 版本号唯一来源。"""
__version__ = "0.3.0"

VERSION_HISTORY = [
    ("0.3.0", "2026-11-21", "实时 WebUI 草稿：增量字节扫描、2 秒刷新与心跳、revision 变化重绘、Clinical 视觉横向降序柱状图、平台/项目筛选与实时 API"),
    ("0.2.0", "2026-11-21", "搭建数据链路草稿：平台自动发现、Codex/WorkBuddy 适配器、统一记录与去重、项目分类、按天周月全部聚合、费用计算与 CLI 文本柱状图"),
    ("0.1.0", "2026-11-21", "初始化 Git 仓库与设计文档，纳入现有原型与 DevShield 规范底稿"),
]


def changelog_text():
    lines = []
    for v, d, s in VERSION_HISTORY:
        lines.append("## v%s (%s)" % (v, d))
        lines.append("- " + s)
        lines.append("")
    return "\n".join(lines)
