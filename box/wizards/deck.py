"""OSCAR's Deck Wizard engine: a deck spec (JSON) -> PPTX + PDF + page images + a report.

    python3 deck.py spec.json out/

Layouts: title, statement, points, columns, numbers, quote, chart, closing.
Text is measured with the real fonts and fitted to its box; anything that still doesn't fit,
runs off a page or overlaps is reported, never hidden.
"""
import io
import json
import os
import sys

from pptx.oxml.ns import qn
from pptx import Presentation
from pptx.dml.color import RGBColor
from pptx.enum.shapes import MSO_SHAPE
from pptx.enum.text import MSO_ANCHOR, PP_ALIGN
from pptx.util import Pt

sys.path.insert(0, os.path.dirname(__file__))
import check  # noqa: E402
import house  # noqa: E402

W, H = 960.0, 540.0  # 16:9 in points
SIDE, TOP = 64.0, 52.0
MAX_POINTS = 4
LAYOUTS = ("title", "statement", "points", "columns", "numbers", "quote", "chart", "closing")


class Deck:
    def __init__(self, spec):
        self.spec = spec
        self.t = house.theme(spec.get("theme"))
        self.prs = Presentation()
        self.prs.slide_width = Pt(W)
        self.prs.slide_height = Pt(H)
        self.blank = self.prs.slide_layouts[6]
        self.fit_problems = []
        self.n = 0

    # ---- drawing helpers ----
    def rgb(self, key):
        return RGBColor.from_string(self.t.get(key, key))

    def background(self, slide, key="bg"):
        fill = slide.background.fill
        fill.solid()
        fill.fore_color.rgb = self.rgb(key)

    def rect(self, slide, x, y, w, h, key, shape=MSO_SHAPE.RECTANGLE):
        s = slide.shapes.add_shape(shape, Pt(x), Pt(y), Pt(w), Pt(h))
        s.fill.solid()
        s.fill.fore_color.rgb = self.rgb(key)
        s.line.fill.background()
        s.shadow.inherit = False
        # Fill and line are set above; the theme style would still add a shadow in LibreOffice.
        style = s._element.find(qn("p:style"))
        if style is not None:
            s._element.remove(style)
        return s

    def text(self, slide, text, x, y, w, h, family, largest, smallest=None, color="ink", bold=False,
             italic=False, anchor=MSO_ANCHOR.TOP, align=PP_ALIGN.LEFT, spacing=1.15, caps=False, tracking=0, what=""):
        """A text box fitted to its frame. Returns the size used."""
        if not text:
            return largest
        if caps:
            text = text.upper()
        smallest = smallest or largest
        size, lines, fits = house.fit(text, self.t[family], w, h, largest, smallest, spacing, bold, italic)
        if not fits:
            self.fit_problems.append("slide %d: %s is too long for its space; shorten it" % (self.n, what or "text"))
        box = slide.shapes.add_textbox(Pt(x), Pt(y), Pt(w), Pt(h))
        tf = box.text_frame
        tf.word_wrap = True
        tf.auto_size = None
        tf.margin_left = tf.margin_right = tf.margin_top = tf.margin_bottom = 0
        tf.vertical_anchor = anchor
        for i, para in enumerate(text.split("\n")):
            p = tf.paragraphs[0] if i == 0 else tf.add_paragraph()
            p.alignment = align
            p.line_spacing = spacing
            r = p.add_run()
            r.text = para
            f = r.font
            f.name = self.t[family]
            f.size = Pt(size)
            f.bold = bold
            f.italic = italic
            f.color.rgb = self.rgb(color)
            if tracking:
                r._r.get_or_add_rPr().set("spc", str(int(tracking * 100)))
        return size

    def footer(self, slide):
        title = self.spec.get("title", "")
        self.text(slide, title, SIDE, H - 34, 600, 14, "body", 9, color="muted", what="footer")
        self.text(slide, "%d" % self.n, W - SIDE - 60, H - 34, 60, 14, "mono", 9, color="muted", align=PP_ALIGN.RIGHT)

    def heading(self, slide, s):
        self.text(slide, s.get("title", ""), SIDE, TOP, W - 2 * SIDE, 64, "display", 30, 22, bold=True,
                  anchor=MSO_ANCHOR.BOTTOM, what="the title")
        self.rect(slide, SIDE, TOP + 76, 36, 3, "accent")

    # ---- layouts ----
    def title(self, slide, s, closing=False):
        dawn = self.spec.get("theme") == "dawnlight"
        if dawn:
            self.background(slide, "accent")
            sun = self.rect(slide, W - 230, -110, 330, 330, "sun", MSO_SHAPE.OVAL)
            self.rect(slide, SIDE, 318, 48, 4, "sky")
            ink, muted = "bg", "sky"
        else:
            self.background(slide)
            self.rect(slide, SIDE, 318, 48, 4, "accent")
            ink, muted = "ink", "muted"
        self.text(slide, s.get("title", ""), SIDE, 120, 720, 180, "display", 54 if not closing else 46, 30,
                  color=ink, bold=True, anchor=MSO_ANCHOR.BOTTOM, spacing=1.05, what="the title")
        self.text(slide, s.get("subtitle", "") or s.get("text", ""), SIDE, 340, 680, 100, "body", 20, 14,
                  color=muted, what="the subtitle")
        by = s.get("by") or (self.spec.get("author", "") if not closing else "")
        if by:
            self.text(slide, by, SIDE, H - 70, 500, 18, "mono", 11, color=muted, caps=True, tracking=1.5)

    def statement(self, slide, s):
        self.background(slide)
        self.text(slide, s.get("title", ""), SIDE, 96, 700, 20, "body", 12, color="accent", bold=True, caps=True,
                  tracking=2, what="the kicker")
        self.text(slide, s.get("text", ""), SIDE, 132, W - 2 * SIDE - 80, 300, "display", 40, 24, bold=True,
                  spacing=1.1, what="the statement")
        self.footer(slide)

    def _cells(self, n, top, height):
        gap = 28.0
        if n == 4:
            cw = (W - 2 * SIDE - gap) / 2
            ch = (height - gap) / 2
            return [(SIDE + (i % 2) * (cw + gap), top + (i // 2) * (ch + gap), cw, ch) for i in range(4)]
        cw = (W - 2 * SIDE - (n - 1) * gap) / n
        return [(SIDE + i * (cw + gap), top, cw, height) for i in range(n)]

    def points(self, slide, s, numbered=True):
        self.background(slide)
        self.heading(slide, s)
        items = s.get("points") or [c.get("heading", "") + (": " if c.get("heading") else "") + c.get("text", "")
                                    for c in s.get("columns", [])]
        items = [i for i in items if str(i).strip()][:MAX_POINTS]
        if not items:
            return
        cells = self._cells(len(items), 172, 300)
        for i, (item, (x, y, w, h)) in enumerate(zip(items, cells), 1):
            head, detail = house.split_point(str(item))
            cy = y
            if numbered:
                self.text(slide, "%02d" % i, x, cy, w, 30, "mono", 16, color="accent", bold=True)
                cy += 34
            else:
                self.rect(slide, x, cy, w, 2, "rule")
                cy += 14
            if head:
                hs = self.text(slide, head, x, cy, w, 56, "display", 20, 15, bold=True, spacing=1.1,
                               what="point %d's heading" % i)
                lines = len(house.wrap(head, self.t["display"], hs, w * 0.97, True))
                cy += lines * hs * 1.1 + 8
            self.text(slide, detail, x, cy, w, y + h - cy, "body", 16 if head else 19, 12, color="ink" if not head else "muted",
                      spacing=1.25, what="point %d" % i)
        self.footer(slide)

    def numbers(self, slide, s):
        self.background(slide)
        self.heading(slide, s)
        stats = (s.get("numbers") or [])[:MAX_POINTS]
        if not stats:
            return
        n, gap = len(stats), 28.0
        cw = (W - 2 * SIDE - (n - 1) * gap) / n
        cells = [(SIDE + i * (cw + gap), 190, cw, 220) for i in range(n)]
        for i, (stat, (x, y, w, h)) in enumerate(zip(stats, cells), 1):
            self.text(slide, str(stat.get("value", "")), x, y, w, 80, "display", 60, 32, color="accent", bold=True,
                      anchor=MSO_ANCHOR.BOTTOM, spacing=1.0, what="number %d" % i)
            self.rect(slide, x, y + 92, 28, 2, "rule")
            self.text(slide, str(stat.get("label", "")), x, y + 106, w, 100, "body", 16, 12, color="muted",
                      spacing=1.25, what="number %d's label" % i)
        if s.get("text"):
            self.text(slide, s["text"], SIDE, 430, W - 2 * SIDE, 50, "body", 14, 11, color="muted", what="the note")
        self.footer(slide)

    def quote(self, slide, s):
        self.background(slide, "surface")
        self.text(slide, "“", SIDE, 40, 120, 140, "display", 140, color="accent", bold=True, spacing=1.0)
        self.text(slide, s.get("quote") or s.get("text", ""), SIDE + 40, 170, W - 2 * SIDE - 120, 230, "display", 34, 20,
                  italic=True, spacing=1.15, what="the quote")
        if s.get("by"):
            self.text(slide, "— " + s["by"], SIDE + 40, 420, 600, 24, "body", 15, color="muted")
        self.footer(slide)

    def chart(self, slide, s):
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        from matplotlib import font_manager

        self.background(slide)
        self.heading(slide, s)
        c = s.get("chart") or {}
        labels = [str(l) for l in c.get("labels", [])][:12]
        series = c.get("series") or [{"name": "", "values": c.get("values", [])}]
        if not labels or not series:
            self.fit_problems.append("slide %d: the chart has no data" % self.n)
            return
        font_manager.fontManager.addfont(house.font_file(self.t["body"]))
        plt.rcParams["font.family"] = font_manager.FontProperties(fname=house.font_file(self.t["body"])).get_name()
        fig, ax = plt.subplots(figsize=(8.3, 3.4), dpi=200)
        fig.patch.set_facecolor("#" + self.t["bg"])
        ax.set_facecolor("#" + self.t["bg"])
        colours = ["#" + self.t["accent"], "#" + self.t["accent2"], "#" + self.t["muted"]]
        kind = c.get("type", "bar")
        n = len(series)
        for k, ser in enumerate(series[:3]):
            vals = [float(v) for v in ser.get("values", [])][: len(labels)]
            xs = range(len(vals))
            if kind == "line":
                ax.plot(list(xs), vals, color=colours[k], linewidth=2.5, marker="o", label=ser.get("name", ""))
            else:
                wbar = 0.8 / n
                ax.bar([x - 0.4 + wbar * (k + 0.5) for x in xs], vals, width=wbar * 0.9, color=colours[k], label=ser.get("name", ""))
        ax.set_xticks(range(len(labels)))
        ax.set_xticklabels(labels)
        for side in ("top", "right", "left"):
            ax.spines[side].set_visible(False)
        ax.spines["bottom"].set_color("#" + self.t["rule"])
        ax.tick_params(colors="#" + self.t["muted"], labelsize=10, length=0)
        ax.yaxis.grid(True, color="#" + self.t["rule"], linewidth=0.8)
        ax.set_axisbelow(True)
        if n > 1:
            ax.legend(frameon=False, labelcolor="#" + self.t["ink"], fontsize=10)
        fig.tight_layout()
        buf = io.BytesIO()
        fig.savefig(buf, format="png", facecolor=fig.get_facecolor())
        plt.close(fig)
        buf.seek(0)
        slide.shapes.add_picture(buf, Pt(SIDE), Pt(150), Pt(W - 2 * SIDE), Pt((W - 2 * SIDE) * 3.4 / 8.3))
        if s.get("text"):
            self.text(slide, s["text"], SIDE, 470, W - 2 * SIDE, 30, "body", 13, 10, color="muted", what="the caption")
        self.footer(slide)

    def build(self):
        for s in self.spec.get("slides", []):
            self.n += 1
            layout = s.get("layout", "points")
            if layout not in LAYOUTS:
                layout = "points"
            slide = self.prs.slides.add_slide(self.blank)
            if layout in ("title", "closing"):
                self.title(slide, s, closing=layout == "closing")
            elif layout == "statement":
                self.statement(slide, s)
            elif layout == "columns":
                self.points(slide, s, numbered=False)
            elif layout == "numbers":
                self.numbers(slide, s)
            elif layout == "quote":
                self.quote(slide, s)
            elif layout == "chart":
                self.chart(slide, s)
            else:
                self.points(slide, s)
            if s.get("notes"):
                slide.notes_slide.notes_text_frame.text = s["notes"]


def lint(spec):
    """Problems with the spec itself, so the model fixes them before anything is drawn."""
    problems = []
    slides = spec.get("slides") or []
    if not slides:
        problems.append("the deck has no slides")
    for i, s in enumerate(slides, 1):
        pts = s.get("points") or []
        if len(pts) > MAX_POINTS:
            problems.append("slide %d has %d points; keep at most %d (split it, or make it columns or numbers)" % (i, len(pts), MAX_POINTS))
        if len(s.get("columns") or []) > 3:
            problems.append("slide %d has more than 3 columns" % i)
    return problems


def main(spec_path, out):
    spec = json.load(open(spec_path, encoding="utf-8"))
    os.makedirs(out, exist_ok=True)
    report = {"kind": "deck", "problems": lint(spec), "files": []}
    for s in spec.get("slides") or []:
        if len(s.get("points") or []) > MAX_POINTS:
            s["points"] = s["points"][:MAX_POINTS]
    deck = Deck(spec)
    deck.build()
    name = house.slug(spec.get("title"))
    pptx = os.path.join(out, name + ".pptx")
    deck.prs.save(pptx)
    pdf = check.to_pdf(pptx, out)
    pages = check.render(pdf, os.path.join(out, "preview"), dpi=72)
    count, problems = check.inspect(pdf, pages)
    report["problems"] += deck.fit_problems + problems
    report["pages"] = count
    report["files"] = [os.path.basename(pptx), os.path.basename(pdf)]
    report["preview"] = ["preview/" + os.path.basename(p) for p in pages]
    json.dump(report, open(os.path.join(out, "report.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
