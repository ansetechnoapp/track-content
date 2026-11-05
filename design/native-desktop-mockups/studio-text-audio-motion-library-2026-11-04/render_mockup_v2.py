from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


ROOT = Path(__file__).parent
BASE = ROOT / "baseline" / "live-text-audio-1920x1028.png"
OUTPUT = ROOT / "mockup" / "proposal-v2-wide-1920x1028.png"

FONT = Path("C:/Windows/Fonts/segoeui.ttf")
FONT_BOLD = Path("C:/Windows/Fonts/segoeuib.ttf")

BG = "#18191E"
PANEL = "#1D1E23"
CARD = "#222329"
STROKE = "#35363D"
TEXT = "#E2E3E5"
MUTED = "#A0A2A8"
CYAN = "#00C1CD"
ORANGE = "#F4A62A"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONT_BOLD if bold else FONT), size)


def main() -> None:
    image = Image.open(BASE).convert("RGB")
    draw = ImageDraw.Draw(image)

    # Keep the observed Studio shell, preview, inspector, and timeline intact.
    # Replace only the contents of the left panel with the proposed library.
    draw.rectangle((10, 118, 526, 662), fill=BG)
    draw.line((18, 163, 518, 163), fill=STROKE, width=1)

    draw.text((18, 135), "SCRIPT SOURCE", fill=MUTED, font=font(11, True))
    draw.text((122, 135), "Mises en scène", fill=CYAN, font=font(11, True))
    draw.text((247, 135), "Bibliothèque", fill=TEXT, font=font(11))
    draw.line((121, 161, 216, 161), fill=CYAN, width=2)

    draw.text((18, 178), "MODÈLES DE TEXTE ANIMÉ · 3 modèles", fill=CYAN, font=font(10, True))
    draw.text((18, 194), "Prévisualise, puis applique si le mouvement sert le message.", fill=MUTED, font=font(9))

    cards = [
        (211, "MOT!", "Mot cinétique 2D", "Entrée, accent bref, sortie douce", True, ORANGE),
        (260, "TEXTE", "Carte encadrée", "Un titre dans un cadre animé", False, CYAN),
        (309, "≡", "Liste séquencée", "Une ligne apparaît après l’autre", False, CYAN),
    ]
    for y, badge, title, description, selected, accent in cards:
        draw.rounded_rectangle(
            (18, y, 516, y + 43),
            radius=6,
            fill=CARD,
            outline=CYAN if selected else STROKE,
            width=2 if selected else 1,
        )
        draw.rounded_rectangle((27, y + 5, 80, y + 38), radius=4, fill="#15161A", outline=STROKE)
        draw.text((32, y + 14), badge, fill=accent, font=font(9, True))
        draw.text((91, y + 4), title, fill=TEXT, font=font(11, True))
        draw.text((91, y + 22), description, fill=MUTED, font=font(9))

    draw.rounded_rectangle((18, 362, 516, 585), radius=6, fill="#17181C", outline=STROKE)
    draw.text((29, 371), "Faire sentir une idée sans couvrir l’image.", fill=TEXT, font=font(10, True))
    draw.text((29, 390), "À utiliser : accroche, révélation ou phrase courte.", fill=MUTED, font=font(9))
    draw.text((29, 407), "Pixi · export HyperFrames à qualifier visuellement", fill=MUTED, font=font(8))
    draw.text((29, 424), "Passage cible", fill=MUTED, font=font(9))
    draw.rounded_rectangle((29, 437, 505, 458), radius=4, fill="#202126", outline=STROKE)
    draw.text((39, 443), "Le panache blanc s’épaissit… · 10–20 s", fill=TEXT, font=font(9))
    draw.text((29, 463), "Texte source du passage", fill=MUTED, font=font(8))
    draw.text((29, 475), "Le panache blanc s’épaissit autour du goulot.", fill=TEXT, font=font(8))
    draw.rounded_rectangle((29, 486, 505, 508), radius=4, fill="#202126", outline=STROKE)
    draw.text((39, 492), "Optionnel · reformuler pour le texte graphique", fill=MUTED, font=font(8))
    draw.text((29, 513), "Mot accentué", fill=MUTED, font=font(8))
    draw.rounded_rectangle((29, 525, 505, 547), radius=4, fill="#202126", outline=STROKE)
    draw.text((39, 531), "Accent défini dans le passage", fill=TEXT, font=font(8))
    draw.text((29, 553), "Durée · 3,0 s", fill=MUTED, font=font(8))
    draw.rounded_rectangle((126, 565, 370, 569), radius=2, fill="#3C3D43")
    draw.rounded_rectangle((126, 565, 214, 569), radius=2, fill=CYAN)
    draw.ellipse((207, 560, 219, 574), fill="#E5E6E8")

    draw.rounded_rectangle((18, 596, 262, 633), radius=6, fill="#26272D", outline=STROKE)
    draw.text((47, 607), "Prévisualiser dans le lecteur partagé", fill=TEXT, font=font(9, True))
    draw.rounded_rectangle((271, 596, 516, 633), radius=6, fill=CYAN)
    draw.text((333, 607), "Appliquer ce modèle", fill="#06191B", font=font(10, True))

    # Illustrative static frame only. It does not claim that a preview renderer
    # or the pictured animation exists in the current build.
    draw.rounded_rectangle((866, 186, 1080, 215), radius=4, fill="#11272A")
    draw.text((878, 194), "MAQUETTE STATIQUE · EXEMPLE", fill=CYAN, font=font(9, True))
    draw.text((871, 323), "le panache", fill="#E6E5DE", font=font(17, True))
    draw.text((871, 350), "S’ÉPAISSIT", fill=ORANGE, font=font(27, True))
    draw.rounded_rectangle((873, 389, 1048, 393), radius=2, fill=CYAN)
    draw.text((871, 408), "autour du goulot", fill="#B8B8B2", font=font(12))
    draw.text((872, 588), "image témoin fixe · mouvement non démontré", fill="#C8B77F", font=font(8))

    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    image.save(OUTPUT)
    print(OUTPUT)


if __name__ == "__main__":
    main()
