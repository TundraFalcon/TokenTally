# -*- coding: utf-8 -*-
"""归一化编排：发现 → 解析 → 去重。"""
from . import adapters, config as cfg, discover


ADAPTERS = {
    "Codex": adapters.codex,
    "WorkBuddy": adapters.workbuddy,
}


def collect(platforms=None, max_mb=None):
    """返回 (records, stats)。stats 记录各平台文件数与去重数。"""
    conf = cfg.get()
    max_mb = max_mb or conf["max_file_mb"]
    found = discover.discover(platforms)
    records = []
    stats = {}
    for name, files in found.items():
        adapter = ADAPTERS.get(name)
        if not adapter:
            continue
        raw = []
        for p in files:
            raw.extend(adapter.parse_file(p, max_mb))
        unique = {}
        dup = 0
        for r in raw:
            if r.fingerprint in unique:
                dup += 1
            else:
                unique[r.fingerprint] = r
        stats[name] = {"files": len(files), "records": len(unique), "duplicates": dup}
        records.extend(unique.values())
    return records, stats
