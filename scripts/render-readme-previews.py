"""Export README images from the localized pages in the sibling iPaste_website checkout.

Install Pillow, beautifulsoup4, playwright and qrcode, then run
`playwright install chromium` and `python scripts/render-readme-previews.py`.
Use --browser to select an existing Chromium executable or --locale to export one language.
Use --clipboard-menu to export the clipboard preview with the image context menu.
"""

import argparse
import base64
import json
import re
from io import BytesIO
from pathlib import Path

import qrcode
from bs4 import BeautifulSoup
from PIL import Image
from playwright.sync_api import sync_playwright


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "docs/assets/screenshots"
LAYOUT = ROOT / "scripts/readme-previews"
SCENES = {
    "clipboard": ".hero-preview",
    "lan-share": '[data-demo="share"]',
    "authenticator": '[data-demo="auth"]',
}
# A documentation address with the same shape as a desktop share URL.
SHARE_URL = "http://192.0.2.24:52018/s/0ff6bc4e92e74423b61a96decfdb7410"


def data_uri(data, mime):
    return f"data:{mime};base64,{base64.b64encode(data).decode('ascii')}"


def stylesheet(public):
    def embed_font(match):
        font = public / match[1].lstrip("/")
        return f"url({data_uri(font.read_bytes(), 'font/woff2')})"

    fonts = (public / "styles/fonts.css").read_text(encoding="utf-8")
    styles = [re.sub(r"url\((/assets/fonts/[^)]+)\)", embed_font, fonts)]
    for name in ("site.css", "demos.css"):
        styles.append((public / "styles" / name).read_text(encoding="utf-8"))
    return "\n".join([*styles, (LAYOUT / "portrait.css").read_text(encoding="utf-8")])


def share_state(frame, messages, qr):
    del frame.select_one("[data-share]")["hidden"]
    frame.select_one("[data-preparing]")["hidden"] = ""
    del frame.select_one("[data-shared]")["hidden"]
    frame.select_one("[data-qr]")["src"] = qr
    frame.select_one("[data-share-url]")["value"] = SHARE_URL
    frame.select_one('[data-i18n="demo.shareHint"]').string = messages["share.qr"]
    frame.select_one("[data-expiry]").string = messages["share.remaining"].format(time="4:52")


def character_metric(locale):
    catalog = (ROOT / "src/i18n/locales" / f"{locale}.ts").read_text(encoding="utf-8")
    match = re.search(r'^\s*"stats\.chars":\s*(".*"),?$', catalog, re.MULTILINE)
    if not match:
        raise ValueError(f"Missing stats.chars in the {locale} desktop catalog")
    return json.loads(match[1])


def render_locale(page, site, locale, css, qr, copy, clipboard_menu):
    public = site / "public"
    source = public / ("" if locale == "en" else locale) / "index.html"
    home = BeautifulSoup(source.read_text(encoding="utf-8"), "html.parser")
    messages = json.loads((site / "content/home-locales" / f"{locale}.json").read_text(encoding="utf-8"))
    messages["stats.chars"] = character_metric(locale)
    sprite = home.select_one("#i-search").find_parent("svg")
    frames = {name: home.select_one(selector) for name, selector in SCENES.items()}
    share_state(frames["lan-share"], messages, qr)

    panels = []
    logo = data_uri((ROOT / "src-tauri/icons/tray-icon@2x.png").read_bytes(), "image/png")
    for name, frame in frames.items():
        frame.select_one(".aw__brand img")["src"] = logo
        for img in frame.select('img[src^="/assets/"]'):
            asset = public / img["src"].lstrip("/")
            mime = "image/svg+xml" if asset.suffix == ".svg" else f"image/{asset.suffix[1:]}"
            img["src"] = data_uri(asset.read_bytes(), mime)
        panels.append(f'<div class="capture" id="{name}">{frame}</div>')

    page.set_content(f'<!doctype html><html lang="{locale}"><meta charset="utf-8">'
                     f'<style>{css}</style><body>{sprite}{"".join(panels)}</body></html>')
    page.add_script_tag(path=LAYOUT / "scenes.js")
    page.evaluate("renderReadmePreviews", {
        "locale": locale, "messages": messages, "copy": copy, "clipboardMenu": clipboard_menu,
    })
    page.evaluate("document.fonts.ready")
    page.evaluate("Promise.all([...document.images].map(image => image.decode()))")
    directory = OUTPUT / locale
    directory.mkdir(parents=True, exist_ok=True)
    filenames = {"clipboard": "clipboard-menu"} if clipboard_menu else {name: name for name in frames}
    for name, filename in filenames.items():
        page.locator(".capture").evaluate_all(
            "(frames, id) => frames.forEach(frame => { frame.hidden = frame.id !== id; })", name)
        frame = page.locator(f"#{name}")
        # Localized line heights can be fractional. Paint the background through the final capture pixel.
        frame.evaluate("el => { el.style.minHeight = Math.ceil(el.getBoundingClientRect().height) + 'px'; }")
        frame.evaluate("checkPreviewGeometry")
        capture = frame.screenshot(omit_background=True, animations="disabled")
        with Image.open(BytesIO(capture)) as image:
            image.save(directory / f"{filename}.webp", quality=94, method=5)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--site", type=Path, default=ROOT.parent / "iPaste_website")
    parser.add_argument("--browser", type=Path)
    locales = sorted(path.stem for path in (ROOT / "src/i18n/locales").glob("*.ts"))
    parser.add_argument("--locale", choices=locales)
    parser.add_argument("--clipboard-menu", action="store_true")
    args = parser.parse_args()
    css = stylesheet(args.site / "public")
    copy = json.loads((LAYOUT / "content.json").read_text(encoding="utf-8"))
    buffer = BytesIO()
    # Preserve integral QR modules in both the CSS-size rendering and the 2× export.
    qrcode.make(SHARE_URL, box_size=6).save(buffer, format="PNG")
    qr = data_uri(buffer.getvalue(), "image/png")
    with sync_playwright() as engine:
        browser = engine.chromium.launch(executable_path=args.browser, headless=True)
        # The 512 px desktop panel has a 16 px margin on each side. Its three rows set the image height.
        page = browser.new_page(viewport={"width": 544, "height": 700}, device_scale_factor=2,
                                reduced_motion="reduce", offline=True)
        selected = [args.locale] if args.locale else locales
        for locale in selected:
            render_locale(page, args.site, locale, css, qr, copy[locale], args.clipboard_menu)
        browser.close()


if __name__ == "__main__":
    main()
