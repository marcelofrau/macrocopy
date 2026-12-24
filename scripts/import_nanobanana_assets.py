#!/usr/bin/env python3
"""
Imports high-res Nano Banana assets from `assets/raw/` into Macrocopy:
  - `assets/raw/app-icon.png`       -> `assets/branding/app-icon.png` (512x512) + `app-icon-sm.png` (48x48) + `macrocopy.ico`
  - `assets/raw/social-preview.png` -> `assets/branding/social-preview.png` (1280x640)
  - `assets/raw/icons-actions.png`  -> slices 4x2 grid into crisp 32x32 (`assets/icons/<name>.png`) & 64x64 (`<name>-lg.png`)
  - `assets/raw/icons-browser.png`  -> slices 4x2 grid into crisp 32x32 (`assets/icons/<name>.png`) & 64x64 (`<name>-lg.png`)

Uses progressive 2x Lanczos downscaling so 16px-20px UI icons render razor-sharp without GPU downscale aliasing.
"""

from pathlib import Path
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
RAW_DIR = ROOT / "assets" / "raw"
BRANDING_DIR = ROOT / "assets" / "branding"
ICONS_DIR = ROOT / "assets" / "icons"

ACTIONS_ORDER = ["copy", "move", "sync", "verify", "play", "pause", "retry", "stop"]
BROWSER_ORDER = ["folder", "file", "drive", "bin", "settings", "about", "error", "done"]

SHEET_1_ORDER = [
    "copy",
    "move",
    "sync",
    "verify",
    "play",
    "pause",
    "stop",
    "retry",
    "new-job",
    "source",
    "target",
    "new-folder",
    "settings",
    "about",
    "globe",
    "palette",
]

SHEET_2_ORDER = [
    "fast-delete",
    "disk-format",
    "fat-sorter",
    "dry-run",
    "check-all",
    "uncheck-all",
    "clear",
    "paste",
    "conflict",
    "skip",
    "rename",
    "overwrite",
    "done",
    "error",
    "add",
    "close",
]

SHEET_3_ORDER = [
    "image-flasher",
    "drive-backup",
    "flash-test",
    "benchmark",
    "checksums",
    "export-manifest",
    "speed-graph",
    "factory-reset",
]


def progressive_resize(img: Image.Image, target_w: int, target_h: int) -> Image.Image:
    """Halves dimensions iteratively with LANCZOS before the final resize to avoid aliasing/jaggies."""
    cur = img
    while cur.width > target_w * 2 and cur.height > target_h * 2:
        cur = cur.resize((cur.width // 2, cur.height // 2), Image.Resampling.LANCZOS)
    return cur.resize((target_w, target_h), Image.Resampling.LANCZOS)


def crop_and_center_square(rgba: Image.Image, target_size: int, pad_ratio: float = 0.04, sharpen: bool = False) -> Image.Image:
    alpha = rgba.getchannel("A")
    bbox = alpha.point(lambda a: 255 if a > 8 else 0).getbbox() or rgba.getbbox()
    if not bbox:
        return progressive_resize(rgba, target_size, target_size)
    cropped = rgba.crop(bbox)
    cw, ch = cropped.size
    inner = int(target_size * (1.0 - 2.0 * pad_ratio))
    scale = min(inner / max(1, cw), inner / max(1, ch))
    nw = max(1, int(round(cw * scale)))
    nh = max(1, int(round(ch * scale)))
    resized = progressive_resize(cropped, nw, nh)
    if sharpen:
        # Gentle unsharp mask on RGB only so small 16px icons stay crisp without halos
        r, g, b, a = resized.split()
        rgb = Image.merge("RGB", (r, g, b)).filter(
            ImageFilter.UnsharpMask(radius=0.6, percent=55, threshold=4)
        )
        r2, g2, b2 = rgb.split()
        resized = Image.merge("RGBA", (r2, g2, b2, a))
    out = Image.new("RGBA", (target_size, target_size), (0, 0, 0, 0))
    out.alpha_composite(resized, ((target_size - nw) // 2, (target_size - nh) // 2))
    return out


def slice_grid_sheet(sheet_path: Path, names: list[str], cols: int, rows: int) -> None:
    sheet = Image.open(sheet_path).convert("RGBA")
    w, h = sheet.size
    cell_w = w / float(cols)
    cell_h = h / float(rows)
    for idx, name in enumerate(names):
        row, col = divmod(idx, cols)
        box = (
            int(round(col * cell_w)),
            int(round(row * cell_h)),
            int(round((col + 1) * cell_w)),
            int(round((row + 1) * cell_h)),
        )
        cell = sheet.crop(box)
        # 32x32 @2x HiDPI crisp target for 14-18px UI icons
        icon_sm = crop_and_center_square(cell, 32, pad_ratio=0.04, sharpen=True)
        icon_sm.save(ICONS_DIR / f"{name}.png", format="PNG", optimize=True)
        # 64x64 @2x HiDPI crisp target for 24-36px UI icons
        icon_lg = crop_and_center_square(cell, 64, pad_ratio=0.04, sharpen=True)
        icon_lg.save(ICONS_DIR / f"{name}-lg.png", format="PNG", optimize=True)


def slice_4x2_sheet(sheet_path: Path, names: list[str]) -> None:
    slice_grid_sheet(sheet_path, names, cols=4, rows=2)


def main():
    processed = []

    app_raw = RAW_DIR / "app-icon.png"
    if app_raw.exists():
        raw = Image.open(app_raw).convert("RGBA")
        icon_512 = crop_and_center_square(raw, 512, pad_ratio=0.03)
        icon_512.save(BRANDING_DIR / "app-icon.png", format="PNG", optimize=True)
        icon_48 = crop_and_center_square(raw, 48, pad_ratio=0.03, sharpen=True)
        icon_48.save(BRANDING_DIR / "app-icon-sm.png", format="PNG", optimize=True)
        icon_512.save(
            BRANDING_DIR / "macrocopy.ico",
            format="ICO",
            sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
        )
        processed.append("app-icon (512 + 48 + ico)")

    social_raw = next(
        (
            RAW_DIR / f"social-preview.{ext}"
            for ext in ("png", "jpg", "jpeg")
            if (RAW_DIR / f"social-preview.{ext}").exists()
        ),
        None,
    )
    if social_raw is not None:
        img = Image.open(social_raw).convert("RGB")
        target_ratio = 1280 / 640
        src_ratio = img.width / img.height
        if src_ratio > target_ratio:
            new_w = int(round(img.height * target_ratio))
            left = (img.width - new_w) // 2
            img = img.crop((left, 0, left + new_w, img.height))
        else:
            new_h = int(round(img.width / target_ratio))
            # Bias crop slightly lower so desk/keyboard/trackball stay intact
            top = int(round((img.height - new_h) * 0.72))
            img = img.crop((0, top, img.width, top + new_h))
        img = progressive_resize(img, 1280, 640)
        img.save(BRANDING_DIR / "social-preview.png", format="PNG", optimize=True)
        processed.append(f"social-preview (1280x640 from {social_raw.name})")

    if (RAW_DIR / "icons-actions.png").exists():
        slice_4x2_sheet(RAW_DIR / "icons-actions.png", ACTIONS_ORDER)
        processed.append("8 legacy action icons")

    if (RAW_DIR / "icons-browser.png").exists():
        slice_4x2_sheet(RAW_DIR / "icons-browser.png", BROWSER_ORDER)
        processed.append("8 legacy browser icons")

    # New unified 32-icon set (overrides overlapping names with consistent art style)
    if (RAW_DIR / "icons-sheet-1.png").exists():
        slice_grid_sheet(RAW_DIR / "icons-sheet-1.png", SHEET_1_ORDER, cols=4, rows=4)
        # Keep `bin` synced with the new `target` icon for backward compatibility
        for suffix in ("", "-lg"):
            src = ICONS_DIR / f"target{suffix}.png"
            if src.exists():
                (ICONS_DIR / f"bin{suffix}.png").write_bytes(src.read_bytes())
        processed.append("16 sheet-1 icons (32px + 64px)")

    if (RAW_DIR / "icons-sheet-2.png").exists():
        slice_grid_sheet(RAW_DIR / "icons-sheet-2.png", SHEET_2_ORDER, cols=4, rows=4)
        processed.append("16 sheet-2 icons (32px + 64px)")

    if (RAW_DIR / "icons-sheet-3.png").exists():
        slice_grid_sheet(RAW_DIR / "icons-sheet-3.png", SHEET_3_ORDER, cols=4, rows=2)
        processed.append("8 sheet-3 power-tool icons (32px + 64px)")

    # Preview contact sheet rendered from all 32 crisp 64px icons (8x4)
    all_icons = SHEET_1_ORDER + SHEET_2_ORDER
    sheet = Image.new("RGBA", (8 * 100 + 40, 4 * 100 + 40), (11, 21, 30, 255))
    for idx, name in enumerate(all_icons):
        p = ICONS_DIR / f"{name}-lg.png"
        if p.exists():
            r, c = divmod(idx, 8)
            tile = Image.open(p).convert("RGBA")
            sheet.alpha_composite(tile, (38 + c * 100, 38 + r * 100))
    sheet.save(ICONS_DIR / "icons-preview-sheet.png", format="PNG", optimize=True)

    print("Processed:", ", ".join(processed))


if __name__ == "__main__":
    main()
