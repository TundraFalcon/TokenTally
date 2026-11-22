# -*- coding: utf-8 -*-
"""构建 Windows 单文件 exe（PyInstaller onefile + pywebview）。

用法：
    python tools/build_exe.py                # 只构建
    python tools/build_exe.py --selftest     # 构建后运行 exe 自检
"""
import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile

# 本机 WMI 查询会卡死 platform.win32_ver() / platform.system()，而 PyInstaller
# 在导入时就调用它们。构建只需要平台大类，这里让 WMI 快速失败并走环境变量回退。
if sys.platform.startswith("win"):
    def _no_wmi(*args, **kwargs):
        raise OSError("WMI disabled during build")
    platform._wmi_query = _no_wmi
    platform.win32_ver = lambda *a, **k: ("10", "10.0.0", "", "")

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)

from src.version import __version__  # noqa: E402


def version_tuple(text):
    parts = []
    for p in text.split("."):
        try:
            parts.append(int(p))
        except ValueError:
            parts.append(0)
    while len(parts) < 4:
        parts.append(0)
    return tuple(parts[:4])


def write_version_file(path, ver):
    v = version_tuple(ver)
    body = """VSVersionInfo(
  ffi=FixedFileInfo(filevers=%(v)s, prodvers=%(v)s, mask=0x3f, flags=0x0,
    OS=0x40004, fileType=0x1, subtype=0x0, date=(0,0)),
  kids=[
    StringFileInfo([StringTable('080404B0', [
      StringStruct('CompanyName', 'TokenTally'),
      StringStruct('FileDescription', 'TokenTally 实时用量账本'),
      StringStruct('FileVersion', '%(ver)s'),
      StringStruct('InternalName', 'TokenTally'),
      StringStruct('OriginalFilename', 'TokenTally.exe'),
      StringStruct('ProductName', 'TokenTally'),
      StringStruct('ProductVersion', '%(ver)s'),
      StringStruct('Comments', '只读本地 AI 用量统计，单文件便携版')])]),
    VarFileInfo([VarStruct('Translation', [2052, 1200])])
  ]
)
""" % {"v": repr(v), "ver": ver}
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(body)


def build():
    # 让 PyInstaller 的隔离子进程也加载 WMI 保护垫（见 tools/_build_guard）。
    guard = os.path.join(ROOT, "tools", "_build_guard")
    old_path = os.environ.get("PYTHONPATH", "")
    os.environ["PYTHONPATH"] = guard + (os.pathsep + old_path if old_path else "")
    import PyInstaller.__main__

    # H: 盘对 exe 资源更新不友好（实测 EndUpdateResource 报 WinError 64），
    # 因此在本机临时盘构建，再把最终 exe 复制回项目 dist/。
    staging = os.path.join(tempfile.gettempdir(), "tokentally-build")
    dist = os.path.join(staging, "dist")
    work = os.path.join(staging, "work")
    shutil.rmtree(staging, ignore_errors=True)
    shutil.rmtree(os.path.join(ROOT, "dist"), ignore_errors=True)
    os.makedirs(work, exist_ok=True)
    version_file = os.path.join(work, "version_info.txt")
    write_version_file(version_file, __version__)

    sep = os.pathsep
    icon = os.path.join(ROOT, "assets", "TokenTally.ico")
    args = [
        os.path.join(ROOT, "app.py"),
        "--noconfirm", "--onefile", "--windowed",
        "--name", "TokenTally",
        "--icon", icon,
        "--distpath", dist, "--workpath", work, "--specpath", work,
        "--version-file", version_file,
        "--paths", ROOT,
        "--add-data", os.path.join(ROOT, "templates") + sep + "templates",
        "--add-data", os.path.join(ROOT, "pricing.json") + sep + ".",
        "--add-data", os.path.join(ROOT, "config.json") + sep + ".",
        "--collect-all", "webview",
        "--collect-all", "clr_loader",
        "--collect-all", "pythonnet",
        "--hidden-import", "clr",
        "--hidden-import", "webview.platforms.edgechromium",
        "--hidden-import", "webview.platforms.winforms",
    ]
    PyInstaller.__main__.run(args)
    built = os.path.join(dist, "TokenTally.exe")
    if not os.path.isfile(built):
        raise SystemExit("构建失败：未生成 %s" % built)
    final_dir = os.path.join(ROOT, "dist")
    os.makedirs(final_dir, exist_ok=True)
    exe = os.path.join(final_dir, "TokenTally.exe")
    shutil.copy2(built, exe)
    return exe


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def selftest(exe):
    out = os.path.join(tempfile.gettempdir(), "tokentally-selftest.json")
    if os.path.exists(out):
        os.remove(out)
    env = dict(os.environ, TOKENTALLY_SELFTEST_OUT=out)
    proc = subprocess.run([exe, "--selftest"], env=env, timeout=180)
    data = {}
    if os.path.isfile(out):
        with open(out, encoding="utf-8") as fh:
            data = json.load(fh)
    ok = proc.returncode == 0 and data.get("ok")
    print("自检：%s（退出码 %d）" % ("通过" if ok else "失败", proc.returncode))
    print(json.dumps(data, ensure_ascii=False, indent=2))
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--selftest", action="store_true", help="构建后运行 exe 自检")
    args = ap.parse_args()
    exe = build()
    size = os.path.getsize(exe)
    digest = sha256(exe)
    print("产物：%s" % exe)
    print("大小：%.2f MB" % (size / 1024 / 1024))
    print("SHA256：%s" % digest)
    if args.selftest:
        return selftest(exe)
    return 0


if __name__ == "__main__":
    sys.exit(main())
