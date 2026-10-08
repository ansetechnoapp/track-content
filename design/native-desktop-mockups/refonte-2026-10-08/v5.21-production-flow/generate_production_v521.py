from pathlib import Path
import json
import sys
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE / "native"
OUT.mkdir(parents=True, exist_ok=True)
REPO = HERE.parents[3]
RECIPES_DIR = REPO / "native/track-content-desktop/recipes"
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


def recipes():
    return sorted((json.loads(path.read_text(encoding="utf-8")) for path in RECIPES_DIR.glob("*.json")), key=lambda item: item["title"])


def base(active=True):
    c = Canvas()
    shell(
        c,
        selected_tab="Nouvelle production",
        context_active=active,
        module_category="Atelier de production",
        module_description="Profils éditoriaux, briefs, plans locaux et décisions de revue humaine.",
        native_status="Le plan est lié au projectId actif. Les contrôles locaux sont explicitement lancés; aucun montage CapCut n’est exécuté ici.",
        active_project_title=PROJECT_TITLE if active else "Aucun projet actif",
        project_association=f"projectId {PROJECT_ID} · draftId {DRAFT_ID}" if active else "Aucun projectId ne peut être déduit d’un titre.",
    )
    # Use one selected app tab and match the rail to the production destination.
    c.rect((0, 59, 1600, 98), "#0e1726")
    c.line((0, 97, 1600, 97), LINE)
    for label, x, width, selected in (("Accueil agents", 74, 152, False), ("Projets", 236, 106, False), ("Nouvelle production", 354, 188, True)):
        c.rect((x, 65, x + width, 93), CARD if selected else "#0e1726", BLUE if selected else LINE, 5)
        c.text(x + 12, 79, label, SMALL, TEXT if selected else MUTED, "lm")
    c.rect((0, 98, 74, 1000), "#121b29")
    c.line((73, 98, 73, 1000), LINE)
    items = (("home", "Accueil"), ("folder", "Projets"), ("download", "Import"),
             ("film", "Production"), ("history", "Opérations"), ("modules", "Modules"))
    for index, (name, label) in enumerate(items):
        y = 137 + index * 55
        selected = label == "Production"
        if selected:
            c.rect((8, y - 18, 66, y + 19), CARD2, BLUE, 8)
        icon(c, 37, y - 5, name, BLUE if selected else MUTED)
        c.text(37, y + 9, label, MICRO, BLUE if selected else MUTED, "mm")
    c.line((16, 490, 58, 490), LINE)
    icon(c, 37, 522, "gear", MUTED)
    c.text(37, 541, "Réglages", MICRO, MUTED, "mm")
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
    c.text(1293, 181, "Nouvelle production", HEAD)
    c.text(1293, 207, "Plan natif", MED, MUTED)
    c.wrap(1293, 234, "Sélectionne un projet avant de lier un plan à son identifiant exact.", 276, SMALL, MUTED, 4)
    c.line((1293, 292, 1580, 292), LINE)
    c.text(1293, 307, "GARDE DE PLAN", MICRO, BLUE)
    c.wrap(1293, 329, "Titre actif exact, brief non vide et entrées requises valides.", 276, MICRO, SUBTLE, 3)
    c.line((1293, 407, 1580, 407), LINE)
    c.text(1293, 424, "PROJET ACTIF", MICRO, BLUE)
    if active:
        c.wrap(1293, 448, PROJECT_TITLE, 276, SMALL, MUTED, 4)
        c.text(1293, 486, f"projectId · {PROJECT_ID}", MICRO, SUBTLE)
        c.text(1293, 506, f"draftId · {DRAFT_ID}", MICRO, SUBTLE)
    else:
        c.text(1293, 448, "Aucun projet actif", SMALL, MUTED)
    return c


def heading(c, title="Nouvelle production", subtitle="Prépare le brief, vérifie les sources et construis un plan lié au projet actif.", crumb="ATELIER NATIF   /   PRODUCTION"):
    c.text(96, 111, crumb, MICRO, BLUE)
    c.text(96, 133, title, TITLE)
    c.text(98, 169, subtitle, SMALL, MUTED)


def strip(c, active=True, status="FIXTURE SYNTHÉTIQUE · projectId verrouillé"):
    c.card(96, 194, 1152, 68, fill="#142338", outline="#46648a", radius=10)
    if active:
        c.badge(112, 204, "PROJET ACTIF", GREEN, GREEN_DARK, 122)
        c.text(112, 239, PROJECT_TITLE, MED)
        c.text(465, 239, f"projectId {PROJECT_ID}   ·   draftId {DRAFT_ID}", MICRO, MUTED, "lm")
        c.badge(1000, 218, status, CYAN, CYAN_DARK, 226)
    else:
        c.badge(112, 204, "CONTEXTE REQUIS", AMBER, AMBER_DARK, 138)
        c.text(112, 239, "Aucun projet actif", MED)
        c.text(465, 239, "Le titre ne remplace pas un projectId", MICRO, MUTED, "lm")
        c.badge(1035, 218, "PLAN BLOQUÉ", AMBER, AMBER_DARK, 160)


def flow_steps(c, active=0):
    labels = ["Profil", "Brief et sources", "Plan", "Revue humaine"]
    x0, y, w, gap = 96, 276, 276, 16
    for i, label in enumerate(labels):
        done = i < active
        current = i == active
        fill = BLUE_DARK if current else GREEN_DARK if done else PANEL
        outline = BLUE if current else GREEN if done else LINE
        fg = BLUE if current else GREEN if done else SUBTLE
        c.rect((x0 + i * (w + gap), y, x0 + i * (w + gap) + w, y + 38), fill, outline, 7)
        c.text(x0 + i * (w + gap) + 14, y + 19, f"0{i+1}", MICRO, fg, "lm")
        c.text(x0 + i * (w + gap) + 48, y + 19, label, SMALL, TEXT if current or done else MUTED, "lm")


def profile_catalog():
    c = base(True)
    heading(c, "Choisir un profil de production", "Compare les stratégies par approche et contraintes de sources; les neuf profils du registre restent accessibles.", "ATELIER NATIF   /   01 · PROFIL")
    strip(c)
    flow_steps(c, 0)
    all_recipes = recipes()
    columns = [96, 350, 604]
    y_rows = [334, 534, 734]
    card_w, card_h = 238, 188
    for index, recipe in enumerate(all_recipes):
        col, row = index % 3, index // 3
        x, y = columns[col], y_rows[row]
        chosen = recipe["id"] == "data-explainer"
        c.card(x, y, card_w, card_h, fill=CARD2 if chosen else PANEL, outline=BLUE if chosen else LINE, radius=9)
        if chosen:
            c.badge(x + 13, y + 12, "SÉLECTIONNÉ · v3", BLUE, BLUE_DARK, 112)
        else:
            c.text(x + 14, y + 23, f"PROFIL {index+1:02d}", MICRO, SUBTLE)
        title_end = c.wrap(x + 14, y + 43, recipe["title"], card_w - 28, MED, TEXT, 3)
        c.wrap(x + 14, title_end + 8, recipe["summary"], card_w - 28, MICRO, MUTED, 3)
        c.line((x + 14, y + 154, x + card_w - 14, y + 154), LINE)
        c.wrap(x + 14, y + 163, recipe["content_family"], card_w - 28, MICRO, BLUE if chosen else SUBTLE, 2)

    selected = next(item for item in all_recipes if item["id"] == "data-explainer")
    c.card(862, 334, 386, 588, fill=PANEL, outline=LINE, radius=10)
    c.text(884, 357, "FICHE DU PROFIL", MICRO, BLUE)
    c.text(884, 390, selected["title"], HEAD)
    c.badge(884, 412, f"VERSION {selected['version']}", CYAN, CYAN_DARK, 91)
    c.wrap(884, 455, selected["summary"], 342, SMALL, MUTED, 5)
    c.line((884, 516, 1226, 516), LINE)
    c.text(884, 536, "APPROCHE", MICRO, BLUE)
    c.wrap(884, 558, selected["production_approach"], 342, SMALL, TEXT, 4)
    c.text(884, 609, "RÈGLE DES SOURCES", MICRO, BLUE)
    c.text(884, 631, "Source utilisateur requise", SMALL, TEXT)
    c.text(884, 672, "ENTRÉE OBLIGATOIRE", MICRO, BLUE)
    c.text(884, 694, "Fichier de données · fichier local", SMALL, TEXT)
    c.text(884, 738, "PLAN TYPE", MICRO, BLUE)
    c.text(884, 761, f"{len(selected['tasks'])} étapes · {sum(1 for t in selected['tasks'] if t.get('local_operation'))} contrôle(s) local(aux) en lecture seule", MICRO, MUTED)
    c.wrap(884, 794, "Un plan sera créé seulement après vérification du projet, du brief et de cette source.", 342, MICRO, SUBTLE, 4)
    c.button(884, 858, 342, "Continuer vers le brief", primary=True, h=42)
    c.text(884, 908, "Les profils et leurs règles proviennent du catalogue natif.", MICRO, SUBTLE)
    c.im.save(OUT / "production-profile-catalog.png")


def brief_workspace(active=True):
    c = base(active)
    heading(c, subtitle="Le plan ne sera enregistré que lorsque le projet, le résultat attendu et les sources requises seront valides.", crumb="ATELIER NATIF   /   02 · BRIEF ET SOURCES")
    strip(c, active=active)
    flow_steps(c, 1)
    recipe = next(item for item in recipes() if item["id"] == "data-explainer")
    c.card(96, 334, 704, 492, fill=PANEL, outline=LINE, radius=10)
    c.text(118, 355, "PROFIL SÉLECTIONNÉ · EXPLICATION DE DONNÉES · V3", MICRO, BLUE)
    c.text(118, 382, "Brief de production", HEAD)
    c.wrap(118, 412, recipe["summary"], 655, SMALL, MUTED, 5)
    c.text(118, 468, "PROJET LIÉ", MICRO, BLUE)
    c.rect((118, 490, 778, 544), CARD, LINE, 6)
    c.text(134, 507, PROJECT_TITLE if active else "Sélectionne un projet dans Projets", MED if active else SMALL, TEXT if active else MUTED)
    c.text(134, 531, f"Titre verrouillé sur projectId {PROJECT_ID}" if active else "Le titre seul ne peut pas lier un plan", MICRO, SUBTLE)
    c.text(118, 568, "RÉSULTAT ATTENDU · OBLIGATOIRE", MICRO, BLUE)
    c.rect((118, 590, 778, 746), BLACK, LINE, 6)
    c.wrap(136, 608, "Décris ce que le public doit apprendre, comprendre ou voir.", 610, SMALL, SUBTLE, 5)
    c.text(118, 779, "Le brief est enregistré dans le plan natif avec son projectId.", MICRO, MUTED)

    c.card(816, 334, 432, 492, fill=PANEL, outline=LINE, radius=10)
    c.text(838, 355, "SOURCES NÉCESSAIRES", MICRO, BLUE)
    c.text(838, 384, "Fichier de données", HEAD)
    c.badge(1136, 351, "REQUIS", AMBER, AMBER_DARK, 87)
    c.wrap(838, 419, "Fichier local contenant les valeurs à expliquer.", 380, SMALL, MUTED, 5)
    c.text(838, 472, "CHEMIN DU FICHIER", MICRO, BLUE)
    c.rect((838, 495, 1226, 540), BLACK, LINE, 6)
    c.text(854, 517, "Chemin complet du fichier…", SMALL, SUBTLE, "lm")
    c.line((838, 567, 1226, 567), LINE)
    c.text(838, 588, "CONTRÔLE DE SOURCE", MICRO, BLUE)
    checks = [("Chemin fourni", "À compléter", AMBER), ("Fichier présent", "En attente", SUBTLE), ("ProjectId exact", "Conforme" if active else "Requis", GREEN if active else AMBER)]
    y = 618
    for label, value, color in checks:
        c.text(838, y, label, SMALL, MUTED)
        c.text(1226, y, value, SMALL, color, "rm")
        y += 33
    c.text(838, 752, "Aucun sélecteur de fichier n’existe dans ce contrôle actuel.", MICRO, SUBTLE)

    c.card(96, 844, 1152, 92, fill="#142338", outline=LINE, radius=9)
    c.text(118, 863, "PRÊT À CONSTRUIRE ?", MICRO, BLUE)
    c.text(118, 891, "Brief requis · fichier requis · projet exact", SMALL, MUTED)
    c.button(950, 869, 276, "Construire et enregistrer le plan", disabled=True, h=42)
    c.text(950, 918, "L’action native refuserait les champs manquants.", MICRO, AMBER)
    c.im.save(OUT / ("production-brief-active-blocked.png" if active else "production-projectless-guard.png"))


def arrow(c, points):
    c.line(points, fill=BLUE, width=2)
    x, y = points[-1]
    c.d.polygon([(x, y), (x - 9, y - 5), (x - 9, y + 5)], fill=BLUE)


def plan_flow():
    c = base(True)
    heading(c, "Plan de production", "Inspecte les dépendances et les verrous avant de lancer les seuls contrôles locaux prévus.", "ATELIER NATIF   /   03 · PLAN")
    strip(c, status="PLAN ILLUSTRATIF · non enregistré")
    flow_steps(c, 2)
    c.card(96, 334, 1152, 72, fill="#142338", outline="#46648a", radius=9)
    c.text(116, 350, "EXPLICATION DE DONNÉES · V3", MICRO, BLUE)
    c.text(116, 377, "Résultat attendu : expliquer une idée à partir du fichier fourni.", SMALL, TEXT)
    c.text(854, 362, "4 tâches · projectId exact · aucune action démarrée", MICRO, CYAN)

    nodes = [
        (132, 466, 384, 138, "01 · LECTURE LOCALE", "Inspecter colonnes et structure", "Outil local · lecture seule", "planned · 256 Mio · 1 CPU"),
        (692, 466, 384, 138, "02 · AGENT", "Classifier la question et le brief", "Après 01 · contrat classification_v1", "planned · sans verrou local"),
        (412, 656, 384, 138, "03 · AGENT", "Préparer les graphiques et cartes", "Après 01 + 02 · contrat production_plan_v2", "planned · verrou cpu:render"),
        (864, 656, 352, 138, "04 · REVUE HUMAINE", "Préparer les opérations CapCut", "Après 03 · verrou capcut:draft", "planned · aucune action CapCut"),
    ]
    for x, y, w, h, tag, title, detail, status in nodes:
        c.card(x, y, w, h, fill=PANEL, outline=BLUE if "01" in tag else LINE, radius=10)
        c.text(x + 18, y + 17, tag, MICRO, BLUE)
        c.text(x + 18, y + 43, title, MED)
        c.wrap(x + 18, y + 72, detail, w - 36, MICRO, MUTED, 3)
        c.text(x + 18, y + 116, status, MICRO, CYAN if "planned" in status else SUBTLE)
    arrow(c, [(516, 520), (692, 520)])
    c.line((324, 604, 324, 625, 500, 625, 500, 656), fill=BLUE, width=2)
    c.line((884, 604, 884, 625, 692, 625, 692, 656), fill=BLUE, width=2)
    arrow(c, [(796, 725), (864, 725)])
    c.text(132, 823, "PLAN NATIF · plan-fixture-v521 · données de graphe synthétiques", MICRO, AMBER)
    c.text(132, 848, "Les budgets RAM/CPU sont des estimations d’admission, pas des mesures.", SMALL, MUTED)
    c.button(132, 879, 306, "Exécuter / reprendre les contrôles locaux", primary=True, h=40)
    c.button(450, 879, 160, "Copier le plan JSON", h=40)
    c.button(622, 879, 160, "Recharger le plan", h=40)
    c.text(801, 899, "Maquette statique · aucun plan ou contrôle n’a été créé.", MICRO, AMBER, "lm")
    c.im.save(OUT / "production-plan-dependency-map-synthetic.png")


def human_review():
    c = base(True)
    heading(c, "Revue humaine du plan", "Lis les sorties agent et décide si cette version peut être conservée pour la suite.", "ATELIER NATIF   /   04 · REVUE HUMAINE")
    strip(c, status="ÉTAT ILLUSTRATIF · aucun choix enregistré")
    flow_steps(c, 3)
    c.card(96, 334, 594, 572, fill=PANEL, outline=LINE, radius=10)
    c.text(118, 356, "PLAN NATIF · projectId VERROUILLÉ", MICRO, BLUE)
    c.text(118, 385, "Explication de données", HEAD)
    c.text(118, 415, f"plan-fixture-v521 · projectId {PROJECT_ID}", MICRO, MUTED)
    c.text(118, 458, "ÉTAT DES ÉTAPES", MICRO, BLUE)
    steps = [
        ("Inspecter le fichier", "completed", GREEN),
        ("Classifier question et brief", "completed", GREEN),
        ("Préparer les graphiques", "completed", GREEN),
        ("Revue humaine CapCut", "awaiting_review", AMBER),
    ]
    y = 486
    for i, (title, status, color) in enumerate(steps, 1):
        c.card(118, y, 550, 72, fill=CARD2 if i == 4 else CARD, outline=AMBER if i == 4 else LINE, radius=7)
        c.badge(132, y + 12, f"{i:02d}", BLUE if i < 4 else AMBER, BLUE_DARK if i < 4 else AMBER_DARK, 42)
        c.text(188, y + 15, title, SMALL)
        c.text(188, y + 43, status, MICRO, color)
        y += 82
    c.text(118, 831, "La dépendance de revue est prête; la décision reste humaine.", MICRO, MUTED)
    c.text(118, 865, "Version illustrative · aucune décision n’a été inscrite.", MICRO, AMBER)

    c.card(708, 334, 540, 572, fill=PANEL, outline="#5c4a2d", radius=10)
    c.badge(732, 355, "DÉCISION ATTENDUE", AMBER, AMBER_DARK, 150)
    c.text(732, 393, "Résultat agent", HEAD)
    c.text(732, 426, "classification_v1 · synthèse fictive", MICRO, CYAN)
    c.card(732, 454, 492, 140, fill=CARD, outline=LINE, radius=7)
    c.wrap(750, 474, "La fiche propose de comparer les valeurs par période et de signaler les colonnes manquantes avant de préparer les cartes de chiffres.", 456, SMALL, TEXT, 5)
    c.text(732, 620, "NOTE DE REVUE", MICRO, BLUE)
    c.card(732, 642, 492, 104, fill=BLACK, outline=LINE, radius=6)
    c.wrap(750, 660, "Note facultative si le plan est approuvé; obligatoire si cette version est refusée.", 456, SMALL, SUBTLE, 5)
    c.button(732, 773, 229, "Approuver le plan", primary=True, h=42)
    c.button(973, 773, 251, "Refuser cette version", h=42)
    c.text(732, 834, f"Les décisions exigent le projectId actif exact : {PROJECT_ID}.", MICRO, MUTED)
    c.text(732, 873, "Ces boutons sont illustratifs et n’écrivent rien dans cette image.", MICRO, AMBER)
    c.im.save(OUT / "production-human-review-synthetic.png")


def contact_sheet():
    names = [
        "production-profile-catalog.png",
        "production-brief-active-blocked.png",
        "production-plan-dependency-map-synthetic.png",
        "production-human-review-synthetic.png",
        "production-projectless-guard.png",
    ]
    sheet = Image.new("RGB", (1600, 1560), "#0b101b")
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 16)
    for i, name in enumerate(names):
        x = (i % 2) * 800
        y = (i // 2) * 520
        img = Image.open(OUT / name).resize((768, 480), Image.Resampling.LANCZOS)
        label = name.replace("production-", "").replace(".png", "").replace("-", " ")
        draw.text((x + 16, y + 7), label, font=font, fill="#b6c1cd")
        sheet.paste(img, (x + 16, y + 30))
    sheet.save(OUT / "production-v521-contact-sheet.png")


if __name__ == "__main__":
    profile_catalog()
    brief_workspace(active=True)
    plan_flow()
    human_review()
    brief_workspace(active=False)
    contact_sheet()
    print(f"Generated production mockups in {OUT}")
