#!/usr/bin/env python3
"""Build the cumulative test-results PDF from tests/results/T*.json (one section per release)."""
import json, re, sys
from datetime import datetime
from pathlib import Path

from reportlab.lib import colors
from reportlab.lib.enums import TA_LEFT
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import mm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import (BaseDocTemplate, Frame, Image, KeepTogether, PageBreak, PageTemplate, Paragraph,
                                Spacer, Table, TableStyle, NextPageTemplate)
from PIL import Image as PILImage

ROOT = Path(__file__).resolve().parents[2]
FONTS = Path(__file__).parent / "fonts"
RESULTS = ROOT / "tests" / "results"
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "Amplivoca_Test_Results_Report.pdf"

for w, n in [(400, "Regular"), (500, "Medium"), (600, "SemiBold"), (700, "Bold")]:
    pdfmetrics.registerFont(TTFont(f"Inter-{n}", str(FONTS / f"Inter-{w}.ttf")))
    pdfmetrics.registerFont(TTFont(f"Jakarta-{n}", str(FONTS / f"PlusJakartaSans-{w}.ttf")))
pdfmetrics.registerFontFamily("Inter", normal="Inter-Regular", bold="Inter-SemiBold", italic="Inter-Regular", boldItalic="Inter-SemiBold")

INK = colors.HexColor("#0F172A"); MUTED = colors.HexColor("#64748B"); LINE = colors.HexColor("#E2E8F0")
BRAND = colors.HexColor("#4F46E5"); BRAND_D = colors.HexColor("#1E1B4B"); BRAND_L = colors.HexColor("#EEF2FF")
GREEN = colors.HexColor("#15803D"); GREEN_L = colors.HexColor("#DCFCE7"); RED = colors.HexColor("#B91C1C"); RED_L = colors.HexColor("#FEE2E2")
AMBER = colors.HexColor("#B45309"); CANVAS = colors.HexColor("#F8FAFC"); CORAL = colors.HexColor("#F97362")

S = {
    "h1": ParagraphStyle("h1", fontName="Jakarta-Bold", fontSize=22, leading=28, textColor=INK, spaceAfter=4),
    "h2": ParagraphStyle("h2", fontName="Jakarta-SemiBold", fontSize=14, leading=19, textColor=INK, spaceBefore=10, spaceAfter=6),
    "h3": ParagraphStyle("h3", fontName="Jakarta-SemiBold", fontSize=11.5, leading=15, textColor=INK, spaceBefore=8, spaceAfter=4),
    "body": ParagraphStyle("body", fontName="Inter-Regular", fontSize=10, leading=15, textColor=INK),
    "muted": ParagraphStyle("muted", fontName="Inter-Regular", fontSize=9, leading=13, textColor=MUTED),
    "cell": ParagraphStyle("cell", fontName="Inter-Regular", fontSize=8.3, leading=11, textColor=INK),
    "cellb": ParagraphStyle("cellb", fontName="Inter-SemiBold", fontSize=8.3, leading=11, textColor=INK),
    "cap": ParagraphStyle("cap", fontName="Inter-Medium", fontSize=8.8, leading=12, textColor=MUTED, spaceBefore=3, spaceAfter=10),
    "kpi": ParagraphStyle("kpi", fontName="Jakarta-Bold", fontSize=20, leading=24, textColor=INK),
    "kpil": ParagraphStyle("kpil", fontName="Inter-Medium", fontSize=8.5, leading=11, textColor=MUTED),
}


def clean(t):
    t = str(t).replace("₹", "Rs ").replace("→", "to").replace("≥", ">=").replace("≤", "<=").replace("✓", "")
    t = t.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    return t


def fmt_time(iso):
    return datetime.fromisoformat(iso).strftime("%d %b %Y, %H:%M IST")


def load():
    rs = []
    for f in sorted(RESULTS.glob("T*.json"), key=lambda p: int(re.sub(r"\D", "", p.stem) or 0)):
        rs.append(json.loads(f.read_text()))
    return rs


def counts(r):
    c = {"pass": 0, "fail": 0, "skip": 0}
    for x in r["cases"]:
        c[x["result"]] += 1
    return c


def on_page(canvas, doc):
    canvas.saveState()
    w, h = A4
    canvas.setStrokeColor(LINE); canvas.setLineWidth(0.6)
    canvas.line(18 * mm, h - 14 * mm, w - 18 * mm, h - 14 * mm)
    canvas.setFont("Jakarta-SemiBold", 8.5); canvas.setFillColor(BRAND)
    canvas.drawString(18 * mm, h - 11.5 * mm, "Amplivoca  |  Amplify your brand. Hear the truth.")
    canvas.setFont("Inter-Regular", 8.5); canvas.setFillColor(MUTED)
    canvas.drawRightString(w - 18 * mm, h - 11.5 * mm, "Test Results Report")
    canvas.line(18 * mm, 14 * mm, w - 18 * mm, 14 * mm)
    canvas.drawString(18 * mm, 9.5 * mm, "Confidential  |  Endoxous International Pvt Ltd")
    canvas.drawRightString(w - 18 * mm, 9.5 * mm, f"Page {doc.page}")
    canvas.restoreState()


def on_cover(canvas, doc):
    w, h = A4
    canvas.saveState()
    canvas.setFillColor(BRAND_D); canvas.rect(0, h * 0.42, w, h * 0.58, stroke=0, fill=1)
    canvas.setFillColor(BRAND); canvas.circle(w - 30 * mm, h - 40 * mm, 60 * mm, stroke=0, fill=1)
    canvas.setFillColor(CORAL); canvas.circle(w - 10 * mm, h * 0.47, 22 * mm, stroke=0, fill=1)
    canvas.setFillColor(colors.white)
    canvas.setFont("Jakarta-SemiBold", 11); canvas.drawString(22 * mm, h - 32 * mm, "AMPLIVOCA  |  AMPLIFY YOUR BRAND. HEAR THE TRUTH.")
    canvas.setFont("Jakarta-Bold", 34); canvas.drawString(22 * mm, h - 70 * mm, "Test Results Report")
    canvas.setFont("Inter-Regular", 13); canvas.setFillColor(colors.HexColor("#C7D2FE"))
    canvas.drawString(22 * mm, h - 82 * mm, "Iterative build, integration and regression testing")
    canvas.drawString(22 * mm, h - 89 * mm, "with UI screenshots for every release")
    canvas.restoreState()


def kpi_table(items):
    cells = [[Paragraph(clean(v), S["kpi"]) for _, v in items], [Paragraph(clean(l), S["kpil"]) for l, _ in items]]
    t = Table(cells, colWidths=[166 * mm / len(items)] * len(items))
    t.setStyle(TableStyle([("BACKGROUND", (0, 0), (-1, -1), CANVAS), ("BOX", (0, 0), (-1, -1), 0.6, LINE),
                           ("INNERGRID", (0, 0), (-1, -1), 0, colors.white), ("LINEAFTER", (0, 0), (-2, -1), 0.6, LINE),
                           ("LEFTPADDING", (0, 0), (-1, -1), 9), ("TOPPADDING", (0, 0), (-1, 0), 9), ("BOTTOMPADDING", (0, -1), (-1, -1), 9)]))
    return t


def pill(result):
    if result == "pass":
        return Paragraph('<font color="#15803D"><b>PASS</b></font>', S["cell"])
    if result == "fail":
        return Paragraph('<font color="#B91C1C"><b>FAIL</b></font>', S["cell"])
    return Paragraph('<font color="#B45309"><b>SKIP</b></font>', S["cell"])


def grid(data, widths, header_bg=BRAND_L, zebra=True):
    t = Table(data, colWidths=widths, repeatRows=1)
    st = [("FONT", (0, 0), (-1, 0), "Inter-SemiBold", 8.3), ("BACKGROUND", (0, 0), (-1, 0), header_bg),
          ("TEXTCOLOR", (0, 0), (-1, 0), BRAND_D), ("LINEBELOW", (0, 0), (-1, 0), 0.8, BRAND),
          ("LINEBELOW", (0, 1), (-1, -1), 0.4, LINE), ("VALIGN", (0, 0), (-1, -1), "MIDDLE"),
          ("LEFTPADDING", (0, 0), (-1, -1), 5), ("RIGHTPADDING", (0, 0), (-1, -1), 5),
          ("TOPPADDING", (0, 0), (-1, -1), 3.5), ("BOTTOMPADDING", (0, 0), (-1, -1), 3.5)]
    if zebra:
        for i in range(2, len(data), 2):
            st.append(("BACKGROUND", (0, i), (-1, i), CANVAS))
    t.setStyle(TableStyle(st))
    return t


def shot(path, caption, max_w=174 * mm, max_h=105 * mm):
    with PILImage.open(path) as im:
        w, h = im.size
    scale = min(max_w / w, max_h / h)
    img = Image(path, width=w * scale, height=h * scale)
    frame = Table([[img]], colWidths=[w * scale + 2])
    frame.setStyle(TableStyle([("BOX", (0, 0), (-1, -1), 0.6, LINE), ("LEFTPADDING", (0, 0), (-1, -1), 0), ("RIGHTPADDING", (0, 0), (-1, -1), 0),
                               ("TOPPADDING", (0, 0), (-1, -1), 0), ("BOTTOMPADDING", (0, 0), (-1, -1), 0)]))
    return KeepTogether([frame, Paragraph(clean(caption), S["cap"])])


def build():
    rs = load()
    if not rs:
        raise SystemExit("no results yet")
    doc = BaseDocTemplate(str(OUT), pagesize=A4, leftMargin=18 * mm, rightMargin=18 * mm, topMargin=20 * mm, bottomMargin=20 * mm,
                          title="Amplivoca — Test Results Report", author="Endoxous International Pvt Ltd")
    fr = Frame(doc.leftMargin, doc.bottomMargin, doc.width, doc.height, id="f")
    cover_fr = Frame(22 * mm, 22 * mm, A4[0] - 44 * mm, A4[1] * 0.42 - 30 * mm, id="c")
    doc.addPageTemplates([PageTemplate("cover", [cover_fr], onPage=on_cover), PageTemplate("body", [fr], onPage=on_page)])

    tot = {"pass": 0, "fail": 0, "skip": 0}
    for r in rs:
        for k, v in counts(r).items():
            tot[k] += v
    nshots = sum(len(c.get("shots", [])) for r in rs for c in r["cases"])
    last = rs[-1]
    story = []
    story += [Paragraph("Report summary", S["h2"]),
              Paragraph(clean(f"Generated {fmt_time(last['finished'])}. Covers {len(rs)} release(s), latest {last['task']} - {last['title']}."), S["body"]),
              Spacer(1, 8),
              kpi_table([("Releases tested", str(len(rs))), ("Test executions", str(sum(tot.values()))), ("Passed", str(tot["pass"])),
                         ("Failed", str(tot["fail"])), ("Screenshots", str(nshots))]),
              Spacer(1, 10)]
    status = "All releases passed every gate." if all(r["passed"] for r in rs) else "One or more releases have failing tests; see the release sections."
    story.append(Paragraph(clean(status), S["body"]))
    story.append(Spacer(1, 10))
    story.append(Paragraph("Prepared for Vijay, Director, Endoxous International Pvt Ltd. Environment: Rust (Axum, SQLx) API, PostgreSQL 16, Next.js 15 web app, Playwright with headless Chrome.", S["muted"]))
    story += [NextPageTemplate("body"), PageBreak()]

    # Release overview
    story.append(Paragraph("Release history", S["h1"]))
    story.append(Paragraph("Each task is built, then passes static checks, unit tests, its own integration and UI tests, and the full regression suite of every earlier task before release.", S["muted"]))
    story.append(Spacer(1, 8))
    rows = [["Release", "Feature", "Tested", "Unit", "Integration", "Regression", "UI (E2E)", "Result"]]
    for r in rs:
        lv = r["summary"]
        f = lambda *ks: (sum(lv.get(k, {}).get("pass", 0) for k in ks), sum(sum(lv.get(k, {}).values()) for k in ks))
        u, i, g, e = f("Unit"), f("Integration"), f("Regression"), f("E2E", "E2E regression")
        rows.append([Paragraph(f"<b>{r['task']}</b>", S["cell"]), Paragraph(clean(r["title"]), S["cell"]), Paragraph(fmt_time(r["finished"]), S["cell"]),
                     f"{u[0]}/{u[1]}", f"{i[0]}/{i[1]}", f"{g[0]}/{g[1]}", f"{e[0]}/{e[1]}",
                     Paragraph('<font color="#15803D"><b>Released</b></font>' if r["passed"] else '<font color="#B91C1C"><b>Blocked</b></font>', S["cell"])])
    t = grid(rows, [16 * mm, 40 * mm, 30 * mm, 15 * mm, 19 * mm, 19 * mm, 17 * mm, 18 * mm])
    t.setStyle(TableStyle([("FONT", (3, 1), (6, -1), "Inter-Regular", 8.3), ("ALIGN", (3, 0), (6, -1), "CENTER")]))
    story += [t, PageBreak()]

    for r in rs:
        c = counts(r)
        story.append(Paragraph(clean(f"{r['task']}  |  {r['title']}"), S["h1"]))
        story.append(Paragraph(clean(f"Tested {fmt_time(r['started'])} to {fmt_time(r['finished'])}"), S["muted"]))
        if r.get("scope"):
            story += [Spacer(1, 6), Paragraph(clean("Scope: " + r["scope"]), S["body"])]
        story += [Spacer(1, 8), kpi_table([("Executed", str(sum(c.values()))), ("Passed", str(c["pass"])), ("Failed", str(c["fail"])),
                                           ("Result", "Released" if r["passed"] else "Blocked")]), Spacer(1, 6)]
        lv_rows = [["Test level", "Passed", "Failed", "Skipped", "What it covers"]]
        desc = {"Static": "Formatting, lint (clippy -D warnings), TypeScript types", "Unit": "Pure Rust logic: money, fees, state machines, ledger, matching",
                "Integration": "This release's API behaviour against real PostgreSQL", "Regression": "Every earlier release's API suite, re-run unchanged",
                "E2E": "This release's UI journeys in headless Chrome", "E2E regression": "Earlier UI journeys, re-run"}
        for k in ["Static", "Unit", "Integration", "Regression", "E2E", "E2E regression"]:
            if k in r["summary"]:
                v = r["summary"][k]
                lv_rows.append([Paragraph(f"<b>{k}</b>", S["cell"]), str(v["pass"]), str(v["fail"]), str(v["skip"]), Paragraph(desc[k], S["cell"])])
        story += [Paragraph("Results by level", S["h2"]), grid(lv_rows, [30 * mm, 16 * mm, 16 * mm, 16 * mm, 96 * mm])]

        story.append(Paragraph("Test cases", S["h2"]))
        tc_rows = [["ID", "Test case", "Level", "Time (s)", "Result"]]
        for x in r["cases"]:
            name = x["name"].replace("_", " ")
            if x.get("detail") and x["result"] == "fail":
                name += f"<br/><font color='#B91C1C' size='7.5'>{clean(x['detail'])[:300]}</font>"
            tc_rows.append([Paragraph(clean(x["id"]), S["cell"]), Paragraph(clean(name) if "<br/>" not in name else name, S["cell"]),
                            Paragraph(x["level"], S["cell"]), Paragraph(f"{x.get('duration', 0):.2f}", S["cell"]), pill(x["result"])])
        story.append(grid(tc_rows, [26 * mm, 92 * mm, 26 * mm, 15 * mm, 15 * mm]))

        sh = [(c2.get("name"), s) for c2 in r["cases"] for s in c2.get("shots", [])]
        if sh:
            story += [PageBreak(), Paragraph(clean(f"{r['task']} screenshots"), S["h2"])]
            last_j = None
            for jname, s in sh:
                if jname != last_j:
                    story.append(Paragraph(clean(jname), S["h3"]))
                    last_j = jname
                if Path(s["file"]).exists():
                    story.append(shot(s["file"], s["caption"]))
        story.append(PageBreak())
    if isinstance(story[-1], PageBreak):
        story.pop()
    doc.build(story)
    print(OUT)


if __name__ == "__main__":
    build()
