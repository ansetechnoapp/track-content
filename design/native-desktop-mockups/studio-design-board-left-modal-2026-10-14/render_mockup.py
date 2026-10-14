from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
SOURCE = (
    REPO
    / "design/native-desktop-mockups/studio-rebuild-2026-10-13/post-build-2026-10-13/design-final-v5"
)
FONT_DIR = Path(r"C:\Windows\Fonts")

INK = "#0E1416"
PANEL = "#141D21"
EDGE = "#2D3E42"
TEXT = "#E8F0ED"
MUTED = "#9BAEAA"
MINT = "#34D6AC"
AMBER = "#F0B44A"
DISABLED = "#222C2F"


def font(size: int, bold: bool = False):
    filename = "segoeuib.ttf" if bold else "segoeui.ttf"
    fallback = "arialbd.ttf" if bold else "arial.ttf"
    candidate = FONT_DIR / filename
    if not candidate.exists():
        candidate = FONT_DIR / fallback
    return ImageFont.truetype(str(candidate), size)


def label(draw, xy, text, size=13, fill=TEXT, bold=False):
    draw.text(xy, text, fill=fill, font=font(size, bold))


def button(draw, box, text, width, disabled=False):
    x, y = box
    height = 28
    fill = DISABLED if disabled else "#1A262A"
    edge = "#344145" if disabled else EDGE
    ink = "#71817E" if disabled else MUTED
    draw.rounded_rectangle((x, y, x + width, y + height), radius=4, fill=fill, outline=edge, width=1)
    text_font = font(11)
    bbox = draw.textbbox((0, 0), text, font=text_font)
    text_width = bbox[2] - bbox[0]
    text_height = bbox[3] - bbox[1]
    draw.text(
        (x + (width - text_width) / 2, y + (height - text_height) / 2 - 1),
        text,
        fill=ink,
        font=text_font,
    )


def main():
    base = Image.open(SOURCE / "frame-1600x1000.png").convert("RGBA")
    board = Image.open(SOURCE / "board-1600x1000.png").convert("RGBA")

    # Mark the board trigger as open beneath the modal backdrop.
    nav = ImageDraw.Draw(base)
    nav.rounded_rectangle(
        (16, 131, 183, 170),
        radius=6,
        fill="#183C35",
        outline="#18735F",
        width=1,
    )
    label(nav, (36, 144), "Frames de conception", 12, "#9CB8B0", True)

    scrim = Image.new("RGBA", base.size, (5, 9, 10, 132))
    base.alpha_composite(scrim)
    draw = ImageDraw.Draw(base)

    left, top, width, bottom = 18, 188, 704, 982
    right = left + width
    draw.rounded_rectangle(
        (left, top, right, bottom),
        radius=12,
        fill=PANEL,
        outline="#109C80",
        width=1,
    )

    label(draw, (left + 16, top + 14), "Frames de conception", 20)
    button(draw, (right - 78, top + 12), "Fermer", 62)
    draw.line((left + 14, top + 48, right - 14, top + 48), fill=EDGE, width=1)

    label(draw, (left + 16, top + 61), "Diagnostic natif — fixture synthétique", 15)
    label(draw, (left + 16, top + 83), "PLANCHE · RÉVISION 5", 9, MUTED)
    button(draw, (left + 16, top + 112), "Valider la planche et autoriser l’animation", 286)
    button(draw, (left + 310, top + 112), "Actualiser la planche", 154)
    label(draw, (left + 16, top + 151), "3 scènes · proposition à vérifier", 13, MUTED)

    # Reuse the existing native scene lanes at 1:1 scale. The horizontal crop
    # represents the board's existing per-scene horizontal scrolling.
    scene_lanes = board.crop((8, 271, 690, 873))
    base.alpha_composite(scene_lanes, (left + 11, top + 192))

    # This marker is a mockup annotation, not part of the product UI.
    ImageDraw.Draw(base).rectangle((0, 996, 1600, 999), fill=AMBER)
    output = ROOT / "mockup-default-frame-review-left-board-modal.png"
    base.convert("RGB").save(output, optimize=True)
    print(output)


if __name__ == "__main__":
    main()
