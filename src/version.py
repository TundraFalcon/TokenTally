# -*- coding: utf-8 -*-
"""TokenTally 版本号唯一来源。"""
__version__ = "0.4.1"

VERSION_HISTORY = [
    ("0.4.1", "2026-11-21", "新增精简浮窗模式：隐藏主页面，仅显示横向柱状图；毛玻璃半透明窗体、不透明柱体、可拖动并记忆位置"),
    ("0.4.0", "2026-11-21", "新增 $ 单位切换、实时请求消耗流、可转移单文件本地库 tokentally.jsonl、幂等数据合并与使用迁移说明"),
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
