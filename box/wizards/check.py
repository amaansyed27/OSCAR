"""Renders a wizard's output to page images and checks them before anyone sees them:
empty pages, text running off the page, and text blocks that overlap."""
import glob
import os
import re
import shutil
import subprocess
import xml.etree.ElementTree as ET

from PIL import Image, ImageStat


def to_pdf(path, out_dir):
    """Office file -> PDF with LibreOffice (headless). Returns the PDF's path."""
    os.makedirs(out_dir, exist_ok=True)
    profile = "file:///tmp/lo-profile-%d" % os.getpid()
    subprocess.run(
        ["soffice", "-env:UserInstallation=" + profile, "--headless", "--norestore",
         "--convert-to", "pdf", "--outdir", out_dir, path],
        check=True, capture_output=True, timeout=240,
    )
    shutil.rmtree("/tmp/lo-profile-%d" % os.getpid(), ignore_errors=True)
    pdf = os.path.join(out_dir, os.path.splitext(os.path.basename(path))[0] + ".pdf")
    if not os.path.exists(pdf):
        raise RuntimeError("LibreOffice made no PDF")
    return pdf


def render(pdf, out_dir, dpi=60, prefix="page"):
    """PDF -> page-1.png, page-2.png … Returns the paths in order."""
    os.makedirs(out_dir, exist_ok=True)
    subprocess.run(["pdftoppm", "-png", "-r", str(dpi), pdf, os.path.join(out_dir, prefix)], check=True, timeout=240)
    pages = glob.glob(os.path.join(out_dir, prefix + "-*.png"))
    pages.sort(key=lambda p: int(re.findall(r"-(\d+)\.png$", p)[0]))
    # Plain names: page-1.png, page-2.png.
    named = []
    for i, p in enumerate(pages, 1):
        n = os.path.join(out_dir, "%s-%d.png" % (prefix, i))
        if p != n:
            os.replace(p, n)
        named.append(n)
    return named


def _blocks(pdf):
    """Text blocks per page from poppler: [(page_w, page_h, [(x0, y0, x1, y1, text)])]."""
    xml = subprocess.run(["pdftotext", "-bbox-layout", pdf, "-"], capture_output=True, text=True, timeout=120).stdout
    xml = re.sub(r"<!DOCTYPE[^>]*>", "", xml)
    xml = re.sub(r'\sxmlns="[^"]+"', "", xml)
    root = ET.fromstring(xml)
    pages = []
    for page in root.iter("page"):
        w, h = float(page.get("width")), float(page.get("height"))
        blocks = []
        for b in page.iter("block"):
            words = [w_.text or "" for w_ in b.iter("word")]
            blocks.append((float(b.get("xMin")), float(b.get("yMin")), float(b.get("xMax")), float(b.get("yMax")), " ".join(words)))
        pages.append((w, h, blocks))
    return pages


def _overlap(a, b):
    x = max(0.0, min(a[2], b[2]) - max(a[0], b[0]))
    y = max(0.0, min(a[3], b[3]) - max(a[1], b[1]))
    return x * y


def inspect(pdf, images, margin=6.0, allow_blank=()):
    """Problems found on the rendered pages, as short sentences naming the page."""
    problems = []
    pages = _blocks(pdf)
    for i, (w, h, blocks) in enumerate(pages, 1):
        # Empty: no text and a nearly flat image.
        flat = False
        if i - 1 < len(images):
            stat = ImageStat.Stat(Image.open(images[i - 1]).convert("L"))
            flat = stat.stddev[0] < 2.0
        if not blocks and flat and i not in allow_blank:
            problems.append("page %d is empty" % i)
        for (x0, y0, x1, y1, text) in blocks:
            if x0 < -margin or y0 < -margin or x1 > w + margin or y1 > h + margin:
                problems.append("page %d: text runs off the page (“%s”)" % (i, text[:40]))
        for a in range(len(blocks)):
            for b in range(a + 1, len(blocks)):
                A, B = blocks[a], blocks[b]
                small = min((A[2] - A[0]) * (A[3] - A[1]), (B[2] - B[0]) * (B[3] - B[1])) or 1.0
                if _overlap(A, B) / small > 0.15:
                    problems.append("page %d: text overlaps (“%s” and “%s”)" % (i, A[4][:30], B[4][:30]))
    return len(pages), problems
