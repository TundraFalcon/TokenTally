# -*- coding: utf-8 -*-
"""打包自检：验证内嵌模板、价目、扫描链路与本地库在 exe 内可用。

只写临时库，不触碰用户数据；结果写入临时 JSON，供构建脚本读取。
"""
import json
import os
import tempfile

from . import pricing, server, store_db
from .live import LiveStore
from .version import __version__


def run():
    result = {"version": __version__, "ok": False, "checks": {}}
    tmp = tempfile.mkdtemp(prefix="tokentally-selftest-")
    db = os.path.join(tmp, "selftest.jsonl")
    try:
        html = server.load_html()
        result["checks"]["html"] = {
            "bytes": len(html),
            "has_compact": "compactWin" in html,
            "has_tabs": "compactTabs" in html,
            "no_external": "http://" not in html and "https://" not in html,
        }
        models = pricing.load()
        result["checks"]["pricing"] = {"models": len(models)}
        store = LiveStore(max_mb=5, db_path=db)
        scan = store.scan()
        snap = store.snapshot(range_key="all", by="model", top=5)
        result["checks"]["scan"] = {
            "added": scan.get("added", 0),
            "records": len(store.records()),
            "total": snap["total"]["total"],
            "bars": len(snap["bars"]),
            "error": snap.get("last_error"),
        }
        result["checks"]["db"] = {
            "path": db,
            "rows": store_db.row_count(db),
            "bytes": os.path.getsize(db) if os.path.exists(db) else 0,
        }
        result["ok"] = (result["checks"]["html"]["has_compact"]
                        and result["checks"]["html"]["no_external"]
                        and result["checks"]["scan"]["records"] > 0
                        and result["checks"]["db"]["rows"] > 0)
    except Exception as e:
        result["error"] = "%s: %s" % (type(e).__name__, e)
    finally:
        for suffix in ("", ".tmp"):
            p = db + suffix
            if os.path.exists(p):
                try:
                    os.remove(p)
                except OSError:
                    pass
        try:
            os.rmdir(tmp)
        except OSError:
            pass

    out = os.environ.get("TOKENTALLY_SELFTEST_OUT") or \
        os.path.join(tempfile.gettempdir(), "tokentally-selftest.json")
    with open(out, "w", encoding="utf-8") as fh:
        json.dump(result, fh, ensure_ascii=False, indent=2)
    return 0 if result["ok"] else 1
