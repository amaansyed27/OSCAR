"""OSCAR's Doc Wizard engine: a document spec (JSON) -> PDF (Typst), DOCX, Markdown and LaTeX
(.tex plus a PDF compiled with pdflatex), page images and a report.

    python3 doc.py spec.json out/

Spec: {title, subtitle?, author?, date?, theme?, formats?: [pdf, docx, md, tex], pages?,
       sections: [{heading, text, table?: {head: [...], rows: [[...]]}}]}
Section text is light Markdown: paragraphs, "- " bullets, "1. " numbers, "> " quotes,
"### " subheadings, **bold**, *italic*, `code`.
"""
import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
import check  # noqa: E402
import house  # noqa: E402

FORMATS = ("pdf", "docx", "md", "tex")


# ---- light Markdown -> blocks ----
def blocks(text):
    """[(kind, payload)] with kind in p, ul, ol, quote, h3."""
    out, para, items, kind = [], [], [], None

    def flush():
        nonlocal para, items, kind
        if para:
            out.append(("p", " ".join(para)))
        if items:
            out.append((kind, items))
        para, items, kind = [], [], None

    for raw in (text or "").splitlines():
        line = raw.strip()
        if not line:
            flush()
            continue
        m_ul = re.match(r"^[-*•]\s+(.*)$", line)
        m_ol = re.match(r"^\d+[.)]\s+(.*)$", line)
        if line.startswith("### ") or line.startswith("## "):
            flush()
            out.append(("h3", line.lstrip("#").strip()))
        elif line.startswith(">"):
            flush()
            out.append(("quote", line.lstrip("> ").strip()))
        elif m_ul or m_ol:
            k = "ul" if m_ul else "ol"
            if para or (kind and kind != k):
                flush()
            kind = k
            items.append((m_ul or m_ol).group(1))
        else:
            if items:
                flush()
            para.append(line)
    flush()
    return out


INLINE = re.compile(r"(\*\*[^*]+\*\*|\*[^*\s][^*]*\*|`[^`]+`)")


def runs(text):
    """Inline pieces: [(text, style)] with style in '', b, i, code."""
    out = []
    for piece in INLINE.split(text):
        if not piece:
            continue
        if piece.startswith("**") and piece.endswith("**"):
            out.append((piece[2:-2], "b"))
        elif piece.startswith("`"):
            out.append((piece[1:-1], "code"))
        elif piece.startswith("*") and piece.endswith("*") and len(piece) > 2:
            out.append((piece[1:-1], "i"))
        else:
            out.append((piece, ""))
    return out


# ---- Typst ----
def ty_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def ty_inline(text):
    parts = []
    for t, style in runs(text):
        if style == "b":
            parts.append("strong(%s)" % ty_str(t))
        elif style == "i":
            parts.append("emph(%s)" % ty_str(t))
        elif style == "code":
            parts.append("raw(%s)" % ty_str(t))
        else:
            parts.append(ty_str(t))
    return "[#(" + (" + ".join(parts) if parts else '""') + ")]"


def typst(spec, t, fit=0):
    """fit 0..3 tightens type, margins and spacing step by step, to meet a page limit."""
    dark = t["dark"]
    size, mx, my = 10.5 - 0.5 * fit, 2.3 - 0.25 * fit, 2.4 - 0.35 * fit
    space, above, title = 1.15 - 0.1 * fit, 1.9 - 0.35 * fit, 30 - 3 * fit
    # Documents are read on paper: a dark theme keeps its accents on a light page.
    bg = "FFFFFF" if dark else t["bg"]
    ink = "1D1F22" if dark else t["ink"]
    muted = "5C6168" if dark else t["muted"]
    accent = "1F7A70" if dark else t["accent"]
    L = []
    L.append('#set document(title: %s)' % ty_str(spec.get("title", "")))
    L.append('#set page(paper: "a4", margin: (x: %.2fcm, top: %.2fcm, bottom: %.2fcm), fill: rgb("#%s"), '
             'footer: context [#set text(size: 8pt, fill: rgb("#%s"), font: "%s"); #h(1fr) #counter(page).display()])'
             % (mx, my, my, bg, muted, t["mono"]))
    L.append('#set text(font: "%s", size: %.1fpt, fill: rgb("#%s"), lang: "en")' % (t["body"], size, ink))
    L.append('#set par(leading: 0.72em, spacing: %.2fem, justify: false)' % space)
    L.append('#show heading.where(level: 1): it => block(above: %.2fem, below: 0.9em)[#set text(font: "%s", size: 17pt, weight: "bold", fill: rgb("#%s")); #it.body]'
             % (above, t["display"], accent))
    L.append('#show heading.where(level: 2): it => block(above: 1.4em, below: 0.6em)[#set text(font: "%s", size: 12.5pt, weight: "bold"); #it.body]'
             % t["display"])
    L.append('#show quote: it => block(inset: (left: 14pt, y: 4pt), stroke: (left: 2.5pt + rgb("#%s")))[#set text(style: "italic", fill: rgb("#%s")); #it.body]'
             % (accent, muted))
    L.append('#set list(marker: text(fill: rgb("#%s"))[•], indent: 4pt, body-indent: 8pt)' % accent)
    L.append('#set enum(indent: 4pt, body-indent: 8pt)')
    L.append('#set table(stroke: none, inset: (x: 8pt, y: 6pt), fill: (_, y) => if y == 0 { rgb("#%s") })'
             % ("ECEEF0" if dark else t["surface"]))
    # Title block.
    L.append('#block(below: %.2fem)[' % (2.2 - 0.4 * fit))
    L.append('  #text(font: "%s", size: %dpt, weight: "bold", fill: rgb("#%s"))%s' % (t["display"], title, ink, ty_inline(spec.get("title", ""))))
    if spec.get("subtitle"):
        L.append('  #v(-4pt)\n  #text(size: 13pt, fill: rgb("#%s"))%s' % (muted, ty_inline(spec["subtitle"])))
    L.append('  #v(8pt)\n  #box(width: 36pt, height: 3pt, fill: rgb("#%s"))' % accent)
    meta = " · ".join(x for x in (spec.get("author", ""), spec.get("date", "")) if x)
    if meta:
        L.append('  #v(6pt)\n  #text(font: "%s", size: 8.5pt, fill: rgb("#%s"))[#upper(%s)]' % (t["mono"], muted, ty_str(meta)))
    L.append(']')
    for sec in spec.get("sections", []):
        if sec.get("heading"):
            L.append('#heading(level: 1)%s' % ty_inline(sec["heading"]))
        for kind, payload in blocks(sec.get("text", "")):
            if kind == "p":
                L.append('#par%s' % ty_inline(payload))
            elif kind == "h3":
                L.append('#heading(level: 2)%s' % ty_inline(payload))
            elif kind == "quote":
                L.append('#quote(block: true)%s' % ty_inline(payload))
            elif kind in ("ul", "ol"):
                fn = "list" if kind == "ul" else "enum"
                L.append('#%s(%s)' % (fn, ", ".join(ty_inline(i) for i in payload)))
        tb = sec.get("table")
        if tb and tb.get("head"):
            cols = len(tb["head"])
            cells = ['text(weight: "bold")%s' % ty_inline(str(h)) for h in tb["head"]]
            for row in tb.get("rows", []):
                row = (list(row) + [""] * cols)[:cols]
                cells += [ty_inline(str(c)) for c in row]
            L.append('#block(above: 1em, below: 1em)[#table(columns: %d, %s)]' % (cols, ", ".join(cells)))
    return "\n".join(L) + "\n"


# ---- DOCX ----
def docx(spec, t, path):
    from docx import Document
    from docx.enum.text import WD_ALIGN_PARAGRAPH  # noqa: F401
    from docx.oxml import OxmlElement
    from docx.oxml.ns import qn
    from docx.shared import Pt, RGBColor, Cm

    dark = t["dark"]
    ink = RGBColor.from_string("1D1F22" if dark else t["ink"])
    muted = RGBColor.from_string("5C6168" if dark else t["muted"])
    accent = RGBColor.from_string("1F7A70" if dark else t["accent"])
    d = Document()
    for s in d.sections:
        s.page_width, s.page_height = Cm(21), Cm(29.7)
        s.left_margin = s.right_margin = Cm(2.3)
        s.top_margin = s.bottom_margin = Cm(2.4)

    def style(name, font, size, color, bold=False, before=0, after=6):
        st = d.styles[name]
        st.font.name = font
        st.element.rPr.rFonts.set(qn("w:eastAsia"), font)
        st.font.size = Pt(size)
        st.font.color.rgb = color
        st.font.bold = bold
        st.paragraph_format.space_before = Pt(before)
        st.paragraph_format.space_after = Pt(after)
        return st

    style("Normal", t["body"], 10.5, ink, after=7).paragraph_format.line_spacing = 1.2
    style("Title", t["display"], 30, ink, True, after=4)
    style("Subtitle", t["body"], 13, muted, after=14)
    style("Heading 1", t["display"], 17, accent, True, before=20, after=8)
    style("Heading 2", t["display"], 12.5, ink, True, before=14, after=5)
    style("Quote", t["body"], 10.5, muted).font.italic = True
    for name in ("List Bullet", "List Number"):
        style(name, t["body"], 10.5, ink, after=3)

    def add_runs(p, text):
        for piece, st in runs(text):
            r = p.add_run(piece)
            r.bold = st == "b"
            r.italic = st == "i"
            if st == "code":
                r.font.name = t["mono"]

    d.add_paragraph(spec.get("title", ""), style="Title")
    if spec.get("subtitle"):
        d.add_paragraph(spec["subtitle"], style="Subtitle")
    meta = " · ".join(x for x in (spec.get("author", ""), spec.get("date", "")) if x)
    if meta:
        p = d.add_paragraph()
        r = p.add_run(meta.upper())
        r.font.name, r.font.size, r.font.color.rgb = t["mono"], Pt(8.5), muted
    for sec in spec.get("sections", []):
        if sec.get("heading"):
            d.add_heading(sec["heading"], level=1)
        for kind, payload in blocks(sec.get("text", "")):
            if kind == "p":
                add_runs(d.add_paragraph(), payload)
            elif kind == "h3":
                d.add_heading(payload, level=2)
            elif kind == "quote":
                add_runs(d.add_paragraph(style="Quote"), payload)
            else:
                for item in payload:
                    add_runs(d.add_paragraph(style="List Bullet" if kind == "ul" else "List Number"), item)
        tb = sec.get("table")
        if tb and tb.get("head"):
            cols = len(tb["head"])
            table = d.add_table(rows=1, cols=cols)
            for i, h in enumerate(tb["head"]):
                cell = table.rows[0].cells[i]
                cell.text = ""
                r = cell.paragraphs[0].add_run(str(h))
                r.bold = True
                shade = OxmlElement("w:shd")
                shade.set(qn("w:val"), "clear")
                shade.set(qn("w:fill"), "ECEEF0" if dark else t["surface"])
                cell._tc.get_or_add_tcPr().append(shade)
            for row in tb.get("rows", []):
                cells = table.add_row().cells
                for i, v in enumerate((list(row) + [""] * cols)[:cols]):
                    cells[i].text = str(v)
            d.add_paragraph()
    d.save(path)


# ---- Markdown ----
def markdown(spec):
    L = ["# " + spec.get("title", "")]
    if spec.get("subtitle"):
        L.append("\n_%s_" % spec["subtitle"])
    meta = " · ".join(x for x in (spec.get("author", ""), spec.get("date", "")) if x)
    if meta:
        L.append("\n" + meta)
    for sec in spec.get("sections", []):
        if sec.get("heading"):
            L.append("\n## " + sec["heading"])
        if sec.get("text"):
            L.append("\n" + sec["text"].strip())
        tb = sec.get("table")
        if tb and tb.get("head"):
            cols = len(tb["head"])
            L.append("\n| " + " | ".join(map(str, tb["head"])) + " |")
            L.append("|" + "---|" * cols)
            for row in tb.get("rows", []):
                L.append("| " + " | ".join(str(c) for c in (list(row) + [""] * cols)[:cols]) + " |")
    return "\n".join(L) + "\n"


# ---- LaTeX ----
TEX_ESC = {"\\": r"\textbackslash{}", "&": r"\&", "%": r"\%", "$": r"\$", "#": r"\#", "_": r"\_",
           "{": r"\{", "}": r"\}", "~": r"\textasciitilde{}", "^": r"\textasciicircum{}",
           "<": r"\textless{}", ">": r"\textgreater{}", "—": "---", "–": "--",
           # Spaces and hyphens models write that pdflatex has no glyph set up for.
           " ": r"\,", " ": r"\,", " ": "~", "‐": "-", "‑": "-"}
# Math the model wrote stays math: $$..$$, \[..\], \(..\), and $..$ with no space inside its edges
# (so "$5 and $10" stays text).
TEX_MATH = re.compile(r"\$\$.+?\$\$|\\\[.+?\\\]|\\\(.+?\\\)|\$(?=\S)[^$\n]+?(?<=\S)\$(?!\d)", re.S)


def tex_esc(s):
    return "".join(TEX_ESC.get(c, c) for c in s)


def tex_inline(text):
    out, at = [], 0
    for m in TEX_MATH.finditer(text):
        out.append(tex_runs(text[at:m.start()]))
        math = m.group(0)
        out.append(r"\[%s\]" % math[2:-2] if math.startswith("$$") else math)
        at = m.end()
    out.append(tex_runs(text[at:]))
    return "".join(out)


def tex_runs(text):
    out = []
    for t, st in runs(text):
        e = tex_esc(t)
        out.append({"b": r"\textbf{%s}", "i": r"\emph{%s}", "code": r"\texttt{%s}"}.get(st, "%s") % e)
    return "".join(out)


def latex(spec, t):
    dark = t["dark"]
    accent = "1F7A70" if dark else t["accent"]
    muted = "5C6168" if dark else t["muted"]
    # Only fonts the box's TeX has (texlive-fonts-recommended): Palatino via mathpazo.
    fonts = {"paper": r"\usepackage{mathpazo}" + "\n" + r"\usepackage[scaled=0.92]{helvet}",
             "graphite": r"\usepackage[scaled=0.95]{helvet}" + "\n" + r"\renewcommand{\familydefault}{\sfdefault}",
             "field": r"\usepackage[scaled=0.95]{helvet}" + "\n" + r"\renewcommand{\familydefault}{\sfdefault}",
             "dawnlight": r"\usepackage[scaled=0.95]{helvet}" + "\n" + r"\renewcommand{\familydefault}{\sfdefault}"}
    name = (spec.get("theme") or "paper").lower()
    L = [r"\documentclass[11pt,a4paper]{article}",
         r"\usepackage[T1]{fontenc}", r"\usepackage[utf8]{inputenc}",
         # Models write \boxed, \text and align: amsmath, loaded before the font packages.
         r"\usepackage{amsmath,amssymb}", r"\usepackage{lmodern}",
         fonts.get(name, fonts["paper"]),
         r"\usepackage[margin=2.3cm]{geometry}", r"\usepackage[table]{xcolor}", r"\usepackage{booktabs}",
         r"\usepackage{parskip}", r"\usepackage[hidelinks]{hyperref}",
         r"\definecolor{accent}{HTML}{%s}" % accent, r"\definecolor{muted}{HTML}{%s}" % muted,
         r"\makeatletter",
         r"\renewcommand\section{\@startsection{section}{1}{\z@}{-3ex plus -1ex}{1.2ex}{\normalfont\Large\bfseries\color{accent}}}",
         r"\renewcommand\subsection{\@startsection{subsection}{2}{\z@}{-2ex plus -1ex}{0.8ex}{\normalfont\large\bfseries}}",
         r"\makeatother",
         r"\setcounter{secnumdepth}{0}",
         r"\begin{document}",
         r"{\fontsize{26}{30}\selectfont\bfseries %s\par}" % tex_inline(spec.get("title", ""))]
    if spec.get("subtitle"):
        L.append(r"\vspace{2pt}{\large\color{muted} %s\par}" % tex_inline(spec["subtitle"]))
    L.append(r"\vspace{6pt}{\color{accent}\rule{36pt}{3pt}}\par")
    meta = " · ".join(x for x in (spec.get("author", ""), spec.get("date", "")) if x)
    if meta:
        L.append(r"{\small\ttfamily\color{muted} %s\par}" % tex_esc(meta.upper()).replace("·", r"\textperiodcentered{}"))
    L.append(r"\vspace{1.2em}")
    for sec in spec.get("sections", []):
        if sec.get("heading"):
            L.append(r"\section{%s}" % tex_inline(sec["heading"]))
        for kind, payload in blocks(sec.get("text", "")):
            if kind == "p":
                L.append(tex_inline(payload) + "\n")
            elif kind == "h3":
                L.append(r"\subsection{%s}" % tex_inline(payload))
            elif kind == "quote":
                L.append(r"\begin{quote}\itshape\color{muted} %s\end{quote}" % tex_inline(payload))
            else:
                env = "itemize" if kind == "ul" else "enumerate"
                L.append(r"\begin{%s}" % env)
                L += [r"  \item %s" % tex_inline(i) for i in payload]
                L.append(r"\end{%s}" % env)
        tb = sec.get("table")
        if tb and tb.get("head"):
            cols = len(tb["head"])
            L.append(r"\begin{center}\begin{tabular}{%s}\toprule" % ("l" * cols))
            L.append(" & ".join(r"\textbf{%s}" % tex_inline(str(h)) for h in tb["head"]) + r" \\ \midrule")
            for row in tb.get("rows", []):
                L.append(" & ".join(tex_inline(str(c)) for c in (list(row) + [""] * cols)[:cols]) + r" \\")
            L.append(r"\bottomrule\end{tabular}\end{center}")
    L.append(r"\end{document}")
    return "\n".join(L).replace("·", r"\textperiodcentered{}") + "\n"


def page_count(pdf):
    info = subprocess.run(["pdfinfo", pdf], capture_output=True, text=True, timeout=60).stdout
    m = re.search(r"^Pages:\s+(\d+)", info, re.M)
    return int(m.group(1)) if m else 0


def main(spec_path, out):
    spec = json.load(open(spec_path, encoding="utf-8"))
    # A model may fill author with a placeholder; the byline shows only a real name.
    if str(spec.get("author", "")).strip().lower() in {"owner", "the owner", "author", "your name", "name", "user", "you"}:
        spec.pop("author")
    # A model may escape a line break twice ("is\\n\\["): a backslash-n not starting a
    # command (\nabla, \neq) is a line break.
    for sec in spec.get("sections", []):
        if isinstance(sec.get("text"), str):
            sec["text"] = re.sub(r"\\n(?![A-Za-z])", "\n", sec["text"])
    t = house.theme(spec.get("theme"))
    os.makedirs(out, exist_ok=True)
    name = house.slug(spec.get("title"))
    wanted = [f for f in (spec.get("formats") or ["pdf"]) if f in FORMATS] or ["pdf"]
    report = {"kind": "doc", "files": [], "problems": [], "preview": []}
    limit = max(int(spec.get("pages") or 0), 0)
    if not spec.get("sections"):
        report["problems"].append("the document has no sections")
    main_pdf = None
    # Asked for LaTeX, the PDF is LaTeX's own build; Typst makes it otherwise.
    if "pdf" in wanted and "tex" not in wanted:
        src = os.path.join(out, ".build", name + ".typ")
        os.makedirs(os.path.dirname(src), exist_ok=True)
        pdf = os.path.join(out, name + ".pdf")
        # A page limit tightens the layout a step at a time until it fits (or the steps run out).
        for fit in range(4 if limit else 1):
            open(src, "w", encoding="utf-8").write(typst(spec, t, fit))
            r = subprocess.run(["typst", "compile", "--font-path", "/usr/share/fonts", "--font-path", "/usr/local/share/fonts",
                                src, pdf], capture_output=True, text=True, timeout=180)
            if r.returncode != 0 or page_count(pdf) <= limit:
                break
        if r.returncode != 0:
            report["problems"].append("Typst could not build the PDF: " + r.stderr.strip()[:600])
        else:
            report["files"].append(os.path.basename(pdf))
            main_pdf = pdf
    if "docx" in wanted:
        path = os.path.join(out, name + ".docx")
        docx(spec, t, path)
        report["files"].append(os.path.basename(path))
        if not main_pdf:
            main_pdf = check.to_pdf(path, os.path.join(out, ".build"))
    if "md" in wanted:
        path = os.path.join(out, name + ".md")
        open(path, "w", encoding="utf-8").write(markdown(spec))
        report["files"].append(os.path.basename(path))
    if "tex" in wanted:
        path = os.path.join(out, name + ".tex")
        open(path, "w", encoding="utf-8").write(latex(spec, t))
        report["files"].append(os.path.basename(path))
        build = os.path.join(out, ".build", "tex")
        os.makedirs(build, exist_ok=True)
        r = None
        for _ in range(2):  # twice, for references
            r = subprocess.run(["pdflatex", "-interaction=nonstopmode", "-halt-on-error", "-output-directory", build, path],
                               capture_output=True, text=True, timeout=180)
        made = os.path.join(build, name + ".pdf")
        if r.returncode == 0 and os.path.exists(made):
            target = os.path.join(out, name + ".pdf")
            os.replace(made, target)
            report["files"].append(os.path.basename(target))
            main_pdf = target
        else:
            log = (r.stdout or "")[-800:]
            report["problems"].append("LaTeX did not compile: " + log.strip())
    if main_pdf:
        pages = check.render(main_pdf, os.path.join(out, "preview"), dpi=60)
        count, problems = check.inspect(main_pdf, pages)
        report["pages"] = count
        report["problems"] += problems
        if limit and count > limit:
            report["problems"].append(
                "it is %d pages but the owner asked for %d: shorten the text with revise_artifact until it fits" % (count, limit))
        report["preview"] = ["preview/" + os.path.basename(p) for p in pages]
    json.dump(report, open(os.path.join(out, "report.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
