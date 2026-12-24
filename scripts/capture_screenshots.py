#!/usr/bin/env python3
"""
Captures clean, real screenshots of Macrocopy across themes, tools, and modals
using documented Win32 PrintWindow (PW_RENDERFULLCONTENT) into `assets/screenshots/`.
"""

import ctypes
import ctypes.wintypes as wt
import subprocess
import sys
import time
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "target" / "debug" / "macrocopy.exe"
OUT = ROOT / "assets" / "screenshots"
OUT.mkdir(parents=True, exist_ok=True)

user32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32
dwmapi = ctypes.windll.dwmapi

# Enable Per-Monitor V2 DPI awareness so GetWindowRect and DwmGetWindowAttribute match physical pixels
try:
    user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
except Exception:
    try:
        ctypes.windll.shcore.SetProcessDpiAwareness(2)
    except Exception:
        pass

PW_RENDERFULLCONTENT = 0x00000002
DWMWA_EXTENDED_FRAME_BOUNDS = 9
BI_RGB = 0
DIB_RGB_COLORS = 0


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [
        ("biSize", wt.DWORD),
        ("biWidth", wt.LONG),
        ("biHeight", wt.LONG),
        ("biPlanes", wt.WORD),
        ("biBitCount", wt.WORD),
        ("biCompression", wt.DWORD),
        ("biSizeImage", wt.DWORD),
        ("biXPelsPerMeter", wt.LONG),
        ("biYPelsPerMeter", wt.LONG),
        ("biClrUsed", wt.DWORD),
        ("biClrImportant", wt.DWORD),
    ]


class BITMAPINFO(ctypes.Structure):
    _fields_ = [("bmiHeader", BITMAPINFOHEADER), ("bmiColors", wt.DWORD * 3)]


def find_hwnd_for_pid(pid: int, timeout: float = 10.0):
    EnumWindowsProc = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    deadline = time.time() + timeout
    while time.time() < deadline:
        found = []

        def callback(hwnd, _lparam):
            if not user32.IsWindowVisible(hwnd):
                return True
            win_pid = wt.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(win_pid))
            if win_pid.value == pid:
                rect = wt.RECT()
                user32.GetWindowRect(hwnd, ctypes.byref(rect))
                if (rect.right - rect.left) > 400 and (rect.bottom - rect.top) > 300:
                    found.append(hwnd)
            return True

        user32.EnumWindows(EnumWindowsProc(callback), 0)
        if found:
            return found[0]
        time.sleep(0.15)
    return None


def capture_hwnd(hwnd) -> Image.Image:
    win_rect = wt.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(win_rect))
    w = win_rect.right - win_rect.left
    h = win_rect.bottom - win_rect.top

    ext_rect = wt.RECT()
    has_ext = (
        dwmapi.DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            ctypes.byref(ext_rect),
            ctypes.sizeof(ext_rect),
        )
        == 0
    )

    hdc_win = user32.GetWindowDC(hwnd)
    hdc_mem = gdi32.CreateCompatibleDC(hdc_win)
    hbmp = gdi32.CreateCompatibleBitmap(hdc_win, w, h)
    old = gdi32.SelectObject(hdc_mem, hbmp)

    ok = user32.PrintWindow(hwnd, hdc_mem, PW_RENDERFULLCONTENT)
    if not ok:
        user32.PrintWindow(hwnd, hdc_mem, 0)

    bmi = BITMAPINFO()
    bmi.bmiHeader.biSize = ctypes.sizeof(BITMAPINFOHEADER)
    bmi.bmiHeader.biWidth = w
    bmi.bmiHeader.biHeight = -h  # top-down DIB
    bmi.bmiHeader.biPlanes = 1
    bmi.bmiHeader.biBitCount = 32
    bmi.bmiHeader.biCompression = BI_RGB

    buf = ctypes.create_string_buffer(w * h * 4)
    gdi32.GetDIBits(hdc_mem, hbmp, 0, h, buf, ctypes.byref(bmi), DIB_RGB_COLORS)

    gdi32.SelectObject(hdc_mem, old)
    gdi32.DeleteObject(hbmp)
    gdi32.DeleteDC(hdc_mem)
    user32.ReleaseDC(hwnd, hdc_win)

    img = Image.frombuffer("RGBA", (w, h), buf, "raw", "BGRA", 0, 1).convert("RGB")

    # Crop invisible Win11 DWM drop-shadow borders for razor-clean edges
    if has_ext:
        left = max(0, ext_rect.left - win_rect.left)
        top = max(0, ext_rect.top - win_rect.top)
        right = min(w, ext_rect.right - win_rect.left)
        bottom = min(h, ext_rect.bottom - win_rect.top)
        if right - left > 400 and bottom - top > 300:
            img = img.crop((left, top, right, bottom))

    return img


SHOTS = [
    ("transfer-lumon-dark.png", ["--demo", "--theme", "lumon", "--section", "transfer"], 1.4),
    ("theme-xp-daylight.png", ["--demo", "--theme", "xp", "--section", "transfer"], 1.4),
    ("theme-mdr-terminal.png", ["--demo", "--theme", "mdr", "--section", "transfer"], 1.4),
    ("tool-disk-formatter.png", ["--demo", "--theme", "lumon", "--section", "formatter"], 1.4),
    ("tool-fatsorter.png", ["--demo", "--theme", "lumon", "--section", "fatsorter"], 1.4),
    ("tool-fastdelete.png", ["--demo", "--theme", "lumon", "--section", "fastdelete"], 1.4),
    ("tool-image-flasher.png", ["--demo", "--theme", "lumon", "--section", "flasher"], 1.4),
    ("tool-flash-tester.png", ["--demo", "--theme", "lumon", "--section", "flashtest"], 1.4),
    ("tool-benchmark.png", ["--demo", "--theme", "lumon", "--section", "benchmark"], 1.4),
    ("tool-checksums.png", ["--demo", "--theme", "lumon", "--section", "checksums"], 1.4),
    ("modal-source-picker.png", ["--demo", "--theme", "lumon", "--modal", "source"], 1.5),
    ("modal-error-report.png", ["--demo", "--theme", "lumon", "--modal", "error"], 1.5),
    ("modal-about-zsnes.png", ["--demo", "--theme", "lumon", "--modal", "about"], 1.8),
]


def main():
    if not EXE.exists():
        print(f"Missing {EXE}", file=sys.stderr)
        sys.exit(1)

    for fname, args, settle in SHOTS:
        proc = subprocess.Popen([str(EXE), *args])
        try:
            hwnd = find_hwnd_for_pid(proc.pid)
            if not hwnd:
                print(f"FAILED to find window for {fname}", file=sys.stderr)
                continue
            time.sleep(settle)
            img = capture_hwnd(hwnd)
            # Resize gently to crisp 1280px max width for fast GitHub README loading
            if img.width > 1280:
                new_h = int(round(img.height * (1280.0 / img.width)))
                img = img.resize((1280, new_h), Image.Resampling.LANCZOS)
            out_path = OUT / fname
            img.save(out_path, format="PNG", optimize=True)
            print(f"Saved {fname} ({img.width}x{img.height})")
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                proc.kill()
            time.sleep(0.25)


if __name__ == "__main__":
    main()
