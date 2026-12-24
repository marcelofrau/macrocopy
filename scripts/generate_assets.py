#!/usr/bin/env python3
"""
Macrocopy Visual Asset Generator
Produces high-craft glossy Windows XP x Severance (Lumon MDR) icons, multi-resolution
Windows .ico, sliced 128x128 transparent GUI icons, and a 1280x640 GitHub social preview.
"""

import math
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BRANDING_DIR = ROOT / "assets" / "branding"
ICONS_DIR = ROOT / "assets" / "icons"
BRANDING_DIR.mkdir(parents=True, exist_ok=True)
ICONS_DIR.mkdir(parents=True, exist_ok=True)


def load_font(size: int, bold: bool = False, mono: bool = False):
    candidates = []
    if mono:
        candidates += [
            "C:/Windows/Fonts/consolab.ttf" if bold else "C:/Windows/Fonts/consola.ttf",
            "C:/Windows/Fonts/CascadiaMono.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
        ]
    else:
        candidates += [
            "C:/Windows/Fonts/segoeuib.ttf" if bold else "C:/Windows/Fonts/segoeui.ttf",
            "C:/Windows/Fonts/arialbd.ttf" if bold else "C:/Windows/Fonts/arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ]
    for path in candidates:
        if Path(path).exists():
            try:
                return ImageFont.truetype(path, size)
            except OSError:
                pass
    return ImageFont.load_default()


def lerp_color(c1, c2, t: float):
    t = max(0.0, min(1.0, t))
    return tuple(int(round(a + (b - a) * t)) for a, b in zip(c1, c2))


def vertical_gradient(size, top_rgba, bot_rgba):
    w, h = size
    img = Image.new("RGBA", (w, h))
    draw = ImageDraw.Draw(img)
    for y in range(h):
        t = y / max(1, h - 1)
        draw.line([(0, y), (w, y)], fill=lerp_color(top_rgba, bot_rgba, t))
    return img


def diagonal_gradient(size, c1, c2):
    w, h = size
    # Fast low-res gradient upscaled smoothly
    g = Image.new("RGBA", (64, 64))
    px = g.load()
    for y in range(64):
        for x in range(64):
            t = (x * 0.55 + y * 0.85) / (63 * 1.4)
            px[x, y] = lerp_color(c1, c2, t)
    return g.resize((w, h), Image.Resampling.BICUBIC)


def add_drop_shadow(layer: Image.Image, offset=(0, 14), blur=18, opacity=120):
    w, h = layer.size
    alpha = layer.getchannel("A")
    shadow = Image.new("RGBA", (w, h), (4, 14, 24, 0))
    shadow_alpha = alpha.point(lambda a: int(a * opacity / 255))
    shadow.putalpha(shadow_alpha)
    shifted = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    shifted.paste(shadow, offset)
    shifted = shifted.filter(ImageFilter.GaussianBlur(blur))
    return Image.alpha_composite(shifted, layer)


def rounded_rect_mask(size, box, radius):
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle(box, radius=radius, fill=255)
    return mask


def draw_glossy_shape(canvas: Image.Image, mask: Image.Image, top_col, bot_col, rim_col=(255, 255, 255, 190), gloss_strength=135):
    w, h = canvas.size
    grad = vertical_gradient((w, h), top_col, bot_col)
    shape = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    shape.paste(grad, (0, 0), mask)

    # Classic Windows XP glossy upper dome highlight
    bbox = mask.getbbox()
    if bbox:
        x0, y0, x1, y1 = bbox
        bw, bh = x1 - x0, y1 - y0
        gloss = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        gd = ImageDraw.Draw(gloss)
        gd.ellipse(
            [x0 - bw * 0.12, y0 - bh * 0.35, x1 + bw * 0.12, y0 + bh * 0.50],
            fill=(255, 255, 255, gloss_strength),
        )
        gloss = gloss.filter(ImageFilter.GaussianBlur(max(4, bh // 18)))
        gloss_alpha = ImageChops.multiply(gloss.getchannel("A"), mask)
        gloss.putalpha(gloss_alpha)
        shape = Image.alpha_composite(shape, gloss)

        # Crisp specular rim
        eroded = mask.filter(ImageFilter.MinFilter(5))
        rim_mask = ImageChops.subtract(mask, eroded)
        rim_layer = Image.new("RGBA", (w, h), rim_col)
        rim_layer.putalpha(ImageChops.multiply(rim_mask, Image.new("L", (w, h), rim_col[3])))
        shape = Image.alpha_composite(shape, rim_layer)

    return Image.alpha_composite(canvas, shape)


def draw_xp_folder(size=512, teal_accent=True):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    # Back tab
    back_mask = Image.new("L", (size, size), 0)
    bd = ImageDraw.Draw(back_mask)
    bd.rounded_rectangle([54, 118, 224, 210], radius=24, fill=255)
    bd.rounded_rectangle([54, 152, 446, 396], radius=30, fill=255)
    img = draw_glossy_shape(img, back_mask, (245, 178, 48, 255), (194, 118, 18, 255), (255, 238, 180, 170), 95)

    # Subtle glowing Lumon data sheet peeking out
    sheet = Image.new("L", (size, size), 0)
    ImageDraw.Draw(sheet).rounded_rectangle([96, 146, 404, 310], radius=16, fill=255)
    img = draw_glossy_shape(img, sheet, (226, 250, 255, 255), (132, 218, 228, 255), (255, 255, 255, 210), 110)

    # Front glossy XP flap
    front_mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(front_mask).rounded_rectangle([46, 198, 456, 412], radius=32, fill=255)
    img = draw_glossy_shape(img, front_mask, (255, 216, 92, 255), (222, 138, 22, 255), (255, 246, 200, 220), 145)

    if teal_accent:
        strip = Image.new("L", (size, size), 0)
        ImageDraw.Draw(strip).rounded_rectangle([84, 344, 418, 374], radius=14, fill=255)
        img = draw_glossy_shape(img, strip, (45, 226, 214, 255), (12, 128, 142, 255), (210, 255, 250, 220), 130)

    return add_drop_shadow(img, (0, 16), 18, 125)


def draw_app_icon(size=512):
    """Macrocopy flagship icon: brushed Lumon retro-futurist CRT bin + XP glossy folder/data transfer."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))

    # Outer glossy XP-beveled Lumon chassis (squircle)
    chassis = rounded_rect_mask((size, size), [38, 38, size - 38, size - 38], 106)
    img = draw_glossy_shape(
        img,
        chassis,
        (232, 242, 248, 255),
        (134, 160, 178, 255),
        (255, 255, 255, 235),
        140,
    )

    # Inner deep Lumon CRT bezel
    bezel = rounded_rect_mask((size, size), [72, 72, size - 72, size - 72], 76)
    img = draw_glossy_shape(
        img,
        bezel,
        (14, 46, 66, 255),
        (5, 20, 34, 255),
        (110, 225, 235, 170),
        90,
    )

    # Subtle glowing teal phosphor grid inside CRT
    crt = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    cd = ImageDraw.Draw(crt)
    for y in range(106, size - 106, 18):
        cd.line([(92, y), (size - 92, y)], fill=(45, 212, 191, 24), width=2)
    # Floating MDR macrodata numbers
    mono_font = load_font(34, bold=True, mono=True)
    nums = [("04", 112, 114), ("71", 192, 102), ("88", 286, 118), ("19", 346, 106), ("42", 142, 164), ("09", 242, 154)]
    for txt, x, y in nums:
        cd.text((x, y), txt, font=mono_font, fill=(104, 245, 232, 165))

    crt_mask = rounded_rect_mask((size, size), [80, 80, size - 80, size - 80], 70)
    crt_clipped = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    crt_clipped.paste(crt, (0, 0), crt_mask)
    img = Image.alpha_composite(img, crt_clipped)

    # Glossy XP amber source block -> Lumon cyan destination bin with crisp transfer chevron
    # Left XP mini folder card
    left_card = rounded_rect_mask((size, size), [104, 224, 236, 354], 26)
    img = draw_glossy_shape(img, left_card, (255, 212, 84, 255), (218, 128, 18, 255), (255, 246, 204, 230), 155)

    # Right Lumon MDR data bin
    right_bin = rounded_rect_mask((size, size), [276, 224, 408, 354], 26)
    img = draw_glossy_shape(img, right_bin, (56, 234, 218, 255), (12, 116, 142, 255), (218, 255, 252, 235), 160)

    # Glowing emerald-white bridge arrow connecting source -> bin
    arrow_mask = Image.new("L", (size, size), 0)
    ad = ImageDraw.Draw(arrow_mask)
    ad.rounded_rectangle([186, 270, 294, 308], radius=16, fill=255)
    ad.polygon([(276, 238), (344, 289), (276, 340)], fill=255)
    glow = Image.new("RGBA", (size, size), (94, 255, 235, 0))
    glow.putalpha(arrow_mask.point(lambda a: int(a * 0.75)))
    glow = glow.filter(ImageFilter.GaussianBlur(14))
    img = Image.alpha_composite(img, glow)
    img = draw_glossy_shape(img, arrow_mask, (255, 255, 255, 255), (176, 248, 245, 255), (255, 255, 255, 255), 180)

    # Bottom Lumon MDR progress bar pill inside CRT
    bar_bg = rounded_rect_mask((size, size), [114, 384, 398, 408], 12)
    img = draw_glossy_shape(img, bar_bg, (24, 68, 92, 255), (10, 36, 54, 255), (90, 200, 220, 120), 60)
    bar_fill = rounded_rect_mask((size, size), [118, 388, 316, 404], 8)
    img = draw_glossy_shape(img, bar_fill, (72, 252, 224, 255), (20, 178, 168, 255), (230, 255, 252, 220), 140)

    return add_drop_shadow(img, (0, 14), 18, 130)


def draw_icon_copy(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    back = rounded_rect_mask((size, size), [78, 66, 316, 364], 34)
    img = draw_glossy_shape(img, back, (240, 248, 255, 255), (174, 198, 218, 255), (255, 255, 255, 230), 135)
    front = rounded_rect_mask((size, size), [194, 144, 434, 444], 34)
    img = draw_glossy_shape(img, front, (74, 228, 224, 255), (14, 126, 152, 255), (225, 255, 255, 230), 155)
    # Crisp lines on front doc
    d = ImageDraw.Draw(img)
    for y in (224, 272, 320):
        d.rounded_rectangle([240, y, 386, y + 20], radius=10, fill=(235, 255, 255, 215))
    # Connecting teal arrow badge
    arrow = Image.new("L", (size, size), 0)
    ad = ImageDraw.Draw(arrow)
    ad.rounded_rectangle([146, 266, 258, 314], radius=16, fill=255)
    ad.polygon([(238, 230), (314, 290), (238, 350)], fill=255)
    img = draw_glossy_shape(img, arrow, (255, 222, 102, 255), (228, 138, 18, 255), (255, 250, 220, 240), 165)
    return add_drop_shadow(img)


def draw_icon_move(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    folder = rounded_rect_mask((size, size), [54, 148, 304, 392], 32)
    img = draw_glossy_shape(img, folder, (255, 212, 88, 255), (218, 130, 18, 255), (255, 246, 200, 220), 140)
    arrow = Image.new("L", (size, size), 0)
    ad = ImageDraw.Draw(arrow)
    ad.rounded_rectangle([196, 228, 366, 304], radius=22, fill=255)
    ad.polygon([(332, 162), (464, 266), (332, 370)], fill=255)
    img = draw_glossy_shape(img, arrow, (64, 236, 218, 255), (14, 128, 152, 255), (225, 255, 255, 240), 165)
    return add_drop_shadow(img)


def draw_icon_sync(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    # Outer glossy Lumon ring arcs
    top_arc = Image.new("L", (size, size), 0)
    td = ImageDraw.Draw(top_arc)
    td.arc([76, 76, size - 76, size - 76], start=205, end=350, fill=255, width=54)
    td.polygon([(400, 128), (446, 234), (338, 210)], fill=255)
    img = draw_glossy_shape(img, top_arc, (62, 238, 222, 255), (14, 134, 158, 255), (220, 255, 255, 230), 150)

    bot_arc = Image.new("L", (size, size), 0)
    bd = ImageDraw.Draw(bot_arc)
    bd.arc([76, 76, size - 76, size - 76], start=25, end=170, fill=255, width=54)
    bd.polygon([(112, 384), (66, 278), (174, 302)], fill=255)
    img = draw_glossy_shape(img, bot_arc, (108, 198, 255, 255), (26, 98, 188, 255), (225, 245, 255, 230), 150)

    core = Image.new("L", (size, size), 0)
    ImageDraw.Draw(core).ellipse([212, 212, 300, 300], fill=255)
    img = draw_glossy_shape(img, core, (255, 226, 118, 255), (224, 136, 18, 255), (255, 250, 220, 240), 170)
    return add_drop_shadow(img)


def draw_icon_verify(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    shield = Image.new("L", (size, size), 0)
    sd = ImageDraw.Draw(shield)
    pts = [(256, 48), (434, 114), (416, 294), (256, 464), (96, 294), (78, 114)]
    sd.polygon(pts, fill=255)
    shield = shield.filter(ImageFilter.MaxFilter(9)).filter(ImageFilter.GaussianBlur(2))
    shield = shield.point(lambda p: 255 if p > 120 else 0)
    img = draw_glossy_shape(img, shield, (48, 196, 236, 255), (14, 78, 138, 255), (210, 248, 255, 235), 160)

    check = Image.new("L", (size, size), 0)
    cd = ImageDraw.Draw(check)
    cd.line([(164, 266), (232, 336), (356, 182)], fill=255, width=48, joint="curve")
    img = draw_glossy_shape(img, check, (116, 255, 198, 255), (16, 184, 118, 255), (240, 255, 248, 240), 160)
    return add_drop_shadow(img)


def draw_orb_badge(size, top_col, bot_col, symbol_fn):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    orb = Image.new("L", (size, size), 0)
    ImageDraw.Draw(orb).ellipse([48, 48, size - 48, size - 48], fill=255)
    img = draw_glossy_shape(img, orb, top_col, bot_col, (255, 255, 255, 230), 165)

    sym = Image.new("L", (size, size), 0)
    symbol_fn(ImageDraw.Draw(sym), size)
    img = draw_glossy_shape(img, sym, (255, 255, 255, 255), (220, 238, 245, 255), (255, 255, 255, 255), 140)
    return add_drop_shadow(img)


def draw_icon_play(size=512):
    return draw_orb_badge(
        size,
        (62, 238, 178, 255),
        (12, 138, 96, 255),
        lambda d, s: d.polygon([(196, 148), (372, 256), (196, 364)], fill=255),
    )


def draw_icon_pause(size=512):
    def sym(d, s):
        d.rounded_rectangle([168, 152, 232, 360], radius=18, fill=255)
        d.rounded_rectangle([280, 152, 344, 360], radius=18, fill=255)
    return draw_orb_badge(size, (255, 210, 74, 255), (212, 122, 14, 255), sym)


def draw_icon_retry(size=512):
    def sym(d, s):
        d.arc([136, 136, s - 136, s - 136], start=35, end=315, fill=255, width=42)
        d.polygon([(332, 118), (394, 214), (288, 206)], fill=255)
    return draw_orb_badge(size, (76, 198, 255, 255), (20, 96, 196, 255), sym)


def draw_icon_stop(size=512):
    return draw_orb_badge(
        size,
        (255, 108, 118, 255),
        (182, 28, 48, 255),
        lambda d, s: d.rounded_rectangle([170, 170, 342, 342], radius=24, fill=255),
    )


def draw_icon_file(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    doc = Image.new("L", (size, size), 0)
    dd = ImageDraw.Draw(doc)
    dd.polygon([(104, 54), (316, 54), (408, 146), (408, 458), (104, 458)], fill=255)
    img = draw_glossy_shape(img, doc, (248, 252, 255, 255), (186, 206, 224, 255), (255, 255, 255, 235), 140)
    # Folded corner
    fold = Image.new("L", (size, size), 0)
    ImageDraw.Draw(fold).polygon([(316, 54), (408, 146), (316, 146)], fill=255)
    img = draw_glossy_shape(img, fold, (164, 216, 230, 255), (96, 152, 176, 255), (240, 255, 255, 200), 110)
    d = ImageDraw.Draw(img)
    for idx, y in enumerate((206, 266, 326, 386)):
        w_end = 356 if idx < 3 else 284
        d.rounded_rectangle([152, y, w_end, y + 24], radius=12, fill=(28, 158, 172, 210))
    return add_drop_shadow(img)


def draw_icon_drive(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    top_plate = Image.new("L", (size, size), 0)
    ImageDraw.Draw(top_plate).polygon([(112, 134), (400, 134), (456, 286), (56, 286)], fill=255)
    img = draw_glossy_shape(img, top_plate, (236, 244, 252, 255), (150, 172, 192, 255), (255, 255, 255, 230), 150)

    front = rounded_rect_mask((size, size), [56, 268, 456, 388], 28)
    img = draw_glossy_shape(img, front, (124, 148, 168, 255), (56, 76, 94, 255), (220, 236, 248, 210), 115)

    # Lumon glowing teal status LED & vent bar
    led = Image.new("L", (size, size), 0)
    ImageDraw.Draw(led).ellipse([364, 304, 412, 352], fill=255)
    img = draw_glossy_shape(img, led, (110, 255, 234, 255), (14, 186, 164, 255), (240, 255, 255, 255), 180)
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([96, 316, 294, 340], radius=12, fill=(22, 42, 58, 230))
    return add_drop_shadow(img)


def draw_icon_bin(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    # Lumon MDR Bin with glowing cyan slot
    outer = rounded_rect_mask((size, size), [54, 132, 458, 422], 38)
    img = draw_glossy_shape(img, outer, (46, 198, 206, 255), (14, 86, 114, 255), (210, 255, 255, 230), 155)
    slot = rounded_rect_mask((size, size), [96, 174, 416, 258], 20)
    img = draw_glossy_shape(img, slot, (12, 44, 62, 255), (4, 22, 34, 255), (120, 248, 242, 190), 70)
    # Glowing indicator bar inside bin
    bar = rounded_rect_mask((size, size), [124, 326, 388, 368], 18)
    img = draw_glossy_shape(img, bar, (124, 255, 226, 255), (24, 196, 168, 255), (240, 255, 255, 230), 150)
    return add_drop_shadow(img)


def draw_icon_settings(size=512):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    gear = Image.new("L", (size, size), 0)
    gd = ImageDraw.Draw(gear)
    cx = cy = size // 2
    for i in range(8):
        ang = i * math.pi / 4
        x = cx + math.cos(ang) * 168
        y = cy + math.sin(ang) * 168
        gd.ellipse([x - 42, y - 42, x + 42, y + 42], fill=255)
    gd.ellipse([cx - 154, cy - 154, cx + 154, cy + 154], fill=255)
    gd.ellipse([cx - 68, cy - 68, cx + 68, cy + 68], fill=0)
    img = draw_glossy_shape(img, gear, (214, 232, 246, 255), (84, 118, 148, 255), (255, 255, 255, 235), 155)
    return add_drop_shadow(img)


def draw_icon_about(size=512):
    def sym(d, s):
        d.ellipse([226, 134, 286, 194], fill=255)
        d.rounded_rectangle([226, 224, 286, 378], radius=24, fill=255)
    return draw_orb_badge(size, (74, 182, 255, 255), (18, 76, 178, 255), sym)


def draw_icon_error(size=512):
    def sym(d, s):
        d.rounded_rectangle([228, 132, 284, 294], radius=22, fill=255)
        d.ellipse([226, 326, 286, 386], fill=255)
    return draw_orb_badge(size, (255, 102, 108, 255), (186, 22, 42, 255), sym)


def draw_icon_done(size=512):
    def sym(d, s):
        d.line([(158, 266), (228, 336), (362, 178)], fill=255, width=48, joint="curve")
    return draw_orb_badge(size, (68, 236, 172, 255), (14, 142, 92, 255), sym)


def generate_social_preview(app_icon: Image.Image, folder_icon: Image.Image, bin_icon: Image.Image):
    w, h = 1280, 640
    bg = diagonal_gradient((w, h), (9, 25, 38, 255), (6, 48, 62, 255))
    draw = ImageDraw.Draw(bg)

    # Subtle Lumon CRT scanlines + radial cyan glow
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse([660, -60, 1340, 560], fill=(32, 212, 196, 52))
    gd.ellipse([-120, 260, 480, 760], fill=(245, 178, 48, 34))
    glow = glow.filter(ImageFilter.GaussianBlur(95))
    bg = Image.alpha_composite(bg, glow)
    draw = ImageDraw.Draw(bg)

    for y in range(0, h, 8):
        draw.line([(0, y), (w, y)], fill=(120, 240, 240, 10), width=1)

    # Crisp glass frame card
    card = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    cd = ImageDraw.Draw(card)
    cd.rounded_rectangle([42, 42, w - 42, h - 42], radius=28, fill=(10, 28, 42, 145), outline=(86, 218, 214, 95), width=2)
    bg = Image.alpha_composite(bg, card)
    draw = ImageDraw.Draw(bg)

    # Left branding column
    icon_sm = app_icon.resize((124, 124), Image.Resampling.LANCZOS)
    bg.alpha_composite(icon_sm, (88, 96))

    title_font = load_font(74, bold=True)
    sub_font = load_font(28, bold=False)
    pill_font = load_font(20, bold=True)
    mono_font = load_font(19, bold=True, mono=True)

    draw.text((236, 102), "MACROCOPY", font=title_font, fill=(242, 252, 255, 255))
    draw.text((238, 188), "Blazing-Fast Native File Copy & One-Way Sync", font=sub_font, fill=(154, 218, 224, 255))

    # Feature pills
    pills = ["RUST + GPUI", "120 FPS GPU", "BLAKE3 VERIFY", "PORTABLE EXE", "GPL-3.0"]
    px_cursor = 88
    for label in pills:
        tw = draw.textbbox((0, 0), label, font=pill_font)[2]
        pw = tw + 34
        draw.rounded_rectangle([px_cursor, 278, px_cursor + pw, 318], radius=14, fill=(18, 66, 86, 210), outline=(66, 224, 214, 145), width=2)
        draw.text((px_cursor + 17, 286), label, font=pill_font, fill=(214, 252, 250, 255))
        px_cursor += pw + 12

    # Right visual showcase: XP folder -> glowing MDR data stream -> Lumon Bin + live throughput graph
    panel = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    pd = ImageDraw.Draw(panel)
    pd.rounded_rectangle([88, 356, w - 88, 560], radius=20, fill=(7, 22, 34, 215), outline=(62, 186, 198, 110), width=2)
    bg = Image.alpha_composite(bg, panel)
    draw = ImageDraw.Draw(bg)

    f_img = folder_icon.resize((128, 128), Image.Resampling.LANCZOS)
    b_img = bin_icon.resize((128, 128), Image.Resampling.LANCZOS)
    bg.alpha_composite(f_img, (124, 392))
    bg.alpha_composite(b_img, (620, 392))

    # Glowing streaming macrodata digits between folder and bin
    stream_nums = [("04", 276, 408), ("88", 342, 434), ("19", 408, 404), ("73", 472, 436), ("42", 536, 410)]
    for txt, sx, sy in stream_nums:
        draw.rounded_rectangle([sx - 8, sy - 6, sx + 44, sy + 28], radius=8, fill=(24, 126, 140, 120), outline=(92, 246, 232, 160), width=1)
        draw.text((sx + 2, sy), txt, font=mono_font, fill=(170, 255, 248, 255))

    # Progress bar under stream
    draw.rounded_rectangle([274, 486, 594, 504], radius=9, fill=(18, 52, 72, 255))
    draw.rounded_rectangle([274, 486, 514, 504], radius=9, fill=(44, 232, 210, 255))
    draw.text((276, 514), "VERIFIED BLAKE3  •  2.48 GB/s  •  MDR BIN 04", font=mono_font, fill=(134, 232, 224, 235))

    # Mini animated throughput chart on right side
    chart_x0, chart_y0, chart_x1, chart_y1 = 790, 386, 1152, 530
    draw.rounded_rectangle([chart_x0, chart_y0, chart_x1, chart_y1], radius=14, fill=(10, 34, 48, 235), outline=(44, 148, 162, 110), width=1)
    pts = []
    vals = [0.22, 0.48, 0.64, 0.72, 0.68, 0.81, 0.86, 0.79, 0.91, 0.94, 0.88, 0.96, 0.92]
    for i, v in enumerate(vals):
        px = chart_x0 + 16 + i * ((chart_x1 - chart_x0 - 32) / (len(vals) - 1))
        py = chart_y1 - 18 - v * (chart_y1 - chart_y0 - 44)
        pts.append((px, py))
    poly = [(pts[0][0], chart_y1 - 14)] + pts + [(pts[-1][0], chart_y1 - 14)]
    area = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(area).polygon(poly, fill=(40, 224, 206, 72))
    bg = Image.alpha_composite(bg, area)
    draw = ImageDraw.Draw(bg)
    draw.line(pts, fill=(84, 252, 232, 255), width=4, joint="curve")
    draw.text((chart_x0 + 16, chart_y0 + 10), "THROUGHPUT  2.48 GB/s", font=mono_font, fill=(176, 252, 246, 255))

    out_path = BRANDING_DIR / "social-preview.png"
    bg.convert("RGB").save(out_path, format="PNG", optimize=True)
    return out_path


def main():
    app_icon = draw_app_icon(512)
    app_icon.save(BRANDING_DIR / "app-icon.png", format="PNG", optimize=True)
    app_icon.save(
        BRANDING_DIR / "macrocopy.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )

    generators = {
        "copy": draw_icon_copy,
        "move": draw_icon_move,
        "sync": draw_icon_sync,
        "verify": draw_icon_verify,
        "play": draw_icon_play,
        "pause": draw_icon_pause,
        "retry": draw_icon_retry,
        "stop": draw_icon_stop,
        "folder": lambda s: draw_xp_folder(s, True),
        "file": draw_icon_file,
        "drive": draw_icon_drive,
        "bin": draw_icon_bin,
        "settings": draw_icon_settings,
        "about": draw_icon_about,
        "error": draw_icon_error,
        "done": draw_icon_done,
    }

    rendered = {}
    for name, fn in generators.items():
        hi = fn(512)
        rendered[name] = hi
        icon_128 = hi.resize((128, 128), Image.Resampling.LANCZOS)
        icon_128.save(ICONS_DIR / f"{name}.png", format="PNG", optimize=True)

    # Preview contact sheet of all 16 sliced icons
    sheet = Image.new("RGBA", (4 * 160 + 40, 4 * 160 + 40), (14, 28, 40, 255))
    for idx, (name, hi) in enumerate(rendered.items()):
        r, c = divmod(idx, 4)
        tile = hi.resize((112, 112), Image.Resampling.LANCZOS)
        sheet.alpha_composite(tile, (44 + c * 160, 44 + r * 160))
    sheet.save(ICONS_DIR / "icons-preview-sheet.png", format="PNG", optimize=True)

    generate_social_preview(app_icon, rendered["folder"], rendered["bin"])
    print(f"Generated app-icon.png, macrocopy.ico, social-preview.png, and {len(rendered)} sliced GUI icons.")


if __name__ == "__main__":
    main()
