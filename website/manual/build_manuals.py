"""Builds the IngUn manuals: web pages (kean.html, kid.html, kui.html, index.html)
and, for each app, a Word file (TH SarabunPSK 16 pt, like Thai official documents)
and a PDF (Sarabun, embedded). Run: python3 build_manuals.py  (needs python-docx and
LibreOffice for the PDF). Content lives in content.py."""
import html, os, shutil, subprocess, sys, tempfile
from docx import Document
from docx.enum.text import WD_ALIGN_PARAGRAPH
from docx.oxml.ns import qn
from docx.shared import Cm, Pt, RGBColor

sys.path.insert(0, os.path.dirname(__file__))
from content import APPS, VERSION

OUT = os.path.dirname(os.path.abspath(__file__))
E = html.escape

# ------------------------------------------------------------------ web
def page(app_id, a):
    toc = "".join(f'<a href="#{s[0]}">{E(s[1])}</a>' for s in a["sections"])
    body = []
    for i, (sid, title, intro, parts) in enumerate(a["sections"], 1):
        h = [f'<section id="{sid}"><h2><span class="n">{i}</span>{E(title)}</h2>']
        if intro:
            h.append(f"<p>{E(intro)}</p>")
        for kind, data in parts:
            if kind == "steps":
                h.append("<ol class=\"steps\">" + "".join(f"<li>{E(x)}</li>" for x in data) + "</ol>")
            elif kind == "list":
                h.append("<ul>" + "".join(f"<li>{E(x)}</li>" for x in data) + "</ul>")
            elif kind == "tip":
                h.append(f'<p class="tip"><b>เคล็ดลับ</b> {E(data)}</p>')
            elif kind == "table":
                h.append("<table><tbody>" + "".join(f"<tr><th><kbd>{E(k)}</kbd></th><td>{E(v)}</td></tr>" for k, v in data) + "</tbody></table>")
        h.append("</section>")
        body.append("".join(h))
    others = "".join(f'<a class="chip" href="{k}" style="--c:{v["color"]}">{E(v["short"])}</a>' for k, v in APPS.items() if k != app_id)
    return f"""<!doctype html>
<html lang="th"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="color-scheme" content="light dark">
<title>คู่มือ {E(a['short'])} • IngUn Office</title>
<meta name="description" content="คู่มือการใช้งาน {E(a['name'])} {E(a['tagline'])}">
<link rel="icon" href="/img/logo-icon.png"><link rel="stylesheet" href="guide.css">
</head><body style="--c:{a['color']}">
<header class="top"><a class="brand" href="/"><img src="/img/logo-icon.png" alt="" width="32" height="32"><span>IngUn <b>Office</b></span></a>
<nav><a href="./">คู่มือทั้งหมด</a>{others}<a href="/#download">ดาวน์โหลด</a></nav></header>
<div class="hero"><img src="/img/{a['icon']}" alt="" width="88" height="88"><div><small>คู่มือการใช้งาน • รุ่น {VERSION}</small><h1>{E(a['name'])}</h1><p>{E(a['tagline'])}</p>
<div class="dl"><a class="btn" href="IngUn-{a['short'].split()[1]}-Manual.docx" download>ดาวน์โหลด Word</a><a class="btn ghost" href="IngUn-{a['short'].split()[1]}-Manual.pdf" download>ดาวน์โหลด PDF</a><button class="btn ghost" type="button" onclick="print()">พิมพ์</button></div></div></div>
<div class="wrap"><aside class="toc"><b>หัวข้อ</b>{toc}</aside><main>{''.join(body)}</main></div>
<footer>IngUn Office • IngUn Soft Tech • <a href="/board">เว็บบอร์ด</a> • <a href="/privacy">ความเป็นส่วนตัว</a></footer>
</body></html>
"""

def index_page():
    cards = "".join(f"""<article class="card" style="--c:{a['color']}"><img src="/img/{a['icon']}" alt="" width="64" height="64"><h2>{E(a['name'])}</h2><p>{E(a['tagline'])}</p>
<div class="dl"><a class="btn" href="{k}">อ่านคู่มือ</a><a class="btn ghost" href="IngUn-{a['short'].split()[1]}-Manual.docx" download>Word</a><a class="btn ghost" href="IngUn-{a['short'].split()[1]}-Manual.pdf" download>PDF</a></div></article>""" for k, a in APPS.items())
    return f"""<!doctype html>
<html lang="th"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light dark">
<title>คู่มือการใช้งาน • IngUn Office</title><link rel="icon" href="/img/logo-icon.png"><link rel="stylesheet" href="guide.css"></head>
<body style="--c:#3454d1"><header class="top"><a class="brand" href="/"><img src="/img/logo-icon.png" alt="" width="32" height="32"><span>IngUn <b>Office</b></span></a><nav><a href="/manual">คู่มือแบบโต้ตอบ</a><a href="/#download">ดาวน์โหลด</a></nav></header>
<div class="hero plain"><div><small>รุ่น {VERSION}</small><h1>คู่มือการใช้งาน IngUn Office</h1><p>อ่านบนเว็บ หรือดาวน์โหลดเก็บไว้เป็น Word และ PDF</p></div></div>
<main class="cards">{cards}</main><footer>IngUn Office • IngUn Soft Tech</footer></body></html>
"""

CSS = """:root{--bg:#f5f7fb;--panel:#fff;--ink:#1b2233;--soft:#5b6478;--line:#e3e7ef;font-family:"Sarabun","TH Sarabun New","Noto Sans Thai","Leelawadee UI",system-ui,sans-serif;color-scheme:light dark}
@media (prefers-color-scheme:dark){:root{--bg:#0f1320;--panel:#171c2c;--ink:#e8ebf3;--soft:#9aa3b8;--line:#283048}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font-size:17px;line-height:1.7}a{color:var(--c)}
.top{position:sticky;top:0;z-index:5;display:flex;align-items:center;gap:16px;padding:10px clamp(14px,4vw,40px);background:color-mix(in srgb,var(--panel) 92%,transparent);backdrop-filter:blur(8px);border-bottom:1px solid var(--line)}
.brand{display:flex;align-items:center;gap:8px;color:var(--ink);text-decoration:none;font-size:17px}.top nav{margin-left:auto;display:flex;gap:6px;flex-wrap:wrap}
.top nav a{padding:6px 12px;border-radius:99px;text-decoration:none;color:var(--soft);font-size:15px}.top nav a:hover{background:var(--line)}.chip{color:var(--c)!important;font-weight:700}
.hero{display:flex;gap:22px;align-items:center;padding:36px clamp(14px,4vw,40px);background:linear-gradient(135deg,var(--c),color-mix(in srgb,var(--c) 55%,#7c3aed));color:#fff}
.hero img{border-radius:22px;box-shadow:0 12px 28px rgba(0,0,0,.25);background:#fff}.hero h1{margin:2px 0;font-size:clamp(26px,4vw,38px);line-height:1.2}.hero p{margin:0 0 14px;opacity:.92}.hero small{opacity:.85}
.dl{display:flex;gap:8px;flex-wrap:wrap}.btn{display:inline-block;padding:9px 16px;border-radius:11px;background:#fff;color:var(--c);font-weight:700;text-decoration:none;border:1px solid transparent;cursor:pointer;font:inherit;font-weight:700}
.btn.ghost{background:transparent;color:inherit;border-color:currentColor}
.wrap{display:grid;grid-template-columns:240px 1fr;gap:28px;max-width:1120px;margin:0 auto;padding:28px clamp(14px,4vw,40px)}
.toc{position:sticky;top:70px;align-self:start;display:flex;flex-direction:column;gap:2px;font-size:15px}.toc b{margin-bottom:6px}.toc a{color:var(--soft);text-decoration:none;padding:4px 10px;border-radius:8px;border-left:3px solid transparent}.toc a:hover{color:var(--c);border-left-color:var(--c);background:var(--panel)}
main section{background:var(--panel);border:1px solid var(--line);border-radius:18px;padding:22px 26px;margin-bottom:18px;scroll-margin-top:80px}
h2{display:flex;align-items:center;gap:12px;margin:0 0 8px;font-size:22px}h2 .n{display:inline-grid;place-items:center;width:32px;height:32px;border-radius:10px;background:var(--c);color:#fff;font-size:16px;flex:none}
ol.steps{counter-reset:s;list-style:none;padding:0}ol.steps li{counter-increment:s;position:relative;padding:6px 0 6px 42px}ol.steps li::before{content:counter(s);position:absolute;left:0;top:6px;width:28px;height:28px;border-radius:50%;border:2px solid var(--c);color:var(--c);display:grid;place-items:center;font-weight:700;font-size:14px}
ul{padding-left:22px}li{margin:3px 0}.tip{background:color-mix(in srgb,var(--c) 9%,transparent);border-left:4px solid var(--c);padding:10px 14px;border-radius:10px}.tip b{color:var(--c)}
table{border-collapse:collapse;width:100%}th,td{text-align:left;padding:8px 10px;border-bottom:1px solid var(--line)}th{width:40%;font-weight:400}kbd{font-family:inherit;background:var(--bg);border:1px solid var(--line);border-bottom-width:2px;border-radius:6px;padding:1px 7px}
.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:18px;max-width:1120px;margin:28px auto;padding:0 clamp(14px,4vw,40px)}.card{background:var(--panel);border:1px solid var(--line);border-top:4px solid var(--c);border-radius:18px;padding:22px}.card img{border-radius:16px}.card h2{margin:10px 0 4px}.card p{color:var(--soft);margin:0 0 14px}
.card .btn{background:var(--c);color:#fff}.card .btn.ghost{background:transparent;color:var(--c)}
footer{text-align:center;color:var(--soft);font-size:14px;padding:26px}
@media (max-width:820px){.wrap{grid-template-columns:1fr}.toc{position:static;flex-direction:row;flex-wrap:wrap}.toc b{width:100%}.hero{flex-direction:column;align-items:flex-start}.top nav a{padding:4px 8px;font-size:14px}}
@media print{.top,.toc,.dl,footer{display:none}.wrap{display:block;padding:0}main section{break-inside:avoid;border:0;padding:6px 0}.hero{background:none;color:#000;padding:0 0 12px}}
"""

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
    open(os.path.join(OUT, "guide.css"), "w", encoding="utf-8").write(CSS)
    open(os.path.join(OUT, "index.html"), "w", encoding="utf-8").write(index_page())
    tmp = tempfile.mkdtemp()
    for k, a in APPS.items():
        open(os.path.join(OUT, f"{k}.html"), "w", encoding="utf-8").write(page(k, a))
        stem = f"IngUn-{a['short'].split()[1]}-Manual"
        docx_for(k, a, "TH SarabunPSK", 16).save(os.path.join(OUT, stem + ".docx"))
        pdf_src = os.path.join(tmp, stem + ".docx")
        docx_for(k, a, "Sarabun", 12.5).save(pdf_src)
        if shutil.which("soffice"):
            subprocess.run(["soffice", "--headless", "--convert-to", "pdf", "--outdir", OUT, pdf_src], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=180)
    shutil.rmtree(tmp, ignore_errors=True)

if __name__ == "__main__":
    main()
