#!/bin/sh
# Smoke test for a built box: each tool once. Runs inside the image, e.g. the arm64 one under qemu:
#   docker import --platform linux/arm64 box/out/oscar-box-arm64.tar.gz oscar-box-arm64:smoke
#   docker run --rm --platform linux/arm64 --network none -v "${PWD}/box:/b:ro" oscar-box-arm64:smoke sh /b/smoke.sh
set -e
cd /tmp
echo "uname -m: $(uname -m)"; cat /etc/oscar-box
t() { s=$(date +%s); "$@"; echo "  ($(( $(date +%s) - s )) s)"; }
echo "== python"; t python3 -c 'import platform, pptx, docx, openpyxl; print("python", platform.python_version(), platform.machine(), "pptx", pptx.__version__, "openpyxl", openpyxl.__version__, "docx ok")'
echo "== node"; t sh -c 'cd /opt/oscar/node && node -e "require(\"pptxgenjs\"); require(\"docx\"); console.log(\"node\", process.version, process.arch, \"pptxgenjs + docx ok\")"'
echo "== typst"; t typst --version
printf '= Hello from the box\nThe box compiles this.\n' > hi.typ; t typst compile hi.typ hi-typst.pdf; ls -l hi-typst.pdf
echo "== pdflatex"; pdflatex --version | head -1
cat > latex.tex <<'TEX'
\documentclass{article}\begin{document}Hello from the box: $a^2+b^2=c^2$.\end{document}
TEX
t pdflatex -interaction=nonstopmode latex.tex >/dev/null; ls -l latex.pdf
echo "== soffice"
python3 -c 'import docx; d=docx.Document(); d.add_heading("Hello from the box", 1); d.add_paragraph("Converted by soffice under emulation."); d.save("hi.docx")'
t soffice --headless --convert-to pdf hi.docx >/dev/null 2>&1; ls -l hi.pdf hi.docx
pdfinfo hi.pdf 2>/dev/null | grep -E 'Pages|Producer' || true
echo "all ok"
