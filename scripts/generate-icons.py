"""Build iPaste's desktop icons from the selected SVG pair (npm ci + Pillow)."""

from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory

from PIL import Image


ROOT = Path(__file__).resolve().parents[1]
BRANDING = ROOT / "assets" / "branding"
ARTWORK = BRANDING / "stack"
ICONS = ROOT / "src-tauri" / "icons"
TAURI = ROOT / "node_modules" / "@tauri-apps" / "cli" / "tauri.js"
MASTER_SIZE = 4096
ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)


def render_svg(source: Path, output: Path) -> None:
    # Request only a PNG so the CLI never overwrites the mobile icon sets.
    with TemporaryDirectory() as directory:
        subprocess.run(
            ["node", TAURI, "icon", source, "--output", directory, "--png", str(MASTER_SIZE)],
            cwd=ROOT, check=True,
        )
        png = Path(directory) / f"{MASTER_SIZE}x{MASTER_SIZE}.png"
        output.write_bytes(png.read_bytes())


def save_png(image: Image.Image, filename: str, size: int) -> None:
    # The SVG viewBox already includes the intended transparent margins.
    image.resize((size, size), Image.Resampling.LANCZOS).save(ICONS / filename)


def save_desktop_icons(app: Image.Image) -> None:
    for size in (32, 64, 128, 512):
        save_png(app, f"{size}x{size}.png", size)
    save_png(app, "128x128@2x.png", 256)
    save_png(app, "icon.png", 1024)
    for size in (30, 44, 71, 89, 107, 142, 150, 284, 310):
        save_png(app, f"Square{size}x{size}Logo.png", size)
    save_png(app, "StoreLogo.png", 50)
    app.save(ICONS / "icon.icns")

    ico_path = ICONS / "icon.ico"
    app.save(ico_path, sizes=[(size, size) for size in ICO_SIZES])
    # Tauri decodes the first ICO entry for native window title bars. Pillow writes
    # the smallest first; reorder directory entries without changing payload offsets.
    data = ico_path.read_bytes()
    count = struct.unpack_from("<H", data, 4)[0]
    entries = [data[6 + i * 16 : 6 + (i + 1) * 16] for i in range(count)]
    entries.sort(key=lambda entry: (entry[0] or 256) * (entry[1] or 256), reverse=True)
    ico_path.write_bytes(data[:6] + b"".join(entries) + data[6 + count * 16 :])


def main() -> None:
    ICONS.mkdir(parents=True, exist_ok=True)
    for name in ("app-source", "tray-source"):
        render_svg(ARTWORK / f"{name}.svg", BRANDING / f"{name}.png")
    with Image.open(BRANDING / "app-source.png") as app:
        save_desktop_icons(app)
    with Image.open(BRANDING / "tray-source.png") as tray:
        for name in ("tray-icon", "tray-icon-windows"):
            save_png(tray, f"{name}.png", 64)
            save_png(tray, f"{name}@2x.png", 128)
    print("Generated 4K masters, desktop PNG, ICO, ICNS and tray icons.")


if __name__ == "__main__":
    main()
