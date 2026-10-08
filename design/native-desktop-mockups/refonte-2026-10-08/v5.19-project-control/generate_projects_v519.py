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
        selected_tab="Projets",
        context_active=active,
        module_category="Registre de projets",
        module_description="Gérer les identités, les dossiers locaux, les liaisons CapCut et leur état de synchronisation.",
        native_status="Le registre canonique project/ conserve l’identité. Desktop montre les révisions locales et vérifie les liaisons avant de les présenter comme validées.",
        active_project_title=PROJECT_TITLE,
        project_association=f"projectId {PROJECT_ID} · draftId {DRAFT_ID}",
    )
    return c


def heading(c, title, subtitle, crumb="ESPACE PROJETS"):
    c.text(96, 111, crumb, MICRO, BLUE)
    c.text(96, 133, title, TITLE)
    c.text(98, 169, subtitle, SMALL, MUTED)


def active_strip(c, show_create=False):
    c.card(96, 194, 1152, 76, fill="#142338", outline="#46648a", radius=10)
    c.badge(112, 205, "PROJET ACTIF · FIXTURE SYNTHÉTIQUE", AMBER, AMBER_DARK, 218)
    c.text(112, 238, PROJECT_TITLE, MED)
    c.text(112, 256, f"projectId  {PROJECT_ID}     ·     draftId lié  {DRAFT_ID}", MICRO, MUTED)
    if show_create:
        c.button(1002, 214, 224, "＋  Créer un projet", primary=True, h=38)


def sync_bar(c, status="EN ATTENTE"):
    c.card(96, 282, 1152, 54, fill=PANEL, outline=LINE, radius=8)
    c.badge(112, 298, f"SYNCHRONISATION AUTOMATIQUE · {status}", AMBER, AMBER_DARK, 254)
    c.text(388, 309, "3 actifs   ·   1 archivé   ·   correspondances CapCut en cours de vérification", SMALL, MUTED, "lm")


def project_list_row(c, y, title, folder, project_id, relation, active=False, archived=False, selected=False):
    fill = BLUE_DARK if selected else CARD
    outline = BLUE if selected else LINE
    c.rect((110, y, 477, y + 88), fill, outline, 7, 2 if selected else 1)
    if active:
        c.badge(124, y + 12, "ACTIF", GREEN, GREEN_DARK, 60)
    elif archived:
        c.badge(124, y + 12, "ARCHIVÉ", SUBTLE, CARD2, 78)
    else:
        c.badge(124, y + 12, "IDENTITÉ LOCALE", CYAN, CYAN_DARK, 119)
    c.text(124, y + 43, title, SMALL, TEXT)
    c.text(124, y + 67, f"{folder}  ·  {project_id}", MICRO, MUTED)
    c.text(465, y + 68, relation, MICRO, RED if "attente" in relation.lower() else SUBTLE, "rm")


def registry():
    c = base(True)
    heading(c, "Projets", "Choisis un projet, vérifie son identité et sa liaison CapCut, puis ouvre son espace de travail.")
    active_strip(c, show_create=True)
    sync_bar(c)

    c.card(96, 350, 392, 592, fill=PANEL, outline=LINE, radius=10)
    c.text(116, 370, "REGISTRE CANONIQUE", MICRO, BLUE)
    c.text(116, 394, "Projets actifs", MED)
    c.badge(365, 389, "3", BLUE, BLUE_DARK, 74)
    project_list_row(c, 430, PROJECT_TITLE, "00000001", PROJECT_ID, "attente", active=True, selected=True)
    project_list_row(c, 529, "Projet local — identité synthétique", "00000002", "gui-unverified", "attente")
    project_list_row(c, 628, "Projet historique — synthétique", "00000004", "gui-legacy", "attente")
    c.line((116, 738, 468, 738), LINE)
    c.text(116, 753, "ARCHIVES", MICRO, BLUE)
    project_list_row(c, 777, "Projet archivé — synthétique", "00000003", "gui-archived", "indisponible", archived=True)
    c.text(116, 909, "Les dossiers d’archives restent consultables.", MICRO, SUBTLE)

    c.card(505, 350, 743, 592, fill=PANEL, outline=LINE, radius=10)
    c.text(529, 370, "FICHE PROJET", MICRO, BLUE)
    c.text(529, 403, PROJECT_TITLE, HEAD)
    c.badge(1067, 389, "PROJET ACTIF", GREEN, GREEN_DARK, 144)
    c.text(529, 432, "Liaison CapCut non confirmée pendant la synchronisation automatique.", SMALL, AMBER)
    c.line((529, 464, 1224, 464), LINE)
    c.text(529, 481, "IDENTITÉ CANONIQUE", MICRO, BLUE)
    c.text(529, 510, "projectId", MICRO, SUBTLE)
    c.text(529, 532, PROJECT_ID, SMALL, CYAN)
    c.text(856, 510, "Dossier", MICRO, SUBTLE)
    c.text(856, 532, "00000001", SMALL, TEXT)
    c.text(529, 573, "draftId CapCut", MICRO, SUBTLE)
    c.text(529, 595, DRAFT_ID, SMALL, CYAN)
    c.text(856, 573, "Titre CapCut observé", MICRO, SUBTLE)
    c.text(856, 595, "Absent de l’inventaire", SMALL, MUTED)
    c.line((529, 625, 1224, 625), LINE)
    c.text(529, 646, "ÉTAT DE LA LIAISON", MICRO, BLUE)
    c.rect((529, 671, 1224, 739), RED_DARK, LINE, 7)
    c.text(549, 692, "À VÉRIFIER", SMALL, RED)
    c.wrap(690, 690, "Ne pas présenter cette relation comme vérifiée tant que le projet et le titre CapCut exact n’ont pas été comparés.", 500, SMALL, TEXT, 4)
    c.text(529, 770, "ACCÈS", MICRO, BLUE)
    c.button(529, 797, 190, "Ouvrir le dossier", h=38)
    c.button(731, 797, 151, "Déjà actif", disabled=True, h=38)
    c.text(529, 861, "La liste affiche l’identité canonique; les révisions Desktop restent locales.", MICRO, SUBTLE)
    c.text(529, 888, "Aucune donnée de production n’est importée automatiquement.", MICRO, SUBTLE)
    c.save(OUT / "projects-registry-inspector.png")
    return c


def creation():
    c = base(True)
    heading(c, "Créer un projet", "Vérifie le titre et le dossier proposé avant de confirmer la création.", "PROJETS   /   NOUVEAU PROJET")
    active_strip(c)
    steps = [("01", "Titre exact", True), ("02", "Précontrôle", False), ("03", "Confirmation", False)]
    for i, (number, label, active) in enumerate(steps):
        x = 96 + i * 384
        c.rect((x, 282, x + 368, 322), BLUE_DARK if active else PANEL, BLUE if active else LINE, 7)
        c.text(x + 17, 302, number, MICRO, BLUE if active else SUBTLE, "lm")
        c.text(x + 51, 302, label, SMALL, TEXT if active else MUTED, "lm")

    c.card(96, 346, 682, 584, fill=PANEL, outline=LINE, radius=10)
    c.text(120, 370, "IDENTITÉ DU PROJET", MICRO, BLUE)
    c.text(120, 404, "Titre exact du nouveau projet *", MED)
    c.rect((120, 435, 754, 482), BLACK, BLUE, 6, 2)
    c.text(138, 458, "Projet de démonstration — non persisté", SMALL, TEXT, "lm")
    c.line((120, 505, 754, 505), LINE)
    c.text(120, 526, "RÈGLES DU TITRE", MICRO, BLUE)
    c.text(120, 552, "1 à 120 caractères · sans espaces de bord ni saut de ligne", SMALL, MUTED)
    c.text(120, 593, "1  ·  Prévisualiser", MICRO, BLUE)
    c.text(120, 617, "Le gestionnaire vérifie le titre et indique le dossier cible ainsi que l’action prévue.", SMALL, MUTED)
    c.button(120, 659, 225, "Vérifier le projet", primary=True, h=42)
    c.rect((120, 731, 754, 848), CARD, LINE, 7)
    c.text(142, 751, "APERÇU EN ATTENTE", MICRO, SUBTLE)
    c.wrap(142, 778, "Le dossier prévu et l’action retenue apparaîtront après la vérification. Modifier le titre invalidera cet aperçu.", 580, SMALL, MUTED, 5)
    c.text(120, 883, "Aucune écriture avant la confirmation Desktop.", MICRO, AMBER)

    c.card(797, 346, 451, 584, fill=CARD, outline=LINE, radius=10)
    c.text(821, 370, "GARDE DE CRÉATION", MICRO, BLUE)
    c.text(821, 407, "Confirmation liée au titre", HEAD)
    c.wrap(821, 445, "La création devient disponible uniquement si le reçu du précontrôle correspond toujours au titre affiché.", 395, SMALL, MUTED, 5)
    c.line((821, 518, 1224, 518), LINE)
    c.text(821, 541, "DOSSIER CIBLE", MICRO, BLUE)
    c.text(821, 570, "Non déterminé avant précontrôle", SMALL, MUTED)
    c.text(821, 616, "ÉCRITURE", MICRO, BLUE)
    c.text(821, 645, "Aucune", SMALL, GREEN)
    c.button(821, 809, 402, "Confirmer la création", disabled=True, h=42)
    c.text(821, 873, "Activé après un aperçu valide du même titre.", MICRO, SUBTLE)
    c.save(OUT / "projects-create-before-preview.png")
    return c


def import_empty():
    c = base(False)
    heading(c, "Importer les projets", "Choisis une source. Son aperçu reste isolé jusqu’à ta confirmation.", "MIGRATION   /   IMPORT NATIF")
    c.badge(1077, 142, "AUCUN PROJET ACTIF", AMBER, AMBER_DARK, 171)

    # Source selector instead of two competing import forms stacked together.
    c.card(96, 208, 274, 728, fill=PANEL, outline=LINE, radius=10)
    c.text(118, 232, "SOURCE", MICRO, BLUE)
    c.rect((108, 258, 358, 342), BLUE_DARK, BLUE, 8, 2)
    c.text(126, 280, "Base D1 · SQLite", MED, TEXT)
    c.text(126, 309, "Lecture seule · source locale", MICRO, MUTED)
    c.rect((108, 356, 358, 440), CARD, LINE, 8)
    c.text(126, 378, "Export navigateur", MED, TEXT)
    c.text(126, 407, "localStorage + IndexedDB", MICRO, MUTED)
    c.line((118, 469, 348, 469), LINE)
    c.text(118, 491, "ÉTAPES", MICRO, BLUE)
    for i, label in enumerate(("Choisir la source", "Prévisualiser", "Confirmer")):
        y = 526 + i * 54
        c.badge(118, y, f"0{i + 1}", CYAN if i == 0 else SUBTLE, CYAN_DARK if i == 0 else CARD2, 40)
        c.text(172, y + 11, label, SMALL, TEXT if i == 0 else MUTED, "lm")
    c.wrap(118, 718, "La source est conservée. La confirmation relit son empreinte avant toute copie dans Desktop.", 218, SMALL, MUTED, 5)

    c.card(390, 208, 858, 728, fill=PANEL, outline=LINE, radius=10)
    c.text(416, 232, "BASE D1 · SQLITE", MICRO, BLUE)
    c.text(416, 265, "Prévisualiser une base locale", HEAD)
    c.wrap(416, 303, "La base source reste ouverte en lecture seule. Desktop n’importe rien avant la confirmation explicite.", 780, SMALL, MUTED, 5)
    c.text(416, 373, "Fichier SQLite", MICRO, SUBTLE)
    c.rect((416, 398, 1122, 445), BLACK, LINE, 6)
    c.text(434, 421, "Chemin vers la base locale Wrangler · *.sqlite", SMALL, SUBTLE, "lm")
    c.button(1138, 398, 86, "Choisir…", h=47)
    c.button(416, 468, 184, "Prévisualiser", disabled=True, h=40)
    c.text(416, 525, "APRÈS PRÉVISUALISATION", MICRO, BLUE)
    for i, label in enumerate(("Nouveaux projets", "Révisions et checkpoints", "Conflits conservés", "Liaisons sûres ou bloquées", "Empreinte de la source")):
        y = 554 + i * 47
        c.rect((416, y, 1224, y + 36), CARD, LINE, 5)
        c.text(432, y + 18, label, SMALL, MUTED, "lm")
        c.text(1206, y + 18, "après lecture", MICRO, SUBTLE, "rm")
    c.text(416, 820, "L’import navigateur est un parcours distinct, sélectionnable à gauche.", SMALL, MUTED)
    c.text(416, 865, "Aucune source n’est chargée; aucun aperçu ni reçu n’existe.", MICRO, SUBTLE)
    c.save(OUT / "projects-import-source-picker.png")
    return c


def d1_preview():
    c = base(False)
    heading(c, "Revoir l’import D1", "Compare les identités et les liaisons avant d’ajouter les données dans Desktop.", "MIGRATION   /   BASE D1   /   APERÇU")
    c.badge(1077, 142, "ÉTAT ILLUSTRATIF", AMBER, AMBER_DARK, 171)
    c.card(96, 202, 1152, 88, fill="#142338", outline="#46648a", radius=10)
    c.text(118, 222, "SOURCE EN LECTURE SEULE", MICRO, BLUE)
    c.text(118, 249, "track-content-d1-fixture.sqlite  ·  identifiants fictifs", MED)
    c.text(850, 248, "Empreinte SHA-256", MICRO, SUBTLE)
    c.text(982, 248, "8f2d…a193", SMALL, CYAN)

    metrics = [("3", "projets"), ("1", "nouveau"), ("1", "inchangé"), ("1", "conflit conservé"), ("1", "liaison bloquée")]
    x = 96
    for value, label in metrics:
        c.card(x, 306, 213, 75, fill=PANEL, outline=LINE, radius=8)
        c.text(x + 17, 325, value, HEAD, TEXT)
        c.text(x + 66, 341, label, MICRO, MUTED, "lm")
        x += 235

    c.card(96, 396, 1152, 379, fill=PANEL, outline=LINE, radius=10)
    c.text(118, 418, "PROJETS DÉTECTÉS", MICRO, BLUE)
    c.rect((116, 450, 1228, 484), CARD2, LINE, 4)
    columns = [(132, "projectId"), (350, "Projet"), (658, "Décision"), (876, "Liaison CapCut"), (1070, "Détail")]
    for x, label in columns:
        c.text(x, 467, label, MICRO, MUTED, "lm")
    rows = [
        ("fixture-new", "Projet nouveau", "À ajouter", "Sûre", GREEN),
        ("fixture-same", "Projet identique", "Aucune écriture", "Sûre", CYAN),
        ("fixture-conflict", "Projet conflictuel", "Conflit conservé", "Bloquée", AMBER),
    ]
    y = 494
    for ident, title, action, link, color in rows:
        c.rect((116, y, 1228, y + 68), CARD, LINE, 4)
        c.text(132, y + 23, ident, MICRO, CYAN, "lm")
        c.text(350, y + 23, title, SMALL, TEXT, "lm")
        c.text(658, y + 23, action, SMALL, color, "lm")
        c.text(876, y + 23, link, SMALL, color, "lm")
        c.text(1070, y + 23, "voir l’écart", MICRO, MUTED, "lm")
        y += 74
    c.text(118, 738, "Révisions courantes, checkpoints historiques et conflits restent visibles avant import.", MICRO, MUTED)

    c.card(96, 795, 1152, 136, fill=AMBER_DARK, outline="#6d5735", radius=10)
    c.text(118, 817, "CONFIRMATION LIÉE À L’APERÇU", MICRO, AMBER)
    c.wrap(118, 843, "Le moteur relira le fichier et comparera son empreinte. Si la source change, cet aperçu devient invalide.", 650, SMALL, TEXT, 4)
    c.button(835, 842, 278, "Importer en gardant les conflits visibles", primary=True, h=40)
    c.button(1125, 842, 101, "Effacer", h=40)
    c.text(118, 910, "Tous les comptes et identifiants affichés sont fictifs; aucune base n’a été lue.", MICRO, AMBER)
    c.save(OUT / "projects-import-d1-review-synthetic.png")
    return c


def browser_preview():
    c = base(False)
    heading(c, "Revoir l’export navigateur", "Inspecte les données locales et les éventuels conflits avant toute copie.", "MIGRATION   /   EXPORT NAVIGATEUR   /   APERÇU")
    c.badge(1077, 142, "ÉTAT ILLUSTRATIF", AMBER, AMBER_DARK, 171)
    c.card(96, 202, 1152, 82, fill="#142338", outline="#46648a", radius=10)
    c.text(118, 220, "ARCHIVE JSON · SOURCE INTACTE", MICRO, BLUE)
    c.text(118, 250, "track-content-browser-fixture.json  ·  2,4 Mio", MED)
    c.text(820, 249, "SHA-256", MICRO, SUBTLE)
    c.text(898, 249, "12c4…880e", SMALL, CYAN)
    c.badge(1084, 229, "LIMITE 512 MIO", CYAN, CYAN_DARK, 140)

    c.card(96, 303, 736, 468, fill=PANEL, outline=LINE, radius=10)
    c.text(120, 326, "CONTENU DÉTECTÉ", MICRO, BLUE)
    metrics = [
        ("8", "clés localStorage"),
        ("1", "base IndexedDB"),
        ("2", "magasins IndexedDB"),
        ("14", "enregistrements"),
        ("3", "exécutions historiques"),
        ("1", "version de projet"),
    ]
    x_positions = [120, 350]
    for i, (value, label) in enumerate(metrics):
        col = i % 2
        row = i // 2
        x = x_positions[col]
        y = 370 + row * 88
        c.rect((x, y, x + 208, y + 67), CARD, LINE, 6)
        c.text(x + 16, y + 16, value, HEAD, TEXT)
        c.text(x + 65, y + 32, label, MICRO, MUTED, "lm")
    c.line((120, 652, 808, 652), LINE)
    c.text(120, 674, "Données binaires", SMALL, MUTED)
    c.text(798, 674, "2,4 Mio", SMALL, CYAN, "rm")
    c.text(120, 712, "Conflits conservés", SMALL, MUTED)
    c.text(798, 712, "1", SMALL, AMBER, "rm")
    c.text(120, 744, "Liaisons bloquées", SMALL, MUTED)
    c.text(798, 744, "0", SMALL, GREEN, "rm")

    c.card(850, 303, 398, 468, fill=PANEL, outline=LINE, radius=10)
    c.text(874, 326, "GARDE D’IMPORT", MICRO, BLUE)
    c.text(874, 363, "Aperçu conservé", HEAD)
    c.wrap(874, 405, "L’export source n’est jamais supprimé. Seules les entrées vérifiées sont importées; les conflits restent visibles.", 350, SMALL, MUTED, 5)
    c.line((874, 487, 1224, 487), LINE)
    c.text(874, 512, "Empreinte relue avant copie", SMALL, GREEN)
    c.text(874, 549, "Archive limitée à 512 Mio", SMALL, CYAN)
    c.text(874, 586, "Rejeu identique idempotent", SMALL, CYAN)
    c.text(874, 623, "Reçu JSON après import", SMALL, MUTED)
    c.button(874, 686, 350, "Confirmer l’import navigateur", primary=True, h=42)

    c.card(96, 795, 1152, 136, fill=AMBER_DARK, outline="#6d5735", radius=10)
    c.text(118, 817, "APERÇU SYNTHÉTIQUE", MICRO, AMBER)
    c.wrap(118, 846, "Les compteurs et l’empreinte illustrent la disposition. Aucun fichier JSON réel n’a été ouvert.", 1000, SMALL, TEXT, 5)
    c.save(OUT / "projects-import-browser-review-synthetic.png")
    return c


def contact_sheet():
    files = [
        "projects-registry-inspector.png",
        "projects-create-before-preview.png",
        "projects-import-source-picker.png",
        "projects-import-d1-review-synthetic.png",
        "projects-import-browser-review-synthetic.png",
    ]
    sheet = Image.new("RGB", (1600, 1530), "#0b101b")
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 17)
    for i, filename in enumerate(files):
        x = (i % 2) * 800
        y = (i // 2) * 510
        img = Image.open(OUT / filename).resize((768, 480), Image.Resampling.LANCZOS)
        draw.text((x + 16, y + 6), filename.replace("projects-", "").replace(".png", "").replace("-", " "), font=font, fill="#b6c1cd")
        sheet.paste(img, (x + 16, y + 28))
    sheet.save(OUT / "projects-v519-contact-sheet.png")


if __name__ == "__main__":
    registry()
    creation()
    import_empty()
    d1_preview()
    browser_preview()
    contact_sheet()
    print(f"Generated project registry mockups in {OUT}")
