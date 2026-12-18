#!/usr/bin/env python3
"""Generate crisp, nearest-neighbor scaled pixel-art icons for Cyberpunk Studio.

Pure Python stdlib (no Pillow required). Produces RGBA PNG icons at standard
freedesktop sizes under crates/cyberpunk-studio/assets/icons/.
"""

from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "crates" / "cyberpunk-studio" / "assets" / "icons"
SIZE = 32
SIZES = [16, 24, 32, 48, 64, 128, 256, 512]


def hex_rgba(value: str, alpha: int = 255) -> tuple[int, int, int, int]:
    h = value.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), alpha)


# Curated Cyberpunk Studio palette (Dark Mocha frame + Warm Peach + Synthwave screen)
CLEAR = (0, 0, 0, 0)
OUTLINE = hex_rgba("#100c0d")      # Deep Espresso
SHADOW = hex_rgba("#1a1315")       # Hard drop shadow / recess
BEZEL_DARK = hex_rgba("#292023")   # Bezel lower shade
BEZEL = hex_rgba("#35292c")        # Dark Mocha surface
BEZEL_HI = hex_rgba("#594448")     # Bezel top highlight
BEZEL_EDGE = hex_rgba("#6e5459")   # Bright corner highlight
PEACH = hex_rgba("#e5a580")        # Brand primary accent
PEACH_HI = hex_rgba("#f0ba99")     # Brand hover highlight
MINT = hex_rgba("#a8bf8a")         # Status LED green
CREAM = hex_rgba("#f5e6d8")        # Specular / sun highlight

# Screen interior palette
SKY_0 = hex_rgba("#150b21")        # Deep twilight top
SKY_1 = hex_rgba("#261239")        # Purple dusk
SKY_2 = hex_rgba("#46184e")        # Magenta haze
SKY_3 = hex_rgba("#7a1f5c")        # Horizon glow
SUN_TOP = hex_rgba("#fff0c9")      # Sun apex cream
SUN_MID = hex_rgba("#ffcf6e")      # Sun gold
SUN_LOW = hex_rgba("#ff8266")      # Sun peach-coral
SUN_BOT = hex_rgba("#ff3377")      # Sun magenta bottom
MTN = hex_rgba("#120a1c")          # Mountain silhouette
MTN_RIM = hex_rgba("#4a2055")      # Subtle rim highlight on peaks
GROUND = hex_rgba("#0d0816")       # Perspective floor
GRID = hex_rgba("#00e5cc")         # Neon cyan grid
GRID_DIM = hex_rgba("#0c6b73")     # Far grid fade
MAGENTA = hex_rgba("#ff2a85")      # Neon magenta accent
SPARK = hex_rgba("#73eff7")        # Crisp sparkle cyan

BAYER_2X2 = ((0, 2), (3, 1))


def inside_rounded_rect(x: int, y: int, x0: int, y0: int, x1: int, y1: int, r: int) -> bool:
    if x < x0 or x > x1 or y < y0 or y > y1:
        return False
    # Pixel chamfered corners
    if r >= 2:
        corners = ((x0, y0), (x1, y0), (x0, y1), (x1, y1))
        for cx, cy in corners:
            dx = abs(x - cx)
            dy = abs(y - cy)
            if dx < r and dy < r and dx + dy < r - 1:
                return False
    elif r == 1:
        if (x in (x0, x1)) and (y in (y0, y1)):
            return False
    return True


def build_base_32() -> list[list[tuple[int, int, int, int]]]:
    grid = [[CLEAR for _ in range(SIZE)] for _ in range(SIZE)]

    def put(x: int, y: int, c: tuple[int, int, int, int]) -> None:
        if 0 <= x < SIZE and 0 <= y < SIZE:
            grid[y][x] = c

    # 1. Outer CRT/workstation tile (with crisp 1px bottom-right hard shadow)
    for y in range(SIZE):
        for x in range(SIZE):
            if inside_rounded_rect(x, y, 2, 2, 30, 30, 3):
                put(x, y, OUTLINE)
    for y in range(SIZE):
        for x in range(SIZE):
            if inside_rounded_rect(x, y, 1, 1, 29, 29, 3):
                # Outline border
                is_edge = (
                    not inside_rounded_rect(x - 1, y, 1, 1, 29, 29, 3)
                    or not inside_rounded_rect(x + 1, y, 1, 1, 29, 29, 3)
                    or not inside_rounded_rect(x, y - 1, 1, 1, 29, 29, 3)
                    or not inside_rounded_rect(x, y + 1, 1, 1, 29, 29, 3)
                )
                if is_edge:
                    put(x, y, OUTLINE)
                elif y == 2:
                    put(x, y, BEZEL_HI)
                elif x == 2 and y < 27:
                    put(x, y, BEZEL_HI)
                elif y >= 27 or x == 28:
                    put(x, y, BEZEL_DARK)
                else:
                    put(x, y, BEZEL)

    # Crisp corner specular highlights on bezel
    put(3, 2, BEZEL_EDGE)
    put(4, 2, BEZEL_EDGE)
    put(2, 3, BEZEL_EDGE)
    put(2, 4, BEZEL_EDGE)

    # 2. Inner screen bounds
    sx0, sy0, sx1, sy1 = 4, 4, 26, 22
    sw = sx1 - sx0 + 1
    sh = sy1 - sy0 + 1
    horizon = 16

    # Recessed screen border
    for x in range(sx0 - 1, sx1 + 2):
        put(x, sy0 - 1, SHADOW)
        put(x, sy1 + 1, BEZEL_HI)
    for y in range(sy0, sy1 + 1):
        put(sx0 - 1, y, SHADOW)
        put(sx1 + 1, y, BEZEL_HI)

    # 3. Bayer-dithered synthwave sky
    sky_bands = [SKY_0, SKY_1, SKY_2, SKY_3]
    for y in range(sy0, horizon):
        t = (y - sy0) / max(1, (horizon - sy0 - 1))
        pos = t * (len(sky_bands) - 1)
        idx = min(int(pos), len(sky_bands) - 2)
        frac = pos - idx
        for x in range(sx0, sx1 + 1):
            bayer = (BAYER_2X2[y & 1][x & 1] + 0.5) / 4.0
            c = sky_bands[idx + 1] if frac > bayer else sky_bands[idx]
            put(x, y, c)

    # Subtle stars in upper sky (clean spacing)
    put(6, 6, CREAM)
    put(24, 10, MAGENTA)
    put(5, 11, PEACH)

    # 4. Iconic sliced synthwave sun (centered at x=15, y=10.5)
    sun_cx, sun_cy, sun_r = 15.0, 10.6, 5.2
    for y in range(sy0, horizon):
        for x in range(sx0, sx1 + 1):
            dx = x - sun_cx
            dy = y - sun_cy
            if dx * dx + dy * dy <= sun_r * sun_r:
                # Clean horizontal scanline cutouts across lower half
                if y in (12, 14):
                    continue
                st = (y - (sun_cy - sun_r)) / (2.0 * sun_r)
                if st < 0.28:
                    put(x, y, SUN_TOP)
                elif st < 0.54:
                    put(x, y, SUN_MID)
                elif st < 0.78:
                    put(x, y, SUN_LOW)
                else:
                    put(x, y, SUN_BOT)

    # 5. Crisp twin pixel mountain silhouettes framing the sun
    mtn_heights = [
        3, 4, 5, 4, 3, 2, 1, 2, 1, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 4, 3, 2
    ]
    for i, mh in enumerate(mtn_heights):
        x = sx0 + i
        if x > sx1 or mh <= 0:
            continue
        top_y = horizon - mh
        for y in range(top_y, horizon):
            put(x, y, MTN_RIM if y == top_y else MTN)

    # 6. Perspective neon cyan grid floor
    for y in range(horizon, sy1 + 1):
        for x in range(sx0, sx1 + 1):
            put(x, y, GROUND)

    # Clean horizon glow line
    for x in range(sx0, sx1 + 1):
        if 11 <= x <= 19:
            put(x, horizon, PEACH_HI)
        else:
            put(x, horizon, MAGENTA)

    # Horizontal depth rows
    for gy, col in ((18, GRID_DIM), (20, GRID), (22, GRID)):
        for x in range(sx0, sx1 + 1):
            put(x, gy, col)

    # Smooth diagonal perspective rays from horizon center
    for ray_idx in (-2, -1, 0, 1, 2):
        for step in range(1, sy1 - horizon + 1):
            y = horizon + step
            rx = int(round(15.0 + ray_idx * (1.2 + step * 1.15)))
            if sx0 <= rx <= sx1:
                put(rx, y, GRID if step >= 3 else GRID_DIM)

    # 7. Crisp pixel sparkle on upper-right sky
    put(22, 6, SPARK)
    put(22, 7, CREAM)
    put(21, 7, SPARK)
    put(23, 7, SPARK)
    put(22, 8, SPARK)

    # 8. Front bezel badge & LEDs (bottom bar y=24..26)
    put(4, 24, PEACH)
    put(5, 24, PEACH_HI)
    put(4, 25, PEACH)
    put(5, 25, PEACH)
    put(8, 25, CREAM)
    put(9, 25, CREAM)
    put(11, 25, GRID)
    put(12, 25, GRID)
    put(14, 25, MAGENTA)
    put(15, 25, MAGENTA)
    put(23, 25, MINT)
    put(25, 25, PEACH_HI)

    # Keep screen corners crisp
    _ = sw, sh
    return grid


def upscale_nearest(
    grid: list[list[tuple[int, int, int, int]]], target: int
) -> list[tuple[int, int, int, int]]:
    src = len(grid)
    out: list[tuple[int, int, int, int]] = []
    for y in range(target):
        sy = min(src - 1, (y * src) // target)
        row = grid[sy]
        for x in range(target):
            sx = min(src - 1, (x * src) // target)
            out.append(row[sx])
    return out


def downscale_16(
    grid: list[list[tuple[int, int, int, int]]]
) -> list[tuple[int, int, int, int]]:
    # Crisp 2x2 nearest-pick favoring foreground features at 16x16
    out: list[tuple[int, int, int, int]] = []
    for y in range(16):
        for x in range(16):
            samples = [
                grid[y * 2][x * 2],
                grid[y * 2][x * 2 + 1],
                grid[y * 2 + 1][x * 2],
                grid[y * 2 + 1][x * 2 + 1],
            ]
            opaque = [p for p in samples if p[3] > 0]
            if len(opaque) < 2:
                out.append(CLEAR)
            else:
                out.append(opaque[0])
    return out


def png_chunk(chunk_type: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(chunk_type + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + chunk_type + data + struct.pack(">I", crc)


def write_png(path: Path, width: int, height: int, pixels: list[tuple[int, int, int, int]]) -> None:
    raw = bytearray()
    for y in range(height):
        raw.append(0)  # filter type 0 (None)
        row = pixels[y * width : (y + 1) * width]
        for r, g, b, a in row:
            raw.extend((r, g, b, a))
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=9)
    png = b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", ihdr) + png_chunk(b"IDAT", idat) + png_chunk(b"IEND", b"")
    path.write_bytes(png)


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    base = build_base_32()
    for s in SIZES:
        pixels = downscale_16(base) if s == 16 else upscale_nearest(base, s)
        out = OUT_DIR / f"icon-{s}.png"
        write_png(out, s, s, pixels)
    # Canonical default icon
    write_png(OUT_DIR / "cyberpunk-studio.png", 256, 256, upscale_nearest(base, 256))
    print(f"Generated {len(SIZES) + 1} pixel-art icons in {OUT_DIR}")


if __name__ == "__main__":
    main()
