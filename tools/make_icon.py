# -*- coding: utf-8 -*-
"""生成 TokenTally 软件图标（三柱递降），纯标准库无外部依赖。

设计：蓝色圆角方底 + 三条左对齐递降的白色横条，呼应面板横向柱状图。
先在 4 倍超采样画布上逐子像素判定覆盖率（天然抗锯齿），再编码为
16/24/32/48/64/128/256 七档 ICO（PNG 压缩条目，兼容 Vista+ 与资源管理器），
并输出 256px PNG 供预览。

用法：
    python tools/make_icon.py
输出：
    assets/TokenTally.ico
    assets/TokenTally-256.png
"""
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_DIR = os.path.join(ROOT, "assets")
SIZES = (16, 24, 32, 48, 64, 128, 256)
SS = 4

# 严格复刻「TokenTally 简约图标方案」widget 的第一个方案（三柱递降）：
#   蓝底 #2563eb、圆角 22/100；三条白条 (x22,y26,56x14)/(x22,y45,40x14)/(x22,y64,24x14)，
#   条自身圆角 7/100。全部按 100x100 画布归一化到 0..1。
BG = (37, 99, 235)   # #2563eb
BAR = (255, 255, 255)
RADIUS = 0.22
BAR_RADIUS = 0.07
# 左对齐、长度递降的三条横条（归一化坐标 x0, x1, y0, y1）
BARS = (
    (0.22, 0.78, 0.26, 0.40),
    (0.22, 0.62, 0.45, 0.59),
    (0.22, 0.46, 0.64, 0.78),
)


def _sample(fx, fy):
    """归一化坐标采样，返回 (r, g, b, coverage)。圆角矩形决定外轮廓与横条。"""
    if fx < 0.0 or fx > 1.0 or fy < 0.0 or fy > 1.0:
        return 0, 0, 0, 0.0
    r = RADIUS
    nx = min(max(fx, r), 1.0 - r)
    ny = min(max(fy, r), 1.0 - r)
    dx, dy = fx - nx, fy - ny
    if dx * dx + dy * dy > r * r:
        return 0, 0, 0, 0.0
    br = BAR_RADIUS
    for x0, x1, y0, y1 in BARS:
        if x0 <= fx <= x1 and y0 <= fy <= y1:
            cx = min(max(fx, x0 + br), x1 - br)
            cy = min(max(fy, y0 + br), y1 - br)
            if (fx - cx) ** 2 + (fy - cy) ** 2 <= br * br:
                return BAR[0], BAR[1], BAR[2], 1.0
    return BG[0], BG[1], BG[2], 1.0


def render(size):
    scale = size * SS
    out = bytearray()
    inv = 1.0 / (SS * SS)
    inv_scale = 1.0 / scale
    for py in range(size):
        for px in range(size):
            rs = gs = bs = ac = 0
            for sy in range(SS):
                fy = (py * SS + sy + 0.5) * inv_scale
                for sx in range(SS):
                    fx = (px * SS + sx + 0.5) * inv_scale
                    cr, cg, cb, ca = _sample(fx, fy)
                    rs += cr * ca
                    gs += cg * ca
                    bs += cb * ca
                    ac += ca
            if ac > 0:
                a = int(round(ac * inv * 255))
                out += bytes((int(rs / ac), int(gs / ac), int(bs / ac), a))
            else:
                out += b"\x00\x00\x00\x00"
    return bytes(out)


def _chunk(tag, data):
    return (struct.pack(">I", len(data)) + tag + data +
            struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF))


def encode_png(size, rgba):
    raw = bytearray()
    stride = size * 4
    for y in range(size):
        raw.append(0)
        raw += rgba[y * stride:(y + 1) * stride]
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", ihdr) +
            _chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + _chunk(b"IEND", b""))


def encode_dib(size, rgba):
    """传统 32bpp BMP/DIB 条目（自下而上 BGRA + 全 0 的 AND 掩码），兼容性最好。"""
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0,
                         size * size * 4, 0, 0, 0, 0)
    pixels = bytearray()
    stride = size * 4
    for y in range(size - 1, -1, -1):
        row = rgba[y * stride:(y + 1) * stride]
        for x in range(0, stride, 4):
            pixels += bytes((row[x + 2], row[x + 1], row[x], row[x + 3]))
    mask_row = ((size + 31) // 32) * 4
    return header + bytes(pixels) + bytes(mask_row * size)


def encode_ico(images):
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries = bytearray()
    payload = bytearray()
    for size, dib in images:
        dim = 0 if size == 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(dib), offset)
        offset += len(dib)
        payload += dib
    return bytes(header) + bytes(entries) + bytes(payload)


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    images = []
    preview = None
    for size in SIZES:
        rgba = render(size)
        images.append((size, encode_dib(size, rgba)))
        if size == 256:
            preview = encode_png(size, rgba)
    ico = os.path.join(OUT_DIR, "TokenTally.ico")
    with open(ico, "wb") as fh:
        fh.write(encode_ico(images))
    png_path = os.path.join(OUT_DIR, "TokenTally-256.png")
    with open(png_path, "wb") as fh:
        fh.write(preview)
    print("ICO：%s（%d 档：%s）" % (ico, len(SIZES), "/".join(map(str, SIZES))))
    print("PNG：%s" % png_path)


if __name__ == "__main__":
    main()
