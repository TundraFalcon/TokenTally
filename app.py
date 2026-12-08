# -*- coding: utf-8 -*-
"""TokenTally 兼容入口。

桌面窗口与单文件发行版由 Rust 版 `tokentally.exe`（`native/`）承担；本入口只
保留命令行能力，无参数时退化为浏览器面板。
"""
import os
import sys

from src.version import __version__


def _notify(title, text):
    """命令行优先打印；只有 stdout 写不出去时才退回系统消息框。"""
    try:
        print("%s\n%s" % (title, text))
        return
    except Exception:
        pass
    try:
        import ctypes
        ctypes.windll.user32.MessageBoxW(None, text, title, 0x40)
    except Exception:
        pass


def _merge(source):
    from src import store_db
    try:
        result = store_db.merge(source)
    except Exception as e:
        _notify("TokenTally 合并失败", "%s\n\n%s" % (source, e))
        return 1
    text = ("已合并：%s\n新增 %d 条，跳过重复 %d 条\n目标库：%s"
            % (os.path.basename(result["source"]), result["added"],
               result["skipped"], result["target"]))
    _notify("TokenTally 合并完成", text)
    return 0


def _dbinfo():
    from src import store_db
    try:
        s = store_db.summary()
        path = store_db.db_path()
    except Exception as e:
        _notify("TokenTally 读取本地库失败", str(e))
        return 1
    text = ("本地库：%s\n记录 %s 条 · 模型 %s · 项目 %s\n日期 %s ~ %s\nToken %s · 积分 %.2f"
            % (path, s["records"], s["models"], s["projects"], s["first_date"],
               s["last_date"], format(s["tokens"], ","), s["credit"]))
    _notify("TokenTally 本地库", text)
    return 0


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    if "--selftest" in args:
        from src.selftest import run
        return run()
    if "--version" in args:
        print("TokenTally v%s" % __version__)
        return 0
    if "--dbinfo" in args:
        return _dbinfo()
    if "--merge" in args:
        try:
            source = args[args.index("--merge") + 1]
        except IndexError:
            _notify("TokenTally", "用法：TokenTally.exe --merge <另一台电脑的 tokentally.jsonl>")
            return 2
        return _merge(source)
    # 把 .jsonl 直接拖到 exe 图标上时，等同于 --merge
    if len(args) == 1 and args[0].lower().endswith(".jsonl"):
        return _merge(args[0])

    port = 0
    if "--port" in args:
        try:
            port = int(args[args.index("--port") + 1])
        except (IndexError, ValueError):
            port = 0
    # 桌面窗口由 Rust 版 tokentally.exe 承担，Python 兼容版退化为浏览器面板。
    from src.server import run_web
    return run_web(port=port)


def _write_crash(exc):
    import traceback
    text = "TokenTally v%s 启动失败\n%s\n%s" % (
        __version__, "".join(traceback.format_exception(type(exc), exc, exc.__traceback__)),
        sys.executable)
    targets = []
    if getattr(sys, "frozen", False):
        targets.append(os.path.join(os.path.dirname(sys.executable), "tokentally-crash.log"))
    import tempfile
    targets.append(os.path.join(tempfile.gettempdir(), "tokentally-crash.log"))
    for path in targets:
        try:
            with open(path, "w", encoding="utf-8") as fh:
                fh.write(text)
            return path
        except Exception:
            continue
    return None


if __name__ == "__main__":
    try:
        code = main()
    except SystemExit:
        raise
    except BaseException as e:
        path = _write_crash(e)
        if path is None:
            raise
        code = 1
    sys.exit(code)
