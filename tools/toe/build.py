#!/usr/bin/env python3
"""Builds docs/LifeThrift-Theory-of-Everything.pdf: the whole app in one deck.

    python3 tools/toe/build.py

Needs node (icons come from desktop/node_modules/lucide, so run `npm install` in desktop/ first)
and Python Playwright with Chromium. Static pages: no animation, short text, a picture per idea.
Update the slides here when the app changes, then rebuild.
"""
import base64, json, re, subprocess, sys, tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT_HTML = ROOT / "docs" / "toe" / "deck.html"
OUT_PDF = ROOT / "docs" / "LifeThrift-Theory-of-Everything.pdf"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]

ICONS = ["wallet", "shield-check", "wifi-off", "eye-off", "file-text", "receipt", "mail", "camera", "landmark", "trending-up",
         "check", "copy", "arrow-up-right", "x", "calendar", "repeat", "star", "plus", "lock", "key-round", "folder",
         "smartphone", "monitor", "cloud", "cpu", "timer", "search", "arrow-left-right", "scale", "sunset", "piggy-bank",
         "circle-help", "bell", "shopping-cart", "inbox", "layers", "test-tube", "map", "chevron-right", "file-spreadsheet",
         "image", "hand", "link", "ban", "rotate-ccw", "sprout"]
_icons = json.loads(subprocess.check_output(["node", str(ROOT / "tools/toe/icons.mjs"), str(ROOT / "desktop/node_modules/lucide/dist/esm/icons"), *ICONS]))


def ic(name, cls=""):
    return f'<span class="ic {cls}">{_icons[name]}</span>'


def img(name):
    b = (ROOT / "docs" / "toe" / name).read_bytes()
    return f'<img class="shot" src="data:image/png;base64,{base64.b64encode(b).decode()}" alt="">'


def box(icon, title, sub="", cls=""):
    return f'<div class="box {cls}">{ic(icon)}<b>{title}</b>{f"<span>{sub}</span>" if sub else ""}</div>'


ARROW = f'<div class="arrow">{_icons["chevron-right"]}</div>'


def flow(*boxes):
    return '<div class="flow">' + ARROW.join(boxes) + "</div>"


def bar(label, pct, value, warn=False):
    return f'<div class="bar-row"><span>{label}</span><div class="bar{" warn" if warn else ""}"><i style="width:{pct}%"></i></div><b>{value}</b></div>'


slides = []


def slide(kick, title, body, note=""):
    slides.append((kick, title, body, note))


# 1 ─ cover (built separately below)

slide("What it is", "Your money, on your PC.", f"""
<div class="grid3">
  {box("wifi-off", "Offline", "No account, no server, no tracking")}
  {box("eye-off", "Never listens", "Watching is off until you switch it on")}
  {box("search", "Traceable", "Every number goes back to its file and row")}
</div>""", "Free and open source. Bank files in, plain answers out.")

slide("Overview", "Three questions. Nothing else.", f"""
<div class="grid3">
  {box("wallet", "Am I okay this month?", "Pace, safe to spend per day, bills left")}
  {box("bell", "What needs me?", "One list, worst first")}
  {box("sunset", "On track long term?", "Net worth, retirement, tax")}
</div>
<div class="mini">
  {bar("Spent", 34, "$1,086")}
  {bar("Month", 6, "Day 2", )}
</div>""", "Everything else lives on its own page, shown once it has data.")

slide("Getting data in", "Drop it in. Check it. Then it counts.", f"""
<div class="grid4">
  {box("file-spreadsheet", "Bank files", "CSV, OFX, PDF")}
  {box("image", "Screenshots", "Banking apps")}
  {box("receipt", "Receipts", "Photo or PDF")}
  {box("mail", "Emails", ".eml .mbox .msg")}
</div>
{flow(box("inbox", "Your file"), box("cpu", "Reader", "separate process"), box("search", "Preview", "you check"), box("check", "Vault", "counts now", "accent"))}
""", "Nothing is added without a click. Card exports with purchases as positive are flipped for you.")

slide("Safe reading", "Files are read in a sandbox.", f"""
{flow(box("monitor", "App"), box("cpu", "lt-parse", "its own process"), box("check", "Plain result"))}
<div class="grid3">
  {box("timer", "45 seconds", "then it's stopped")}
  {box("layers", "64 MB", "most it may answer")}
  {box("ban", "No network", "it only reads the file")}
</div>""", "A broken or hostile file can't hang or crash the app.")

slide("No doubles", "Import twice. Count once.", f"""
<div class="grid3">
  {box("copy", "Same file again", "rows have content keys")}
  {box("layers", "OFX, then CSV", "same month counted once")}
  {box("trending-up", "Broker CSV", "trades keep the same id")}
</div>
<div class="mini">
  {bar("1st import", 100, "132 added")}
  {bar("2nd import", 1, "0 added")}
</div>""", "Two real $5.75 coffees on one day stay two.")

slide("Transfers", "Moving money isn't spending.", f"""
{flow(box("landmark", "Chequing", "−$200"), box("arrow-left-right", "One match", "within 3 days", "accent"), box("piggy-bank", "Savings", "+$200"))}
<div class="grid2">
  {box("check", "One partner", "linked on its own")}
  {box("circle-help", "Two or more", "you pick")}
</div>""", "Card payments work the same way: one expense, not three.")

slide("Why did I spend more?", "The change, in plain reasons.", f"""
<div class="mini wide">
  {bar("One-time buys", 100, "+$180", True)}
  {bar("Paid more each time", 47, "+$85", True)}
  {bar("Went more often", 40, "+$72", True)}
  {bar("Bills", 28, "+$50", True)}
  {bar("New places", 17, "+$30", True)}
  {bar("Stopped going", 17, "−$30")}
</div>""", "Reasons add up exactly to the change. Tap one for the shops, tap a shop for the bank line.")

slide("Money found", "Leaks, found for you.", f"""
<div class="grid4">
  {box("copy", "Charged twice")}
  {box("landmark", "Bank fees")}
  {box("arrow-up-right", "Price went up")}
  {box("x", "After you cancelled")}
</div>""", "Each one opens the bank line it came from.")

slide("Receipts", "From paper to prices.", f"""
{flow(box("camera", "Photo or PDF"), box("search", "Reader", "store, date, items"), box("hand", "You check", "OK or reject"), box("shopping-cart", "Groceries", "item prices", "accent"))}
""", "Only receipts you've checked count. Items that don't add up stay in review.")

slide("Emails", "Your inbox knows more than your bank.", f"""
<div class="grid4">
  {box("arrow-left-right", "e-Transfers", "who it was")}
  {box("wallet", "Card payments", "linked")}
  {box("trending-up", "Trades", "and dividends")}
  {box("landmark", "Tax filed", "per year")}
</div>""", "Drop in a saved email or a whole mailbox, or paste one. Gmail, Outlook, Yahoo, Hotmail.")

slide("Future", "Tax and retirement, from your own numbers.", f"""
<div class="grid2">
  {box("landmark", "Canada tax", "refund estimate, RRSP / TFSA / FHSA room")}
  {box("sunset", "Retirement", "1,000 random markets; chance it lasts")}
</div>
<div class="mini">{bar("Chance", 82, "82%")}</div>""", "Rates you can't know (inflation, returns) are yours to set, in one place.")

slide("The vault", "Locked with your passphrase.", f"""
{flow(box("key-round", "Passphrase", "or recovery secret"), box("lock", "Unwraps the key", "Argon2"), box("shield-check", "Vault", "encrypted database", "accent"))}
<div class="grid3">
  {box("rotate-ccw", "Recovery secret", "for a forgotten passphrase")}
  {box("check", "Restore checks first", "your vault stays if it fails")}
  {box("file-text", "Audit log", "every change recorded")}
</div>""", "Changing the passphrase asks for the current one.")

slide("Phone", "Glance and snap. The PC stays home.", f"""
<div class="shots">{img("phone-welcome.png")}{img("phone-today.png")}{img("phone-snap.png")}</div>""",
      "A separate phone app, built for a thumb. Not the PC squeezed down.")

slide("Phone link", "One folder. Both ways. Locked.", f"""
{flow(box("monitor", "PC", "writes the summary"), box("cloud", "Your folder", "Drive, OneDrive, iCloud", "accent"), box("smartphone", "Phone", "opens it"))}
{flow(box("camera", "Phone", "seals a receipt"), box("cloud", "Your folder", "receipt file", "accent"), box("monitor", "PC", "into review"))}
""", "Locked before it leaves the PC (AES-256). Your cloud only ever holds locked files. Nothing listens on the network.")

slide("Inside", "Small parts, one job each.", f"""
<div class="grid4 tight">
  {box("layers", "core", "money, vault")}
  {box("wallet", "money", "transactions")}
  {box("receipt", "capture", "receipts")}
  {box("trending-up", "invest", "holdings")}
  {box("shopping-cart", "household", "groceries, bills")}
  {box("bell", "radar", "alerts")}
  {box("circle-help", "insights", "why, found")}
  {box("landmark", "tax", "Canada")}
  {box("sunset", "sim", "retirement")}
  {box("lock", "crypto", "keys")}
  {box("file-text", "parsers", "readers")}
  {box("smartphone", "mobile", "phone app")}
</div>""", "A new feature is a new folder, plus one line to switch it on.")

slide("Quality", "Tested from day one.", f"""
<div class="mini wide">
  {bar("Round 1 · hunters", 70, "25 fixed")}
  {bar("Round 2 · fresh eyes", 60, "21 fixed")}
  {bar("Round 3 · day-one testers", 100, "~35 fixed")}
</div>
<div class="grid3">
  {box("test-tube", "97 tests", "every build")}
  {box("eye-off", "Made-up data only", "never real statements")}
  {box("shield-check", "Privacy check", "before every push")}
</div>""")

slide("Next", "Where it goes from here.", f"""
<div class="grid3">
  {box("cloud", "Google Drive sign-in", "phone reads the newest summary itself")}
  {box("map", "Phone app online", "one address, works offline")}
  {box("arrow-left-right", "Device sync", "rebuilt safely")}
</div>""")


CSS = """
@page { size: 1280px 720px; margin: 0; }
* { box-sizing: border-box; }
html, body { margin: 0; }
body { font-family: "DM Sans", "Segoe UI", system-ui, sans-serif; color: #1f2421; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
.page { width: 1280px; height: 720px; padding: 64px 80px 56px; background: #f6f5f1; position: relative; overflow: hidden; page-break-after: always; display: flex; flex-direction: column; }
.kick { font-size: 15px; letter-spacing: .08em; text-transform: uppercase; color: #1c4a3c; font-weight: 600; }
h1 { font-size: 46px; line-height: 1.1; margin: 10px 0 34px; letter-spacing: -0.015em; font-weight: 700; }
.note { margin-top: auto; font-size: 19px; color: #5d635f; max-width: 980px; line-height: 1.4; }
.foot { position: absolute; left: 80px; right: 80px; bottom: 22px; display: flex; justify-content: space-between; font-size: 12px; color: #9a9f9b; }
.ic { display: inline-flex; width: 26px; height: 26px; color: #1c4a3c; flex: none; }
.ic svg { width: 100%; height: 100%; }
.grid2, .grid3, .grid4 { display: grid; gap: 16px; margin-bottom: 22px; }
.grid2 { grid-template-columns: repeat(2, 1fr); } .grid3 { grid-template-columns: repeat(3, 1fr); } .grid4 { grid-template-columns: repeat(4, 1fr); }
.box { background: #fff; border-radius: 16px; padding: 20px 22px; display: flex; flex-direction: column; gap: 8px; border: 1px solid #e6e3da; }
.box b { font-size: 21px; font-weight: 600; }
.box span:not(.ic) { font-size: 16px; color: #6b706c; line-height: 1.35; }
.box.accent { background: #1c4a3c; border-color: #1c4a3c; color: #fff; }
.box.accent .ic { color: #cfe3d9; } .box.accent span:not(.ic) { color: #cfe3d9; }
.tight .box { padding: 14px 18px; gap: 4px; } .tight .box b { font-size: 18px; } .tight .box span:not(.ic) { font-size: 14px; } .tight .ic { width: 22px; height: 22px; }
.flow { display: flex; align-items: stretch; gap: 10px; margin-bottom: 22px; }
.flow .box { flex: 1; }
.arrow { width: 28px; color: #9a9f9b; display: flex; align-items: center; flex: none; }
.arrow svg { width: 28px; height: 28px; }
.mini { display: grid; gap: 14px; max-width: 760px; margin-bottom: 22px; }
.mini.wide { max-width: 1000px; }
.bar-row { display: grid; grid-template-columns: 260px 1fr 110px; align-items: center; gap: 18px; font-size: 19px; }
.bar-row b { text-align: right; font-variant-numeric: tabular-nums; }
.bar { height: 12px; border-radius: 6px; background: #e6e3da; overflow: hidden; }
.bar i { display: block; height: 100%; background: #1c4a3c; border-radius: 6px; }
.bar.warn i { background: #8a6a1e; }
.shots { display: flex; gap: 40px; justify-content: center; }
.shot { height: 440px; border-radius: 28px; border: 1px solid #e6e3da; }
.cover { background: #1c4a3c; color: #fff; justify-content: center; }
.cover .kick { color: #cfe3d9; }
.cover h1 { font-size: 76px; margin: 14px 0 18px; }
.cover p { font-size: 24px; color: #cfe3d9; margin: 0; }
.cover .ic { width: 64px; height: 64px; color: #cfe3d9; margin-bottom: 28px; }
.cover .foot { color: #8fb3a3; }
"""


def build():
    n = len(slides) + 1
    pages = [f"""<section class="page cover">{ic("sprout")}<div class="kick">Theory of Everything</div>
<h1>LifeThrift</h1><p>The whole app, one idea per page.</p>
<div class="foot"><span>Version {VERSION}</span><span>1 / {n}</span></div></section>"""]
    for i, (kick, title, body, note) in enumerate(slides, start=2):
        pages.append(f"""<section class="page"><div class="kick">{kick}</div><h1>{title}</h1>{body}
{f'<div class="note">{note}</div>' if note else ''}
<div class="foot"><span>LifeThrift {VERSION} · Theory of Everything</span><span>{i} / {n}</span></div></section>""")
    html = f"<!doctype html><html><head><meta charset='utf-8'><title>LifeThrift: Theory of Everything</title><style>{CSS}</style></head><body>{''.join(pages)}</body></html>"
    OUT_HTML.write_text(html)
    from playwright.sync_api import sync_playwright
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = b.new_page(viewport={"width": 1280, "height": 720})
        pg.goto(OUT_HTML.as_uri())
        pg.wait_for_timeout(300)
        # A page whose content runs past the bottom would be cut off in print: stop instead.
        over = pg.evaluate("[...document.querySelectorAll('.page')].map((p,i)=>[i+1,p.scrollHeight>p.clientHeight+1]).filter(x=>x[1]).map(x=>x[0])")
        if over:
            sys.exit(f"pages too full: {over}")
        pg.pdf(path=str(OUT_PDF), width="1280px", height="720px", print_background=True)
        b.close()
    print(f"{OUT_PDF.relative_to(ROOT)}: {n} pages")


if __name__ == "__main__":
    build()
