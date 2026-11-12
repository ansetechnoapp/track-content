from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).parent
BASE = ROOT / "baseline"
FONT = Path("C:/Windows/Fonts/segoeui.ttf")
FONT_BOLD = Path("C:/Windows/Fonts/seguisb.ttf")


def f(size: int, bold: bool = False):
    return ImageFont.truetype(str(FONT_BOLD if bold else FONT), size)


def text(draw, xy, value, size=12, color="#e0e5e5", bold=False):
    draw.text(xy, value, font=f(size, bold), fill=color)


def button(draw, box, label, enabled=True, primary=False):
    fill = "#00c1cd" if primary and enabled else ("#3b3b3b" if enabled else "#2b2b2b")
    outline = "#00c1cd" if primary and enabled else "#404040"
    draw.rounded_rectangle(box, radius=6, fill=fill, outline=outline, width=1)
    color = "#06282b" if primary and enabled else ("#e0e5e5" if enabled else "#6e6e6e")
    box_h = box[3] - box[1]
    text(draw, (box[0] + 12, box[1] + (box_h - 16) // 2), label, 12, color, primary)


def source_proposal():
    image = Image.open(BASE / "audio-sources-live.png").convert("RGB")
    d = ImageDraw.Draw(image)
    # Replace only the current empty list area; shell and surrounding panels stay live.
    d.rectangle((16, 218, 430, 566), fill="#262626")
    text(d, (24, 225), "Rendus à écouter et valider", 13, "#e0e5e5", True)
    button(d, (333, 219, 420, 249), "Actualiser")

    # Real completed narration result from the current Chevaline project.
    d.rounded_rectangle((22, 260, 422, 430), radius=6, fill="#2b2b2b", outline="#404040", width=1)
    d.rounded_rectangle((22, 260, 26, 430), radius=2, fill="#00c1cd")
    text(d, (36, 273), "Narration duo v2", 14, "#e0e5e5", True)
    d.rounded_rectangle((303, 270, 409, 293), radius=10, fill="#3b3021", outline="#8a7043", width=1)
    text(d, (313, 274), "À écouter", 10, "#d0a964", True)
    text(d, (36, 301), "15 min 43 s  ·  Edge TTS", 12, "#c9c9c9")
    text(d, (36, 322), "Le Conteur · Vivienne  +  L’Enquêteur · Rémy", 11, "#9c9c9c")
    text(d, (36, 346), "2 voix  ·  52 répliques  ·  2 908 mots", 11, "#9c9c9c")
    d.line((36, 371, 407, 371), fill="#404040", width=1)
    text(d, (36, 380), "Sous-titres par réplique disponibles", 10, "#9c9c9c")
    text(d, (36, 397), "Repères mot à mot incomplets", 10, "#d0a964")
    button(d, (36, 438, 221, 472), "Écouter et valider", primary=True)
    text(d, (230, 448), "Le rendu reste dans le dossier du projet", 10, "#9c9c9c")

    d.line((24, 489, 420, 489), fill="#404040", width=1)
    text(d, (24, 506), "Aucun clip audio dans la composition.", 11, "#9c9c9c")
    return image


def review_proposal():
    image = Image.open(BASE / "tts-generation-live.png").convert("RGB")
    d = ImageDraw.Draw(image)
    # Replace the current generation form with the proposed review state.
    d.rounded_rectangle((350, 70, 930, 790), radius=8, fill="#262626", outline="#404040", width=1)
    text(d, (368, 91), "Écoute du rendu", 16, "#e0e5e5", True)
    text(d, (368, 120), "Narration duo v2 · Le Conteur + L’Enquêteur", 12, "#9c9c9c")
    d.rounded_rectangle((889, 84, 914, 109), radius=5, fill="#3b3b3b", outline="#404040")
    text(d, (897, 86), "×", 17, "#9c9c9c")

    d.rounded_rectangle((368, 151, 912, 183), radius=5, fill="#2b2b2b", outline="#404040")
    d.ellipse((381, 163, 389, 171), fill="#d0a964")
    text(d, (399, 158), "À écouter en entier pour activer la validation", 11, "#d0a964", True)

    d.rounded_rectangle((368, 197, 912, 284), radius=6, fill="#2b2b2b", outline="#404040")
    text(d, (384, 208), "VOIX DU RENDU", 10, "#9c9c9c", True)
    text(d, (384, 232), "Le Conteur", 12, "#e0e5e5", True)
    text(d, (384, 251), "Vivienne · naturel", 10, "#9c9c9c")
    d.line((622, 220, 622, 270), fill="#404040", width=1)
    text(d, (644, 232), "L’Enquêteur", 12, "#e0e5e5", True)
    text(d, (644, 251), "Rémy · dynamique", 10, "#9c9c9c")

    d.rounded_rectangle((368, 298, 912, 405), radius=6, fill="#2b2b2b", outline="#404040")
    d.ellipse((384, 321, 424, 361), fill="#3b3b3b", outline="#00c1cd", width=1)
    d.polygon(((400, 331), (400, 351), (414, 341)), fill="#00c1cd")
    text(d, (438, 318), "00:00", 11, "#00c1cd")
    text(d, (851, 318), "15:43", 11, "#9c9c9c")
    d.rounded_rectangle((438, 348, 884, 354), radius=3, fill="#404040")
    d.ellipse((435, 344, 445, 354), fill="#ffffff")
    text(d, (438, 373), "Écoute complète requise", 10, "#9c9c9c")
    text(d, (842, 372), "Volume  100%", 10, "#9c9c9c")

    text(d, (368, 419), "AUDIT DU RENDU", 10, "#9c9c9c", True)
    text(d, (368, 440), "2 908 mots · 18 139 caractères parlés · MP3 vérifié", 11, "#c9c9c9")
    d.rounded_rectangle((368, 464, 912, 520), radius=5, fill="#332e23", outline="#796741")
    text(d, (384, 475), "Synchronisation par réplique", 11, "#d0a964", True)
    text(d, (384, 494), "Le repérage mot à mot est incomplet. Le SRT par réplique reste disponible.", 10, "#d0a964")

    d.rounded_rectangle((368, 535, 912, 663), radius=6, fill="#262626", outline="#404040")
    text(d, (384, 548), "SCRIPT ASSOCIÉ", 10, "#9c9c9c", True)
    text(d, (384, 573), "Le texte et les empreintes sont liés à ce rendu.", 11, "#e0e5e5")
    text(d, (384, 599), "Source : narration-v2-editorial-pass.txt", 10, "#9c9c9c")
    text(d, (384, 623), "Les modifications du texte nécessitent un nouveau rendu.", 10, "#9c9c9c")

    d.line((368, 705, 912, 705), fill="#404040", width=1)
    button(d, (368, 735, 465, 769), "Fermer")
    button(d, (606, 735, 755, 769), "Valider la narration", enabled=False)
    button(d, (765, 735, 912, 769), "Insérer dans la timeline", enabled=False, primary=True)
    return image


def duo_generation_proposal():
    image = Image.open(BASE / "tts-generation-live.png").convert("RGB")
    d = ImageDraw.Draw(image)
    d.rounded_rectangle((350, 70, 930, 790), radius=8, fill="#262626", outline="#404040", width=1)
    text(d, (368, 91), "Générer une voix", 16, "#e0e5e5", True)
    text(d, (785, 95), "Edge TTS", 11, "#00c1cd", True)
    text(d, (849, 95), "Google Gemini", 10, "#9c9c9c")
    d.line((368, 125, 912, 125), fill="#404040", width=1)

    text(d, (368, 145), "Mode de narration", 12, "#e0e5e5", True)
    button(d, (368, 171, 505, 204), "Voix unique")
    button(d, (512, 171, 649, 204), "Duo", primary=True)
    text(d, (368, 220), "Deux rôles · une seule piste Voix off après validation", 10, "#9c9c9c")

    text(d, (368, 255), "Manifeste du duo", 12, "#e0e5e5", True)
    text(d, (368, 277), "Choisis le manifeste situé dans production/ du projet actif.", 10, "#9c9c9c")
    d.rounded_rectangle((368, 301, 788, 337), radius=5, fill="#202020", outline="#404040", width=1)
    text(d, (380, 311), "…\\production\\narration-v2-duo-manifest.json", 10, "#c9c9c9")
    button(d, (798, 301, 912, 337), "Parcourir…")

    d.rounded_rectangle((368, 357, 912, 508), radius=6, fill="#2b2b2b", outline="#404040", width=1)
    text(d, (384, 371), "RÔLES DÉCLARÉS", 10, "#9c9c9c", True)
    text(d, (384, 397), "Le Conteur", 12, "#e0e5e5", True)
    text(d, (384, 420), "Vivienne · naturelle", 10, "#9c9c9c")
    d.line((622, 393, 622, 464), fill="#404040", width=1)
    text(d, (644, 397), "L’Enquêteur", 12, "#e0e5e5", True)
    text(d, (644, 420), "Rémy · dynamique", 10, "#9c9c9c")
    text(d, (384, 470), "Le texte source reste inchangé; le rendu est ajouté aux résultats du projet.", 10, "#9c9c9c")

    d.rounded_rectangle((368, 528, 912, 622), radius=6, fill="#332e23", outline="#796741")
    text(d, (384, 544), "Écoute et validation dans Studio", 11, "#d0a964", True)
    text(d, (384, 566), "Après la génération, ouvre le rendu dans Sources et écoute le MP3 complet.", 10, "#d0a964")
    text(d, (384, 585), "Aucune insertion dans la timeline avant ton action explicite.", 10, "#d0a964")

    d.line((368, 705, 912, 705), fill="#404040", width=1)
    button(d, (368, 735, 465, 769), "Fermer")
    button(d, (743, 735, 912, 769), "Générer le duo", primary=True)
    return image


source_proposal().save(ROOT / "proposal-audio-sources.png")
review_proposal().save(ROOT / "proposal-review-modal.png")
duo_generation_proposal().save(ROOT / "proposal-duo-generation.png")
print("Rendered Studio audio result and duo generation proposals at 1280x820.")
