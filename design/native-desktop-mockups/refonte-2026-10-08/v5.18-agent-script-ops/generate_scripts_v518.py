from pathlib import Path
import sys
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE / "native"
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(HERE.parent / "v5.14-compilation-control"))

from generate_compilation_v514 import (  # noqa: E402
    AMBER,
    AMBER_DARK,
    BLUE,
    BLUE_DARK,
    CARD,
    CARD2,
    HEAD,
    LINE,
    MED,
    MICRO,
    MUTED,
    PANEL,
    REG,
    SMALL,
    SUBTLE,
    TEXT,
    TITLE,
    Canvas,
    shell,
)

PROJECT_TITLE = "Diagnostic natif — fixture synthétique"
PROJECT_ID = "gui-fixture"
DRAFT_ID = "GUI-FIXTURE-DRAFT"
MODULE_DESCRIPTION = "Rechercher les scripts déclarés, précontrôler une demande, confirmer son périmètre et suivre son exécution."
NATIVE_STATUS = "Catalogue fermé de commandes; aucun shell libre; précontrôle et confirmation Desktop avant toute écriture ou tout rendu."
GREEN = "#83d8ae"
GREEN_DARK = "#1c3a31"
RED = "#ff8c91"
RED_DARK = "#472b31"
CYAN = "#83cfdf"
CYAN_DARK = "#1f3c49"
BLACK = "#080d14"


def base():
    c = Canvas()
    shell(
        c,
        selected_tab="Scripts agents",
        context_active=True,
        module_category="Agents · commandes contrôlées",
        module_description=MODULE_DESCRIPTION,
        native_status=NATIVE_STATUS,
        active_project_title=PROJECT_TITLE,
        project_association=f"projectId {PROJECT_ID} · draftId lié {DRAFT_ID}",
    )
    return c


def page_heading(c, title, subtitle, eyebrow="AGENTS   /   SCRIPTS NATIFS"):
    c.text(96, 111, eyebrow, MICRO, BLUE)
    c.text(96, 133, title, TITLE)
    c.text(98, 169, subtitle, SMALL, MUTED)


def project_strip(c, right_label="0 exécution en cours"):
    c.card(96, 194, 1152, 76, fill="#142338", outline="#46648a", radius=10)
    c.badge(112, 205, "PROJET ACTIF · FIXTURE SYNTHÉTIQUE", AMBER, AMBER_DARK, 218)
    c.text(112, 238, PROJECT_TITLE, MED)
    c.text(112, 256, f"projectId  {PROJECT_ID}     ·     draftId lié  {DRAFT_ID}", MICRO, MUTED)
    c.badge(1004, 218, right_label, CYAN, CYAN_DARK, 220)


def stages(c, active=0):
    labels = ["Catalogue", "Précontrôle", "Confirmation", "Résultats"]
    x0, y, w, gap = 96, 282, 276, 16
    for i, label in enumerate(labels):
        x = x0 + i * (w + gap)
        chosen = i == active
        done = i < active
        fill = BLUE_DARK if chosen else (GREEN_DARK if done else PANEL)
        outline = BLUE if chosen else (GREEN if done else LINE)
        fg = BLUE if chosen else (GREEN if done else SUBTLE)
        c.rect((x, y, x + w, y + 38), fill, outline, 7)
        c.text(x + 15, y + 19, f"0{i + 1}", MICRO, fg, "lm")
        c.text(x + 47, y + 19, label, SMALL, TEXT if chosen or done else MUTED, "lm")


def small_status(c, x, y, label, color=GREEN, fill=GREEN_DARK, width=None):
    c.badge(x, y, label, color, fill, width)


def rule(c, x1, y, x2, color=LINE):
    c.line((x1, y, x2, y), color, 1)


def labeled_value(c, x, y, label, value, width=450, mono=False):
    c.text(x, y, label.upper(), MICRO, SUBTLE)
    c.text(x, y + 21, value, SMALL if mono else MED, CYAN if mono else TEXT)
    if width:
        rule(c, x, y + 50, x + width)


def catalog():
    c = base()
    page_heading(
        c,
        "Scripts agents",
        "Parcours les commandes autorisées, puis ouvre leur précontrôle avant de démarrer quoi que ce soit.",
    )
    project_strip(c, "Aucune exécution active")
    stages(c, 0)

    # Distinct three-pane library: category, action index, and the selected action.
    c.card(96, 335, 248, 607, fill=PANEL, outline=LINE, radius=10)
    c.text(114, 354, "FAMILLES", MICRO, BLUE)
    c.text(114, 377, "Catalogue allowlisté", MED)
    c.text(114, 399, "95 commandes disponibles", MICRO, MUTED)
    rule(c, 114, 420, 326)
    families = [
        ("Tout le catalogue", "95", True),
        ("Diagnostic", "5", False),
        ("Animation · HyperFrames", "2", False),
        ("Audio · Audacity", "13", False),
        ("Production vidéo", "17", False),
        ("CapCut · Transitions", "4", False),
        ("Dossiers de production", "7", False),
    ]
    y = 435
    for label, count, selected in families:
        if selected:
            c.rect((106, y - 5, 334, y + 29), BLUE_DARK, BLUE, 6)
        c.text(118, y + 11, label, SMALL, TEXT if selected else MUTED, "lm")
        c.text(317, y + 11, count, MICRO, BLUE if selected else SUBTLE, "rm")
        y += 42
    c.text(114, 899, "Recherche et familles filtrent le même registre.", MICRO, SUBTLE)

    c.card(358, 335, 356, 607, fill=PANEL, outline=LINE, radius=10)
    c.text(376, 354, "ACTIONS", MICRO, BLUE)
    c.text(376, 377, "95 résultats", MED)
    c.rect((376, 399, 696, 432), BLACK, LINE, 5)
    c.text(390, 416, "Nom, famille ou identifiant…", SMALL, SUBTLE, "lm")
    rule(c, 376, 444, 696)
    actions = [
        ("Vérifier Node.js", "Diagnostic · lecture", "runtime.node-version", "selected"),
        ("Vérifier Python", "Diagnostic · lecture", "runtime.python-version", ""),
        ("Vérifier FFmpeg", "Diagnostic · lecture", "video.ffmpeg-version", ""),
        ("Contrôler les outils vidéo", "Diagnostic · lecture", "video.tools-check", ""),
        ("Créer des planches vidéo", "Analyse · rendu", "video.contact-sheets", ""),
        ("Précontrôler un Quiz vidéo", "Animation · lecture", "quiz-video.preflight", ""),
    ]
    y = 457
    for title, family, ident, state in actions:
        if state:
            c.rect((368, y - 5, 704, y + 65), CARD2, BLUE, 7, 2)
        c.text(382, y + 7, title, SMALL, TEXT, "lm")
        c.badge(382, y + 18, family, CYAN if "lecture" in family else AMBER,
                CYAN_DARK if "lecture" in family else AMBER_DARK, 152)
        c.text(382, y + 49, ident, MICRO, SUBTLE)
        y += 78

    c.card(728, 335, 520, 607, fill=PANEL, outline=LINE, radius=10)
    c.text(750, 354, "ACTION SÉLECTIONNÉE", MICRO, BLUE)
    c.text(750, 386, "Vérifier Node.js", HEAD)
    c.badge(750, 405, "LECTURE SEULE", GREEN, GREEN_DARK, 116)
    c.badge(877, 405, "2 s estimées", CYAN, CYAN_DARK, 105)
    c.wrap(750, 445, "Confirme que le runtime Node.js attendu par les scripts est disponible.", 467, SMALL, MUTED, 5)
    rule(c, 750, 495, 1226)
    c.text(750, 511, "CE QUE CETTE ACTION FERA", MICRO, BLUE)
    c.text(750, 537, "Commande fermée du registre", MED)
    c.text(750, 561, "node --version", SMALL, CYAN)
    c.text(750, 591, "Aucune saisie · aucun fichier modifié", MICRO, SUBTLE)
    rule(c, 750, 620, 1226)
    c.text(750, 640, "RÉSULTAT ATTENDU", MICRO, BLUE)
    c.text(750, 667, "Version Node.js dans le journal", SMALL, TEXT)
    c.text(750, 707, "GARDE-FOU", MICRO, BLUE)
    c.wrap(750, 731, "Le précontrôle affiche le plan exact. Les rendus et écritures réclament ensuite une confirmation Desktop.", 455, SMALL, MUTED, 5)
    c.button(750, 868, 231, "Précontrôler cette action", primary=True, h=42)
    c.button(991, 868, 235, "Actualiser le registre", h=42)
    c.text(750, 920, "Aucun script n’a été exécuté dans cette maquette.", MICRO, SUBTLE)
    c.im.save(OUT / "scripts-catalogue-three-pane.png")
    return c


def review():
    c = base()
    page_heading(
        c,
        "Rendre la composition HyperFrames",
        "Examine la cible, le plan résolu et les ressources avant la confirmation Desktop.",
        "SCRIPTS AGENTS   /   ANIMATION · HYPERFRAMES   /   PRÉCONTRÔLE",
    )
    project_strip(c, "ÉTAT ILLUSTRATIF · aucun run")
    stages(c, 2)

    c.text(96, 337, "ÉTAPE 03 · CONFIRMATION DES PARAMÈTRES", MICRO, AMBER)
    c.text(96, 360, "Vérifie exactement ce qui sera lancé", HEAD)
    c.text(98, 389, "Les valeurs ci-dessous sont synthétiques; aucun plan réel n’a été demandé.", SMALL, MUTED)

    c.card(96, 422, 490, 508, fill=PANEL, outline=LINE, radius=10)
    c.text(118, 444, "PÉRIMÈTRE VERROUILLÉ", MICRO, BLUE)
    c.badge(118, 466, "CIBLE DU PROJET ACTIF", CYAN, CYAN_DARK, 168)
    labeled_value(c, 118, 511, "Projet Desktop", PROJECT_TITLE, 440)
    labeled_value(c, 118, 578, "projectId transmis", PROJECT_ID, 440, mono=True)
    labeled_value(c, 118, 645, "Qualité enregistrée", "preview · valeur du registre", 440)
    c.text(118, 718, "RESSOURCES DÉCLARÉES", MICRO, BLUE)
    c.badge(118, 742, "Profil rendu", CYAN, CYAN_DARK, 106)
    c.badge(236, 742, "1 536 Mio", CYAN, CYAN_DARK, 95)
    c.badge(343, 742, "2 CPU", CYAN, CYAN_DARK, 82)
    c.badge(437, 742, "heavy-render", AMBER, AMBER_DARK, 126)
    c.wrap(118, 791, "Le projet et les paramètres déclarés comme internes ne sont pas modifiables depuis cette étape.", 438, SMALL, MUTED, 5)
    c.text(118, 886, "Nécessite une confirmation humaine Desktop.", MICRO, AMBER)

    c.card(604, 422, 644, 508, fill=PANEL, outline="#5c4a2d", radius=10)
    c.text(628, 444, "PLAN RÉSOLU · EXEMPLE DE MAQUETTE", MICRO, AMBER)
    c.text(628, 470, "Rendu HyperFrames", MED)
    c.badge(1069, 462, "RENDU · confirmation requise", AMBER, AMBER_DARK, 155)
    c.text(628, 510, "COMMANDE AUTORISÉE PAR LE REGISTRE", MICRO, BLUE)
    c.rect((628, 532, 1222, 622), BLACK, LINE, 6)
    c.text(645, 550, "hyperframes-native-runner.mjs", SMALL, CYAN)
    c.text(645, 574, "--action render  --project-id gui-fixture", SMALL, MUTED)
    c.text(645, 598, "--quality preview", SMALL, MUTED)
    rule(c, 628, 642, 1222)
    c.text(628, 659, "SORTIES DÉCLARÉES", MICRO, BLUE)
    c.text(628, 684, "MP4 H.264 vérifié · rapport de rendu", SMALL, TEXT)
    c.text(628, 707, "Accélérations retenues · reçus SHA-256", SMALL, TEXT)
    c.rect((628, 746, 1222, 798), CARD2, LINE, 7)
    c.rect((644, 762, 663, 781), BLACK, BLUE, 4, 2)
    c.text(677, 771, "J’autorise ce rendu dans Track Content Desktop", SMALL, TEXT, "lm")
    c.text(644, 791, "Une confirmation fraîche est liée à cette action, ce projet et ces paramètres.", MICRO, MUTED)
    c.button(628, 825, 277, "Confirmer et démarrer le rendu", disabled=True, h=42)
    c.button(915, 825, 146, "Revoir le plan", h=42)
    c.button(1071, 825, 151, "Retour catalogue", h=42)
    c.text(628, 891, "Coche l’accord pour activer le bouton. Maquette · aucune commande exécutée.", MICRO, AMBER)
    c.im.save(OUT / "scripts-preflight-desktop-approval.png")
    return c


def execution():
    c = base()
    page_heading(
        c,
        "Suivi du rendu HyperFrames",
        "L’état vient du moteur natif; la commande peut être annulée pendant son nettoyage.",
        "SCRIPTS AGENTS   /   RÉSULTATS   /   EXÉCUTION",
    )
    project_strip(c, "SIMULATION · aucun run réel")
    stages(c, 3)

    c.card(96, 335, 1152, 132, fill="#142338", outline="#46648a", radius=10)
    c.badge(118, 355, "ÉTAT SIMULÉ · AUCUNE EXÉCUTION LANCÉE", AMBER, AMBER_DARK, 254)
    c.text(118, 398, "Rendre la composition HyperFrames", HEAD)
    c.text(118, 427, "hyperframes.render  ·  projectId gui-fixture  ·  qualité preview", SMALL, MUTED)
    c.badge(1025, 392, "EN COURS · exemple", CYAN, CYAN_DARK, 180)
    c.text(1025, 432, "Annulation disponible", MICRO, MUTED)

    c.card(96, 485, 742, 446, fill=PANEL, outline=LINE, radius=10)
    c.text(118, 507, "JOURNAL DE CETTE EXÉCUTION", MICRO, BLUE)
    c.text(118, 533, "Les derniers messages restent copiables.", SMALL, MUTED)
    logs = [
        ("10:42:03", "Demande prise en charge par le moteur Desktop", GREEN),
        ("10:42:05", "Précontrôle local des ressources de rendu", MUTED),
        ("10:42:08", "Composition chargée pour le profil preview", MUTED),
        ("10:42:11", "Rendu en cours · attente du prochain état natif", CYAN),
    ]
    y = 576
    for stamp, message, color in logs:
        c.rect((118, y, 816, y + 58), CARD, LINE, 5)
        c.text(134, y + 17, stamp, MICRO, SUBTLE, "lm")
        c.text(209, y + 17, message, SMALL, color, "lm")
        c.button(680, y + 10, 120, "Copier le message", h=34)
        y += 69
    c.button(118, 866, 220, "Annuler l’exécution", h=40)
    c.text(356, 886, "L’arrêt attend la fin du nettoyage du processus.", MICRO, MUTED, "lm")

    c.card(856, 485, 392, 446, fill=PANEL, outline=LINE, radius=10)
    c.text(878, 507, "RÉSULTATS ATTENDUS", MICRO, BLUE)
    outputs = [
        "MP4 H.264 vérifié",
        "Rapport de rendu",
        "Accélérations retenues",
        "Reçus SHA-256 Desktop",
    ]
    y = 544
    for item in outputs:
        c.rect((878, y, 1226, y + 46), CARD, LINE, 5)
        c.text(894, y + 23, item, SMALL, MUTED, "lm")
        c.text(1205, y + 23, "à venir", MICRO, SUBTLE, "rm")
        y += 58
    rule(c, 878, 793, 1226)
    c.text(878, 813, "HISTORIQUE", MICRO, BLUE)
    c.text(878, 838, "0 exécution persistée dans la fixture", SMALL, MUTED)
    c.text(878, 866, "Actualiser après fin ou annulation", MICRO, SUBTLE)
    c.badge(878, 890, "Pas de progression inventée", CYAN, CYAN_DARK, 190)
    c.im.save(OUT / "scripts-execution-and-logs-simulated.png")
    return c


def contact_sheet():
    files = [
        "scripts-catalogue-three-pane.png",
        "scripts-preflight-desktop-approval.png",
        "scripts-execution-and-logs-simulated.png",
    ]
    thumb_w, thumb_h = 768, 480
    sheet = Image.new("RGB", (1600, 1020), "#0b101b")
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 18)
    for i, filename in enumerate(files):
        im = Image.open(OUT / filename).resize((thumb_w, thumb_h), Image.Resampling.LANCZOS)
        x = (i % 2) * 800
        y = (i // 2) * 510
        draw.text((x + 16, y + 8), filename.replace("scripts-", "").replace(".png", "").replace("-", " "), font=font, fill="#b6c1cd")
        sheet.paste(im, (x + 16, y + 30))
    sheet.save(OUT / "scripts-v518-contact-sheet.png")


if __name__ == "__main__":
    catalog()
    review()
    execution()
    contact_sheet()
    print(f"Generated script workspace mockups in {OUT}")
