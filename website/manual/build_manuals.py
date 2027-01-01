"""Builds the IngUn manuals: manual-data.json, which view.html shows on the website
at /manual/kean, /manual/kid, /manual/kui and /manual/all, and, for each app, a Word file (TH SarabunPSK 16 pt, like Thai official documents)
and a PDF (Sarabun, embedded). Run: python3 build_manuals.py  (needs python-docx and
LibreOffice for the PDF). Content lives in content.py."""
import json, os, shutil, subprocess, sys, tempfile
from docx import Document
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.oxml.ns import qn
from docx.shared import Cm, Pt, RGBColor

sys.path.insert(0, os.path.dirname(__file__))
from content import APPS, VERSION

OUT = os.path.dirname(os.path.abspath(__file__))

# ------------------------------------------------------------------ Word
def set_font(run, family, size, bold=False, color=None):
    run.font.name = family
    run.font.size = Pt(size)
    run.font.bold = bold
    rpr = run._element.get_or_add_rPr()
    fonts = rpr.find(qn("w:rFonts"))
    if fonts is None:
        fonts = rpr.makeelement(qn("w:rFonts"), {})
        rpr.insert(0, fonts)
    for k in ("w:ascii", "w:hAnsi", "w:cs", "w:eastAsia"):
        fonts.set(qn(k), family)
    if size:
        szcs = rpr.makeelement(qn("w:szCs"), {qn("w:val"): str(int(size * 2))})
        rpr.append(szcs)
    if bold:
        rpr.append(rpr.makeelement(qn("w:bCs"), {}))
    if color:
        run.font.color.rgb = RGBColor.from_string(color)

def docx_for(app_id, a, family, base):
    d = Document()
    sec = d.sections[0]
    sec.page_width, sec.page_height = Cm(21), Cm(29.7)
    sec.left_margin, sec.right_margin, sec.top_margin, sec.bottom_margin = Cm(3), Cm(2), Cm(2.5), Cm(2)
    st = d.styles["Normal"]
    st.font.name = family
    st.font.size = Pt(base)
    st.element.rPr.rFonts.set(qn("w:cs"), family)
    st.element.rPr.rFonts.set(qn("w:eastAsia"), family)
    st.paragraph_format.space_after = Pt(0)
    st.paragraph_format.line_spacing = 1.0
    color = a["color"].lstrip("#").upper()

    def para(text, size=base, bold=False, align=None, before=0, after=0, col=None, indent=None):
        p = d.add_paragraph()
        if align:
            p.alignment = align
        p.paragraph_format.space_before = Pt(before)
        p.paragraph_format.space_after = Pt(after)
        if indent is not None:
            p.paragraph_format.left_indent = Cm(indent[0])
            p.paragraph_format.first_line_indent = Cm(indent[1])
        set_font(p.add_run(text), family, size, bold, col)
        return p

    para("คู่มือการใช้งาน", base + 4, True, WD_ALIGN_PARAGRAPH.CENTER, 0, 0, color)
    para(a["name"], base + 12, True, WD_ALIGN_PARAGRAPH.CENTER, 0, 0, color)
    para(a["tagline"], base, False, WD_ALIGN_PARAGRAPH.CENTER, 0, 2)
    para(f"รุ่น {VERSION} • ingun-office.vercel.app/manual/{app_id}", base - 2, False, WD_ALIGN_PARAGRAPH.CENTER, 0, 14, "5B6478")
    para("สารบัญ", base + 2, True, None, 6, 4, color)
    for i, s in enumerate(a["sections"], 1):
        para(f"{i}. {s[1]}", base, False, None, 0, 0, None, (0.6, 0))
    d.add_page_break()
    for i, (sid, title, intro, parts) in enumerate(a["sections"], 1):
        para(f"{i}. {title}", base + 4, True, None, 12, 4, color)
        if intro:
            para(intro, base, False, None, 0, 4, None, (0, 1.25))
        for kind, data in parts:
            if kind in ("steps", "list"):
                for j, x in enumerate(data, 1):
                    mark = f"{j}." if kind == "steps" else "•"
                    para(f"{mark}\t{x}", base, False, None, 0, 2, None, (1.25, -0.6))
            elif kind == "tip":
                p = para("", base, False, None, 4, 4, None, (0.6, 0))
                set_font(p.add_run("เคล็ดลับ  "), family, base, True, color)
                set_font(p.add_run(data), family, base)
            elif kind == "table":
                t = d.add_table(rows=0, cols=2)
                t.style = "Table Grid"
                for k, v in data:
                    c1, c2 = t.add_row().cells
                    c1.width, c2.width = Cm(5), Cm(11)
                    set_font(c1.paragraphs[0].add_run(k), family, base, True)
                    set_font(c2.paragraphs[0].add_run(v), family, base)
    # page numbers in the footer, centred
    fp = sec.footer.paragraphs[0]
    fp.alignment = WD_ALIGN_PARAGRAPH.CENTER
    r = fp.add_run()
    for tag, attrs in (("w:fldChar", {qn("w:fldCharType"): "begin"}), ("w:instrText", {}), ("w:fldChar", {qn("w:fldCharType"): "end"})):
        el = r._element.makeelement(qn(tag), attrs)
        if tag == "w:instrText":
            el.text = "PAGE"
            el.set(qn("xml:space"), "preserve")
        r._element.append(el)
    set_font(r, family, base - 2)
    return d

def main():
    data = {"version": VERSION, "apps": {}}
    for k, a in APPS.items():
        d = {kk: a[kk] for kk in ("name", "short", "tagline", "color", "icon")}
        d["sections"] = [{"id": s[0], "title": s[1], "intro": s[2], "parts": [{"kind": p[0], "data": p[1]} for p in s[3]]} for s in a["sections"]]
        data["apps"][k] = d
    with open(os.path.join(OUT, "manual-data.json"), "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, separators=(",", ":"))
    tmp = tempfile.mkdtemp()
    for k, a in APPS.items():
        stem = f"IngUn-{a['short'].split()[1]}-Manual"
        docx_for(k, a, "TH SarabunPSK", 16).save(os.path.join(OUT, stem + ".docx"))
        pdf_src = os.path.join(tmp, stem + ".docx")
        docx_for(k, a, "Sarabun", 12.5).save(pdf_src)
        if shutil.which("soffice"):
            subprocess.run(["soffice", "--headless", "--convert-to", "pdf", "--outdir", OUT, pdf_src], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=180)
    shutil.rmtree(tmp, ignore_errors=True)

if __name__ == "__main__":
    main()
