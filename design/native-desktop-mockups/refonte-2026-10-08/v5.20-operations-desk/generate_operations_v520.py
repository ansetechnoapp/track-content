from pathlib import Path
import sys
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE / "native"
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(HERE.parent / "v5.14-compilation-control"))

from generate_compilation_v514 import (  # noqa: E402
    AMBER, AMBER_DARK, BLUE, BLUE_DARK, CARD, CARD2, HEAD, LINE, MED,
    MICRO, MUTED, PANEL, REG, SMALL, SUBTLE, TEXT, TITLE, Canvas, icon, shell,
)

PROJECT_TITLE = "Diagnostic natif — fixture synthétique"
PROJECT_ID = "gui-fixture"
DRAFT_ID = "GUI-FIXTURE-DRAFT"
GREEN = "#83d8ae"
GREEN_DARK = "#1c3a31"
CYAN = "#83cfdf"
CYAN_DARK = "#1f3c49"
RED = "#ff8c91"
RED_DARK = "#472b31"
BLACK = "#080d14"


def base(active=True):
    c = Canvas()
    shell(
        c,
        selected_tab="Opérations et résultats",
        context_active=active,
        module_category="Journal de production",
        module_description="Plans natifs, runs de scripts et artefacts associés au projet actif.",
        native_status="Les statuts, erreurs et sorties viennent des stockages natifs. Les fichiers média restent sur disque et sont prévisualisés à la demande.",
        active_project_title=PROJECT_TITLE if active else "Aucun projet actif",
        project_association=f"projectId {PROJECT_ID} · draftId {DRAFT_ID}" if active else "Plans et scripts au périmètre desktop-global",
    )
    # Make the navigation state match this destination rather than the shared module-library sample.
    c.rect((0, 98, 74, 1000), "#121b29")
    c.line((73, 98, 73, 1000), LINE)
    items = (("home", "Accueil"), ("folder", "Projets"), ("download", "Import"),
             ("film", "Production"), ("history", "Opérations"), ("modules", "Modules"))
    for index, (name, label) in enumerate(items):
        y = 137 + index * 55
        selected = label == "Opérations"
        if selected:
            c.rect((8, y - 18, 66, y + 19), CARD2, BLUE, 8)
        icon(c, 37, y - 5, name, BLUE if selected else MUTED)
        c.text(37, y + 9, label, MICRO, BLUE if selected else MUTED, "mm")
    c.line((16, 490, 58, 490), LINE)
    icon(c, 37, 522, "gear", MUTED)
    c.text(37, 541, "Réglages", MICRO, MUTED, "mm")
    # Keep the native dock, but make its contents specific to the project/results surface.
    c.rect((1275, 98, 1600, 1000), PANEL)
    c.line((1275, 98, 1275, 1000), LINE)
    c.rect((1275, 98, 1600, 137), "#111a29")
    c.line((1275, 136, 1600, 136), LINE)
    c.badge(1287, 105, "Infos projet", BLUE if active else TEXT, BLUE_DARK if active else CARD2, 96)
    c.text(1390, 120, "Terminal", SMALL, MUTED, "lm")
    c.rect((1517, 105, 1548, 129), CARD2, LINE, 4)
    c.text(1532, 117, "+", SMALL, MUTED, "mm")
    icon(c, 1576, 117, "context", MUTED)
    c.text(1293, 157, "CONTEXTE ACTIF", MICRO, BLUE)
    c.text(1293, 181, "Opérations", HEAD)
    c.text(1293, 207, "Résultats natifs", MED, MUTED)
    context_description = "Plans, exécutions et artefacts du projet actif." if active else "Plans et scripts globaux; données de projet indisponibles."
    c.wrap(1293, 234, context_description, 276, SMALL, MUTED, 4)
    c.line((1293, 292, 1580, 292), LINE)
    c.text(1293, 307, "ÉTAT NATIF", MICRO, BLUE)
    c.wrap(1293, 329, "Les données affichées viennent du stockage local. Aucun résultat n’est fabriqué par l’interface.", 276, MICRO, SUBTLE, 3)
    c.line((1293, 431, 1580, 431), LINE)
    c.text(1293, 448, "PROJET ACTIF", MICRO, BLUE)
    if active:
        c.wrap(1293, 472, PROJECT_TITLE, 276, SMALL, MUTED, 4)
        c.text(1293, 510, f"projectId · {PROJECT_ID}", MICRO, SUBTLE)
        c.text(1293, 530, f"draftId · {DRAFT_ID}", MICRO, SUBTLE)
    else:
        c.text(1293, 472, "Aucun projet actif", SMALL, MUTED)
    return c


def heading(c, title="Opérations et résultats", subtitle="Retrouve un enregistrement, comprends son état et accède à ses sorties.", crumb="SUIVI   /   JOURNAL DE PRODUCTION"):
    c.text(96, 111, crumb, MICRO, BLUE)
    c.text(96, 133, title, TITLE)
    c.text(98, 169, subtitle, SMALL, MUTED)


def project_strip(c, active=True, count="5 enregistrements · aucun lancement dans cette maquette"):
    c.card(96, 194, 1152, 68, fill="#142338", outline="#46648a", radius=10)
    if active:
        c.badge(112, 204, "PROJET ACTIF · FIXTURE SYNTHÉTIQUE", AMBER, AMBER_DARK, 218)
        c.text(112, 238, PROJECT_TITLE, MED)
        c.text(494, 239, f"projectId {PROJECT_ID}   ·   draftId {DRAFT_ID}", MICRO, MUTED, "lm")
        c.badge(1002, 218, count, CYAN, CYAN_DARK, 224)
    else:
        c.badge(112, 204, "PÉRIMÈTRE DESKTOP-GLOBAL", CYAN, CYAN_DARK, 206)
        c.text(112, 238, "Aucun projet actif", MED)
        c.text(494, 239, "Plans natifs et scripts restent consultables", MICRO, MUTED, "lm")
        c.badge(1014, 218, "OPÉRATIONS PROJET MASQUÉES", AMBER, AMBER_DARK, 212)


def toolbar(c, types=True):
    c.card(96, 276, 1152, 48, fill=PANEL, outline=LINE, radius=8)
    c.rect((108, 284, 414, 316), BLACK, LINE, 5)
    c.text(120, 300, "Rechercher projet, recette, script ou identifiant…", SMALL, SUBTLE, "lm")
    x = 430
    c.text(x, 300, "Type", MICRO, MUTED, "lm")
    x += 35
    for label, width, selected in (("Tout", 54, True), ("Plans", 58, False), ("Scripts", 68, False), ("Opérations", 86, False)):
        c.rect((x, 284, x + width, 316), BLUE_DARK if selected else CARD2, BLUE if selected else LINE, 5)
        c.text(x + width / 2, 300, label, MICRO, TEXT if selected else MUTED, "mm")
        x += width + 5
    c.text(x + 2, 300, "Statut", MICRO, MUTED, "lm")
    c.rect((x + 43, 284, x + 165, 316), CARD2, LINE, 5)
    c.text(x + 55, 300, "Tous les statuts", MICRO, TEXT, "lm")
    c.button(1108, 284, 124, "Actualiser", h=32)


def badge_status(c, x, y, value):
    palettes = {
        "failed": (RED, RED_DARK, 64),
        "completed": (GREEN, GREEN_DARK, 77),
        "en revue": (AMBER, AMBER_DARK, 68),
        "running": (CYAN, CYAN_DARK, 62),
    }
    fg, fill, width = palettes.get(value.lower(), (MUTED, CARD2, 76))
    c.badge(x, y, value.upper(), fg, fill, width)


def activity_list(c, selected=None):
    c.card(96, 338, 416, 598, fill=PANEL, outline=LINE, radius=10)
    c.text(116, 360, "JOURNAL", MICRO, BLUE)
    c.text(116, 384, "5 enregistrements", MED)
    c.badge(393, 357, "AUJOURD’HUI", CYAN, CYAN_DARK, 98)
    c.line((116, 411, 492, 411), LINE)
    rows = [
        ("SCRIPT", "Rendu HyperFrames", "hyperframes.render · 14:32", "failed"),
        ("SCRIPT", "Rendu HyperFrames", "hyperframes.render · 14:11", "completed"),
        ("OPÉRATION", "Transitions CapCut", "capcut.transitions · 13:58", "completed"),
        ("PLAN NATIF", "Plan de montage", "recette · 13:40", "en revue"),
        ("ARTEFACT", "Rapport de rendu", "rapport.json · 13:18", "completed"),
    ]
    y = 426
    for index, (kind, title, sub, status) in enumerate(rows):
        h = 88
        chosen = selected == index
        if chosen:
            c.rect((106, y, 502, y + h - 4), CARD2, BLUE, 7, 2)
        else:
            c.line((116, y + h - 4, 492, y + h - 4), LINE)
        c.text(122, y + 12, kind, MICRO, BLUE if chosen else SUBTLE)
        badge_status(c, 412, y + 7, status)
        c.text(122, y + 35, title, MED if chosen else REG)
        c.text(122, y + 62, sub, MICRO, MUTED)
        y += h
    c.text(116, 891, "Échantillon fictif · aucun run n’a été lancé.", MICRO, AMBER)


def ledger_empty_inspector(c):
    c.card(528, 338, 720, 598, fill=PANEL, outline=LINE, radius=10)
    c.text(552, 360, "INSPECTEUR", MICRO, BLUE)
    c.line((552, 389, 1224, 389), LINE)
    c.rect((552, 431, 1224, 856), CARD, LINE, 10)
    icon(c, 888, 514, "history", SUBTLE)
    c.text(888, 550, "Choisis un enregistrement", HEAD, TEXT, "mm")
    c.wrap(680, 581, "Les détails, journaux, décisions et artefacts restent réunis ici pour la ligne sélectionnée.", 420, SMALL, MUTED, 5)
    c.text(888, 661, "PLANS NATIFS · SCRIPTS · OPÉRATIONS", MICRO, BLUE, "mm")
    c.text(888, 685, "Une seule sélection à la fois", SMALL, SUBTLE, "mm")
    c.text(552, 892, "Les fichiers restent sur disque; cette vue n’en crée pas de copie.", MICRO, SUBTLE)


def run_inspector(c):
    c.card(528, 338, 720, 598, fill=PANEL, outline=LINE, radius=10)
    c.text(552, 360, "SCRIPT   /   DÉTAIL DU RUN", MICRO, BLUE)
    c.text(552, 383, "Rendu HyperFrames", HEAD)
    badge_status(c, 1124, 357, "failed")
    c.text(552, 412, f"hyperframes.render   ·   projectId {PROJECT_ID}", SMALL, MUTED)
    c.text(552, 435, "runId · run-fixture-02   ·   8 oct. 2026, 14:32", MICRO, SUBTLE)
    c.card(552, 467, 672, 70, fill=RED_DARK, outline="#78484e", radius=8)
    c.text(568, 480, "ERREUR DU MOTEUR", MICRO, RED)
    c.text(568, 507, "Le rendu de démonstration a échoué avec le code 1.", SMALL, TEXT)
    c.text(552, 559, "ÉTAPES", MICRO, BLUE)
    stages = (("Précontrôle", "completed", GREEN), ("Rendu", "failed", RED), ("Vérification", "non exécutée", SUBTLE))
    x = 552
    for title, state, color in stages:
        c.card(x, 580, 205, 58, fill=CARD, outline=LINE, radius=7)
        c.text(x + 12, 592, title, SMALL)
        c.text(x + 12, 617, state, MICRO, color)
        x += 222
    c.text(552, 662, "JOURNAUX · 4 LIGNES", MICRO, BLUE)
    c.button(1065, 648, 159, "Copier les journaux", h=31)
    c.card(552, 681, 672, 153, fill=BLACK, outline=LINE, radius=7)
    logs = [
        ("14:32:01", "stdout", "Précontrôle terminé"),
        ("14:32:03", "stdout", "Rendu HyperFrames démarré"),
        ("14:32:09", "stderr", "Le processus a quitté avec le code 1"),
        ("14:32:09", "system", "Run marqué failed"),
    ]
    y = 700
    for time, stream, line in logs:
        c.text(568, y, time, MICRO, SUBTLE)
        c.text(641, y, f"[{stream}]", MICRO, RED if stream == "stderr" else CYAN)
        c.text(710, y, line, MICRO, TEXT)
        y += 29
    c.text(552, 864, "Aucun artefact vidéo déclaré pour ce run en échec.", MICRO, MUTED)
    c.text(552, 894, "Données de maquette synthétiques · les messages réels viennent du moteur.", MICRO, AMBER)


def ledger():
    c = base(True)
    heading(c)
    project_strip(c)
    toolbar(c)
    activity_list(c, selected=None)
    ledger_empty_inspector(c)
    c.im.save(OUT / "operations-ledger-synthetic.png")


def selected_run():
    c = base(True)
    heading(c, subtitle="Le statut, le journal et les sorties restent attachés au run sélectionné.")
    project_strip(c)
    toolbar(c)
    activity_list(c, selected=0)
    run_inspector(c)
    c.im.save(OUT / "operations-run-inspector-synthetic.png")


def artifact_dock(c):
    c.rect((1275, 98, 1600, 1000), PANEL)
    c.line((1275, 98, 1275, 1000), LINE)
    c.rect((1275, 98, 1600, 137), "#111a29")
    c.line((1275, 136, 1600, 136), LINE)
    c.badge(1287, 105, "Infos projet", BLUE, BLUE_DARK, 96)
    c.text(1390, 118, "Terminal", MICRO, MUTED, "lm")
    c.rect((1537, 105, 1568, 129), CARD2, LINE, 4)
    c.text(1552, 117, "+", SMALL, MUTED, "mm")
    c.text(1581, 117, "□", SMALL, MUTED, "mm")
    c.text(1293, 155, "CONTEXTE ACTIF", MICRO, BLUE)
    c.text(1293, 181, "Opérations", HEAD)
    c.text(1293, 207, "Résultats natifs", MED, MUTED)
    c.wrap(1293, 234, "Le lecteur d’artefact est ouvert dans l’espace principal.", 276, SMALL, MUTED, 4)
    c.line((1293, 292, 1580, 292), LINE)
    c.text(1293, 307, "PROJET ACTIF", MICRO, BLUE)
    c.wrap(1293, 331, PROJECT_TITLE, 276, SMALL, MUTED, 4)
    c.text(1293, 369, f"projectId · {PROJECT_ID}", MICRO, SUBTLE)
    c.text(1293, 389, f"draftId · {DRAFT_ID}", MICRO, SUBTLE)
    c.line((1293, 431, 1580, 431), LINE)
    c.text(1293, 448, "ÉTAT", MICRO, BLUE)
    c.text(1293, 472, "Aperçu vidéo sélectionné", SMALL, MUTED)


def artifact_review():
    c = base(True)
    heading(c, "Artefacts du projet", "Prévisualise la sortie sélectionnée sans quitter le journal des opérations.", "SUIVI   /   RÉSULTATS   /   APERÇU")
    project_strip(c, count="3 artefacts · données synthétiques")
    c.card(96, 276, 1152, 48, fill=PANEL, outline=LINE, radius=8)
    c.text(112, 300, "HYPERFRAMES.RENDER", MICRO, BLUE, "lm")
    c.text(294, 300, "run-fixture-01 · completed · 8 oct. 2026, 14:11", SMALL, MUTED, "lm")
    c.button(1108, 284, 124, "Retour au journal", h=32)

    c.card(96, 338, 336, 598, fill=PANEL, outline=LINE, radius=10)
    c.text(116, 360, "ARTEFACTS ASSOCIÉS", MICRO, BLUE)
    c.text(116, 384, "3 sorties déclarées", MED)
    c.line((116, 411, 412, 411), LINE)
    files = [
        ("VIDÉO", "composition.mp4", "video/mp4 · 32 s", True),
        ("RAPPORT", "render-report.json", "application/json", False),
        ("SOUS-TITRES", "captions.srt", "text/plain", False),
    ]
    y = 430
    for kind, name, details, selected in files:
        if selected:
            c.rect((106, y, 422, y + 83), CARD2, BLUE, 7, 2)
        else:
            c.line((116, y + 83, 412, y + 83), LINE)
        c.text(122, y + 13, kind, MICRO, BLUE if selected else SUBTLE)
        c.text(122, y + 38, name, MED if selected else REG)
        c.text(122, y + 63, details, MICRO, MUTED)
        y += 90
    c.text(116, 731, "RÉFÉRENCE", MICRO, BLUE)
    c.text(116, 754, "DesktopArtifact://…", SMALL, CYAN)
    c.text(116, 783, "SHA-256 · 8f2d…a193", MICRO, SUBTLE)
    c.button(116, 826, 140, "Copier la référence", h=34)
    c.button(264, 826, 148, "Enregistrer une copie…", h=34)
    c.text(116, 888, "Ouvrir · afficher le dossier · aperçu", MICRO, MUTED)

    c.card(448, 338, 800, 598, fill=PANEL, outline=LINE, radius=10)
    c.text(472, 360, "APERÇU VIDÉO", MICRO, BLUE)
    c.badge(1089, 353, "ILLUSTRATION · SOURCE FICTIVE", AMBER, AMBER_DARK, 135)
    c.rect((472, 390, 1008, 694), BLACK, LINE, 8)
    c.line((486, 412, 994, 412), CARD2)
    c.line((486, 672, 994, 672), CARD2)
    c.text(740, 529, "Aperçu vidéo", HEAD, TEXT, "mm")
    c.text(740, 559, "La vraie image apparaît après lecture du média local.", SMALL, MUTED, "mm")
    c.rect((472, 710, 1008, 718), CARD2, None, 3)
    c.rect((472, 710, 574, 718), BLUE, None, 3)
    c.button(472, 738, 88, "Lire", primary=True, h=34)
    c.button(569, 738, 112, "Recommencer", h=34)
    c.button(690, 738, 144, "Afficher la position", h=34)
    c.text(849, 755, "0,00 s / 32,00 s · lecture locale", MICRO, MUTED, "lm")
    c.card(1026, 390, 198, 386, fill=CARD, outline=LINE, radius=8)
    c.text(1042, 411, "MÉTADONNÉES", MICRO, BLUE)
    c.text(1042, 444, "Nom", MICRO, SUBTLE)
    c.wrap(1042, 465, "composition.mp4", 166, SMALL, TEXT, 4)
    c.text(1042, 514, "Type", MICRO, SUBTLE)
    c.text(1042, 536, "video/mp4", SMALL, TEXT)
    c.text(1042, 576, "SHA-256", MICRO, SUBTLE)
    c.wrap(1042, 598, "8f2d…a193 (fictif)", 166, SMALL, CYAN, 4)
    c.line((1042, 642, 1208, 642), LINE)
    c.text(1042, 661, "LIMITE DE SÉCURITÉ", MICRO, BLUE)
    c.wrap(1042, 686, "Le lecteur valide la référence avant d’ouvrir le média.", 166, MICRO, MUTED, 4)
    c.text(472, 820, "Les commandes de copie, export et ouverture restent celles de l’artefact sélectionné.", SMALL, MUTED)
    c.text(472, 891, "Maquette statique · aucun MP4 réel n’a été ouvert.", MICRO, AMBER)
    artifact_dock(c)
    c.im.save(OUT / "operations-artifact-review-synthetic.png")


def projectless():
    c = base(False)
    heading(c, subtitle="Les plans natifs et scripts globaux restent visibles; les données propres à un projet attendent sa sélection.")
    project_strip(c, active=False, count="Aucun projet sélectionné")
    toolbar(c)
    c.card(96, 338, 416, 598, fill=PANEL, outline=LINE, radius=10)
    c.text(116, 360, "JOURNAL GLOBAL", MICRO, BLUE)
    c.text(116, 384, "Plans natifs · Scripts agents", MED)
    c.line((116, 411, 492, 411), LINE)
    c.rect((116, 444, 492, 790), CARD, LINE, 8)
    c.text(304, 552, "Aucun enregistrement global", HEAD, TEXT, "mm")
    c.wrap(158, 585, "Aucun plan natif ou run de script ne correspond aux filtres actuels.", 290, SMALL, MUTED, 5)
    c.text(304, 666, "Actualise ou modifie les filtres.", MICRO, SUBTLE, "mm")
    c.text(116, 862, "Périmètre courant · desktop-global", SMALL, MUTED)
    c.card(528, 338, 720, 598, fill=PANEL, outline=LINE, radius=10)
    c.text(552, 360, "RÉSULTATS DE PROJET", MICRO, BLUE)
    c.text(552, 387, "Sélection de projet requise", HEAD)
    c.wrap(552, 429, "Les opérations persistées et artefacts appartiennent à un projectId. Ils ne sont pas agrégés dans le journal global.", 635, SMALL, MUTED, 5)
    c.card(552, 526, 672, 204, fill=CARD, outline=LINE, radius=8)
    c.text(576, 549, "AUCUN PROJET ACTIF", MICRO, AMBER)
    c.text(576, 580, "Choisis un projet pour consulter ses sorties", MED)
    c.wrap(576, 617, "Le journal conserve le périmètre desktop-global pour les plans natifs et les exécutions de scripts.", 600, SMALL, MUTED, 5)
    c.button(576, 672, 188, "Ouvrir Projets", primary=True, h=36)
    c.text(552, 782, "Aucune écriture · aucune importation · aucune activation automatique", MICRO, GREEN)
    c.im.save(OUT / "operations-projectless-empty.png")


def contact_sheet():
    names = [
        "operations-ledger-synthetic.png",
        "operations-run-inspector-synthetic.png",
        "operations-artifact-review-synthetic.png",
        "operations-projectless-empty.png",
    ]
    sheet = Image.new("RGB", (1600, 1040), "#0b101b")
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 16)
    for i, name in enumerate(names):
        x = (i % 2) * 800
        y = (i // 2) * 520
        img = Image.open(OUT / name).resize((768, 480), Image.Resampling.LANCZOS)
        label = name.replace("operations-", "").replace(".png", "").replace("-", " ")
        draw.text((x + 16, y + 7), label, font=font, fill="#b6c1cd")
        sheet.paste(img, (x + 16, y + 30))
    sheet.save(OUT / "operations-v520-contact-sheet.png")


if __name__ == "__main__":
    ledger()
    selected_run()
    artifact_review()
    projectless()
    contact_sheet()
    print(f"Generated operations mockups in {OUT}")
