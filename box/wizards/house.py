"""House style for OSCAR's Doc and Deck Wizards: themes, the type scale, text measuring.

Every font here is open-licensed (SIL OFL) and installed in the OSCAR Box.
"""
import functools
import re
import subprocess

from PIL import ImageFont

# Each theme: colours, and the display, body and mono families.
THEMES = {
    # Warm paper, a serif display face, an oxblood accent. For essays, reports, briefs.
    "paper": {
        "bg": "F7F3EC", "surface": "EFE8DC", "ink": "1D1B18", "muted": "6B645A",
        "accent": "9A3B26", "accent2": "C9A227", "rule": "D8CFC0",
        "display": "EB Garamond", "body": "Inter", "mono": "JetBrains Mono",
        "dark": False,
    },
    # Near-black, a geometric display face, a cool teal. For pitches and product decks.
    "graphite": {
        "bg": "16181B", "surface": "202328", "ink": "F2F0EC", "muted": "9BA1A8",
        "accent": "7FD1C7", "accent2": "F2B880", "rule": "2E3238",
        "display": "Manrope", "body": "Inter", "mono": "JetBrains Mono",
        "dark": True,
    },
    # Clean white, one humanist family, a sage accent. For plans, notes, handouts.
    "field": {
        "bg": "FFFFFF", "surface": "F2F5F1", "ink": "1E2A22", "muted": "5E6B62",
        "accent": "59715C", "accent2": "D9A441", "rule": "DCE3DC",
        "display": "Source Sans 3", "body": "Source Sans 3", "mono": "JetBrains Mono",
        "dark": False,
    },
    # Dawnlight: the brand palette (blue, sky, sun, paper, ink, terracotta). The brand's own
    # faces are not open-licensed, so open stand-ins carry it: Manrope, Inter, DM Mono.
    "dawnlight": {
        "bg": "FCF8F5", "surface": "F3ECE4", "ink": "191B1D", "muted": "5C6168",
        "accent": "0E4490", "accent2": "C47855", "rule": "E4DCD2",
        "sky": "A8DAF9", "sun": "FFD12B",
        "display": "Manrope", "body": "Inter", "mono": "DM Mono",
        "dark": False,
    },
}
DEFAULT_THEME = "paper"


def theme(name):
    return THEMES.get((name or "").strip().lower(), THEMES[DEFAULT_THEME])


@functools.lru_cache(maxsize=None)
def font_file(family, bold=False, italic=False):
    """The installed file for a family, through fontconfig."""
    pattern = family + (":weight=bold" if bold else ":weight=regular") + (":slant=italic" if italic else "")
    try:
        return subprocess.run(["fc-match", "-f", "%{file}", pattern], capture_output=True, text=True, check=True).stdout.strip()
    except Exception:
        return "DejaVuSans.ttf"


@functools.lru_cache(maxsize=None)
def _font(family, size, bold, italic):
    # Measure at 10x for precision, then scale back.
    return ImageFont.truetype(font_file(family, bold, italic), int(size * 10))


def width(text, family, size, bold=False, italic=False):
    """Width of one line of text in points."""
    return _font(family, size, bold, italic).getlength(text) / 10.0


def wrap(text, family, size, box_width, bold=False, italic=False):
    """Lines of text as the renderer will wrap them, roughly: greedy, by words."""
    lines = []
    for para in text.split("\n"):
        words = para.split()
        if not words:
            lines.append("")
            continue
        line = words[0]
        for w in words[1:]:
            trial = line + " " + w
            if width(trial, family, size, bold, italic) <= box_width:
                line = trial
            else:
                lines.append(line)
                line = w
        lines.append(line)
    return lines


def fit(text, family, box_width, box_height, largest, smallest, spacing=1.15, bold=False, italic=False):
    """The largest size from `largest` down to `smallest` at which `text` fits the box.
    Returns (size, lines, fits). A word wider than the box never fits."""
    size = largest
    while True:
        lines = wrap(text, family, size, box_width * 0.97, bold, italic)
        too_wide = any(width(l, family, size, bold, italic) > box_width for l in lines)
        height = len(lines) * size * spacing
        if height <= box_height and not too_wide:
            return size, lines, True
        if size - 2 < smallest:
            return size, lines, False
        size -= 2


def slug(title):
    s = re.sub(r"[^A-Za-z0-9]+", "-", title or "").strip("-")
    return (s[:60] or "oscar").strip("-") or "oscar"


def split_point(text):
    """'Head: detail' or 'Head — detail' -> (head, detail); else ('', text)."""
    m = re.match(r"^\s*(.{2,60}?)\s*(?::|—|–| - )\s+(.+)$", text or "", re.S)
    if m:
        return m.group(1).strip(), m.group(2).strip()
    return "", (text or "").strip()
