from pathlib import Path

from PIL import Image, ImageDraw


HERE = Path(__file__).parent
BASELINE = HERE / "baseline-user-recording-frame-selected.jpg"
OVERFLOW = HERE / "baseline-user-recording-board-modal-overflow.jpg"
OUTPUT = HERE / "mockup-board-modal-confined-to-studio.png"


def main() -> None:
    baseline = Image.open(BASELINE).convert("RGBA")
    overflow = Image.open(OVERFLOW).convert("RGBA")
    if baseline.size != overflow.size:
        raise ValueError(f"Capture sizes differ: {baseline.size} vs {overflow.size}")

    width, height = baseline.size
    # Measured from the user recording: Studio workspace ends before the dock.
    # Runtime code uses the live egui navigation rectangle instead of this pixel value.
    studio_right = min(1301, width)
    panel_rect = (8, 207, min(1293, studio_right - 8), min(1019, height - 8))

    dim = Image.new("RGBA", baseline.size, (0, 0, 0, 0))
    ImageDraw.Draw(dim).rectangle(
        (0, 0, studio_right - 1, height - 1), fill=(0, 0, 0, 132)
    )
    result = Image.alpha_composite(baseline, dim)

    panel_mask = Image.new("L", baseline.size, 0)
    ImageDraw.Draw(panel_mask).rounded_rectangle(panel_rect, radius=10, fill=255)
    result.paste(overflow, (0, 0), panel_mask)
    ImageDraw.Draw(result).rounded_rectangle(
        panel_rect, radius=10, outline=(16, 156, 128, 255), width=1
    )

    result.convert("RGB").save(OUTPUT, quality=95)
    print(OUTPUT)


if __name__ == "__main__":
    main()
