from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw


ROOT = Path(__file__).parent
SOURCE = ROOT / "baseline-user-annotated-1280x820.png"
OUTPUT = ROOT / "proposal-1280x820.png"


def remove_red_annotation(image: Image.Image) -> Image.Image:
    original = np.asarray(image.convert("RGB"))
    pixels = original.copy()
    region = original[65:190, 1160:1280]
    core = (
        (region[:, :, 0] > 140)
        & (region[:, :, 1] < 150)
        & (region[:, :, 2] < 150)
        & (region[:, :, 0] > region[:, :, 1] * 1.2)
        & (region[:, :, 0] > region[:, :, 2] * 1.2)
    )
    mask = np.zeros(original.shape[:2], dtype=bool)
    mask[65:190, 1160:1280] = core
    for _ in range(2):
        padded = np.pad(mask, 1)
        mask = np.logical_or.reduce(
            [padded[dy : dy + mask.shape[0], dx : dx + mask.shape[1]]
             for dy in range(3) for dx in range(3)]
        )

    # The guide crosses a flat empty viewport. Copy nearby unmarked pixels
    # instead of repeatedly averaging through the red line.
    for y, x in zip(*np.nonzero(mask)):
        for radius in range(1, 8):
            samples = []
            for dy in range(-radius, radius + 1):
                for dx in range(-radius, radius + 1):
                    if max(abs(dx), abs(dy)) != radius:
                        continue
                    sample_y, sample_x = y + dy, x + dx
                    if (0 <= sample_y < mask.shape[0]
                            and 0 <= sample_x < mask.shape[1]
                            and not mask[sample_y, sample_x]):
                        samples.append(original[sample_y, sample_x])
            if samples:
                pixels[y, x] = np.median(samples, axis=0).astype(np.uint8)
                break
    return Image.fromarray(pixels, "RGB")


def main() -> None:
    source = Image.open(SOURCE).convert("RGB")
    if source.size == (1281, 821):
        source = source.crop((0, 0, 1280, 820))
    if source.size != (1280, 820):
        raise ValueError(f"Expected 1280x820, got {source.size}")
    cleaned = remove_red_annotation(source)
    result = source.copy()
    result.paste(cleaned.crop((0, 37, 1280, 781)), (0, 5))
    result.paste(cleaned.crop((0, 748, 1280, 781)), (0, 748))
    result.paste(cleaned.crop((0, 781, 1280, 820)), (0, 781))

    # Reserve the right edge for the existing 32x30 Browser toggle. Moving the
    # existing toolbar group left gives it a 10px outer inset and an 11px gap.
    toolbar = result.crop((899, 9, 1280, 44))
    header_fill = result.getpixel((40, 12))
    result.paste(header_fill, (847, 9, 1280, 44))
    result.paste(toolbar, (847, 9))
    browser_toggle = source.crop((1238, 5, 1270, 35))
    result.paste(browser_toggle, (1237, 9))

    # Clear the remaining antialiased edge of the red annotation. It lies only
    # on the empty strip under the header and the blank viewport.
    draw = ImageDraw.Draw(result)
    header_fill = result.getpixel((40, 12))
    viewport_fill = result.getpixel((800, 200))
    draw.line((1272, 44, 1259, 60), fill=header_fill, width=13)
    draw.line((1259, 60, 1171, 153), fill=viewport_fill, width=12)

    result.save(OUTPUT, optimize=True)
    print(f"Wrote {OUTPUT}")


if __name__ == "__main__":
    main()
