from pathlib import Path
import sys
from PIL import ImageFont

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
    TOP,
    TEXT,
    TITLE,
    Canvas,
    icon,
    shell,
)

FONT_DIR = Path("C:/Windows/Fonts")
MONO = ImageFont.truetype(str(FONT_DIR / "consola.ttf"), 12)
PROJECT_TITLE = "Diagnostic natif — fixture synthétique"
PROJECT_ID = "gui-fixture"
DRAFT_ID = "GUI-FIXTURE-DRAFT"
MODULE_DESCRIPTION = (
    "Consulte les dossiers locaux, compare les versions et conserve les notes écrites par l’équipe."
)
NATIVE_STATUS = (
    "Registre project/ lu en place; source d’import en lecture seule; création locale et notes users.md "
    "vérifiées avant écriture; commandes Desktop confirmées."
)


def base_canvas(active=False):
    c = Canvas()
    shell(
        c,
        selected_tab="Dossiers et prompts",
        context_active=active,
        module_category="Agents et projets",
        module_description=MODULE_DESCRIPTION,
        native_status=NATIVE_STATUS,
        active_project_title=PROJECT_TITLE,
        project_association=(
            "Brouillon CapCut associé : GUI-FIXTURE-DRAFT."
            if active
            else "Aucun projet Desktop actif."
        ),
    )
    return c


def page_header(c):
    c.text(96, 117, "MODULES   /   AGENTS & PROJETS", MICRO, BLUE)
    c.text(96, 140, "Dossiers et prompts", TITLE)
    c.text(
        98,
        178,
        "Parcours les sources locales, lis les prompts et garde tes notes sous contrôle.",
        SMALL,
        MUTED,
    )


def active_project_bar(c):
    c.card(96, 205, 1152, 76, fill="#142338", outline="#46648a", radius=10)
    c.badge(112, 216, "PROJET ACTIF · FIXTURE SYNTHÉTIQUE", AMBER, AMBER_DARK, 229)
    c.text(112, 248, PROJECT_TITLE, MED)
    c.text(112, 269, f"projectId  {PROJECT_ID}     ·     draftId lié  {DRAFT_ID}", MICRO, MUTED)
    c.button(986, 223, 246, "Prévisualiser le prochain dossier", h=38)


def reference_toolbar(c, show_import=True):
    items = [
        (96, 158, "Index des projets"),
        (264, 181, "Règles de project/"),
        (455, 190, "Mémoire opérationnelle"),
    ]
    for x, width, label in items:
        c.button(x, 294, width, label, h=34)
    if show_import:
        c.button(1025, 294, 223, "Importer / créer", primary=True, h=34)


def library_panel(c, x, y, w, h, selected=False, empty=False):
    c.card(x, y, w, h, fill=PANEL, outline=LINE, radius=10)
    c.text(x + 20, y + 24, "DOSSIERS LOCAUX", MICRO, BLUE)
    count = "0 résultat(s)" if empty else "1 résultat"
    c.badge(x + w - 119, y + 13, count, MUTED, CARD2, 99)
    c.rect((x + 16, y + 43, x + w - 16, y + 78), CARD2, LINE, 5)
    c.text(x + 28, y + 61, "identifiant, titre, type", SMALL, SUBTLE, "lm")
    c.rect((x + 19, y + 90, x + 31, y + 102), CARD2, LINE, 2)
    c.text(x + 40, y + 96, "Trier par type", SMALL, MUTED, "lm")
    c.button(x + w - 130, y + 83, 111, "Actualiser", h=30)
    c.line((x + 16, y + 119, x + w - 16, y + 119), LINE)
    if empty:
        icon(c, x + w / 2, y + 184, "folder", SUBTLE)
        c.text(x + w / 2, y + 215, "Aucun dossier numérique", MED, TEXT, "mm")
        c.wrap(
            x + 34,
            y + 244,
            "Les dossiers de project/ apparaîtront ici après import ou création locale.",
            w - 68,
            SMALL,
            MUTED,
            5,
        )
    else:
        selected_fill = BLUE_DARK if selected else CARD
        selected_line = BLUE if selected else LINE
        c.rect((x + 12, y + 132, x + w - 12, y + 202), selected_fill, selected_line, 7)
        icon(c, x + 34, y + 158, "folder", BLUE if selected else MUTED)
        c.text(x + 57, y + 151, "00000001 · Diagnostic", MED)
        c.text(x + 57, y + 173, "Diagnostic natif — fixture synthétique", MICRO, MUTED)
        c.text(x + 20, y + h - 37, "La bibliothèque lit project/ directement.", MICRO, SUBTLE)


def empty_reader(c, x, y, w, h):
    c.card(x, y, w, h, fill=PANEL, outline=LINE, radius=10)
    c.text(x + 22, y + 24, "LECTEUR DE DOSSIER", MICRO, BLUE)
    c.text(x + 22, y + 52, "Aucun dossier sélectionné", HEAD)
    c.line((x + 22, y + 75, x + w - 22, y + 75), LINE)
    icon(c, x + w / 2, y + 153, "context", SUBTLE)
    c.text(x + w / 2, y + 184, "Sélectionne un dossier", HEAD, TEXT, "mm")
    c.wrap(
        x + w / 2 - 230,
        y + 212,
        "Info.md, plan.md, Prompts.md, users.md et les prompts de scène s’ouvriront dans cet espace.",
        460,
        SMALL,
        MUTED,
        5,
    )
    c.text(x + w / 2, y + h - 30, "Les documents du registre restent consultables en place.", MICRO, SUBTLE, "mm")


def document_workspace(c, x, y, w, h, active_doc="Info.md", conflict=False):
    c.card(x, y, w, h, fill=PANEL, outline=LINE, radius=10)
    c.text(x + 21, y + 23, "00000001   /   FIXTURE DE DOSSIER", MICRO, BLUE)
    c.text(x + 21, y + 48, "Diagnostic natif — fixture synthétique", HEAD)
    c.text(x + 21, y + 70, "Type : Diagnostic    ·    projectId : gui-fixture", MICRO, MUTED)

    tabs = [
        ("Info.md", 78),
        ("plan.md", 78),
        ("Prompts.md", 94),
        ("users.md", 83),
        ("Prompt · Prompt de test", 165),
        ("Scène · Scène de test", 160),
    ]
    tx = x + 17
    tab_y = y + 86
    for label, width in tabs:
        selected = label == active_doc
        c.rect(
            (tx, tab_y, tx + width, tab_y + 30),
            BLUE_DARK if selected else CARD,
            BLUE if selected else LINE,
            5,
        )
        c.text(tx + width / 2, tab_y + 15, label, MICRO, TEXT if selected else MUTED, "mm")
        tx += width + 5

    c.button(x + 18, y + 126, 153, "Copier le document", h=32)
    c.text(x + 187, y + 143, "COPIE LOCALE", MICRO, SUBTLE, "lm")
    c.rect((x + 276, y + 126, x + w - 162, y + 158), CARD2, LINE, 5)
    c.text(x + 288, y + 142, "C:\\Users\\…\\Desktop\\nom-du-fichier.md", MICRO, SUBTLE, "lm")
    c.button(x + w - 150, y + 126, 132, "Enregistrer une copie", h=32)

    c.rect((x + 17, y + 169, x + w - 17, y + h - 17), "#0a111b", LINE, 7)
    if active_doc == "users.md":
        c.text(x + 34, y + 187, "users.md  ·  édition locale", MICRO, BLUE)
        c.rect((x + 29, y + 208, x + w - 29, y + 318), "#111a29", LINE, 5)
        c.text(x + 44, y + 229, "# Notes fictives", MONO, TEXT)
        c.text(x + 44, y + 252, "Note locale de démonstration, conservée mot pour mot.", MONO, MUTED)
        c.text(x + 43, y + 307, "57 / 100 000 octets", MICRO, SUBTLE)
        c.button(x + 29, y + 329, 164, "Enregistrer users.md", primary=True, h=32)
        c.button(x + 201, y + 329, 224, "Recharger la version enregistrée", h=32)
        if conflict:
            c.rect((x + 29, y + 371, x + w - 29, y + h - 29), AMBER_DARK, "#785f37", 6)
            c.text(x + 43, y + 389, "CONFLIT · brouillon local conservé", MICRO, AMBER)
            c.wrap(
                x + 43,
                y + 410,
                "users.md a changé depuis son ouverture. Le texte local est conservé; compare les deux versions avant de recharger.",
                w - 89,
                MICRO,
                TEXT,
                3,
            )
            c.text(x + 43, y + 449, "Version actuellement enregistrée (lecture seule)", MICRO, MUTED)
            c.text(x + 43, y + 469, "# Notes fictives · version enregistrée différente.", MONO, SUBTLE)
            c.button(x + w - 197, y + h - 70, 153, "Copier ma saisie locale", h=30)
    else:
        c.text(x + 34, y + 187, f"LECTURE SEULE   ·   project/00000001/{active_doc}", MICRO, BLUE)
        lines = [
            "# Fixture de dossier",
            "- Titre exact du projet : Diagnostic natif — fixture synthétique",
            "- Type de contenu : Diagnostic",
            "- projectId : gui-fixture",
            "- draftId : GUI-FIXTURE-DRAFT",
        ]
        for index, line in enumerate(lines):
            c.text(x + 34, y + 222 + index * 25, line, MONO, TEXT if index == 0 else MUTED)
        c.line((x + 29, y + 365, x + w - 29, y + 365), LINE)
        c.text(x + 34, y + 385, "La source reste inchangée. Utilise une copie pour exporter ce document.", MICRO, SUBTLE)


def native_action(c):
    c.card(96, 888, 1152, 68, fill=TOP, outline=LINE, radius=8)
    c.text(114, 907, "ACTION NATIVE", MICRO, BLUE)
    c.text(114, 931, "Le contrôle Desktop s’exécute après validation de ses préconditions.", MICRO, MUTED)
    c.button(790, 902, 438, "Auditer la parité des projets entre dossiers, web et Desktop", h=36)


def projectless():
    c = base_canvas(active=False)
    page_header(c)

    c.card(96, 205, 500, 163, fill=CARD, outline=LINE, radius=10)
    c.badge(116, 220, "CONTEXTE PROJET REQUIS", AMBER, AMBER_DARK, 160)
    c.text(116, 259, "Aucun projet Desktop actif", HEAD)
    c.wrap(
        118,
        286,
        "La création locale attend un projet lié, un draft CapCut persistant et des titres strictement identiques.",
        445,
        SMALL,
        MUTED,
        4,
    )
    c.button(116, 326, 250, "Prévisualiser le prochain dossier", disabled=True, h=30)

    c.card(614, 205, 634, 163, fill=CARD, outline=LINE, radius=10)
    c.text(635, 230, "IMPORTER UN REGISTRE project/", MICRO, BLUE)
    c.text(635, 256, "La source reste en lecture seule.", MED)
    c.wrap(
        636,
        280,
        "Prévisualise les dossiers et les fichiers avant de confirmer leur import dans le registre Desktop.",
        584,
        SMALL,
        MUTED,
        4,
    )
    c.rect((635, 323, 1028, 355), CARD2, LINE, 5)
    c.text(647, 339, "C:\\Users\\…\\track_content\\project", MICRO, SUBTLE, "lm")
    c.button(1038, 323, 190, "Prévisualiser l’import", h=32)

    for x, width, label in (
        (96, 158, "Index des projets"),
        (264, 181, "Règles de project/"),
        (455, 190, "Mémoire opérationnelle"),
    ):
        c.button(x, 382, width, label, h=34)

    library_panel(c, 96, 432, 326, 426, empty=True)
    empty_reader(c, 438, 432, 810, 426)
    native_action(c)
    c.im.save(OUT / "dossiers-projectless-empty-registry.png")


def active_reader():
    c = base_canvas(active=True)
    page_header(c)
    active_project_bar(c)
    reference_toolbar(c)
    library_panel(c, 96, 344, 306, 528, selected=True)
    document_workspace(c, 418, 344, 830, 528)
    native_action(c)
    c.im.save(OUT / "dossiers-library-reader-synthetic.png")


def users_conflict():
    c = base_canvas(active=True)
    page_header(c)
    active_project_bar(c)
    reference_toolbar(c)
    library_panel(c, 96, 344, 306, 528, selected=True)
    document_workspace(c, 418, 344, 830, 528, active_doc="users.md", conflict=True)
    native_action(c)
    c.im.save(OUT / "dossiers-users-notes-conflict.png")


def import_create_workspace():
    c = base_canvas(active=True)
    page_header(c)
    c.card(96, 205, 1152, 76, fill="#142338", outline="#46648a", radius=10)
    c.badge(112, 216, "PROJET ACTIF · FIXTURE SYNTHÉTIQUE", AMBER, AMBER_DARK, 229)
    c.text(112, 248, PROJECT_TITLE, MED)
    c.text(112, 269, f"projectId  {PROJECT_ID}     ·     draftId lié  {DRAFT_ID}", MICRO, MUTED)

    c.card(96, 306, 543, 539, fill=PANEL, outline=LINE, radius=10)
    c.text(119, 333, "CRÉER UN DOSSIER LOCAL", MICRO, BLUE)
    c.text(119, 363, "Préparer le prochain dossier", HEAD)
    c.wrap(
        120,
        392,
        "Pour un projet Desktop déjà lié, l’aperçu vérifie l’Index, le draft et le titre CapCut avant de proposer les fichiers.",
        490,
        SMALL,
        MUTED,
        5,
    )
    c.line((119, 458, 616, 458), LINE)
    c.text(120, 482, "LIAISON REQUISE", MICRO, SUBTLE)
    for index, label in enumerate((
        "Projet natif actif : gui-fixture",
        "draftId persistant : GUI-FIXTURE-DRAFT",
        "Titre CapCut identique au titre du projet",
    )):
        yy = 513 + index * 38
        c.rect((120, yy - 2, 136, yy + 14), CARD2, BLUE, 4)
        c.line((124, yy + 6, 128, yy + 10, 133, yy + 2), BLUE, 2)
        c.text(149, yy + 6, label, SMALL, TEXT, "lm")
    c.button(120, 644, 301, "Prévisualiser le prochain dossier", primary=True, h=40)
    c.wrap(
        120,
        705,
        "La confirmation locale écrit Info.md, plan.md, Prompts.md, users.md, Prompts/Scenes/ et Index.md. Elle ne crée ni ne modifie un projet Studio ou CapCut.",
        487,
        MICRO,
        MUTED,
        4,
    )
    c.text(120, 802, "Aucun aperçu ni fichier créé dans cet état.", MICRO, SUBTLE)

    c.card(657, 306, 591, 539, fill=CARD, outline=LINE, radius=10)
    c.text(680, 333, "IMPORTER project/", MICRO, BLUE)
    c.text(680, 363, "Source en lecture seule", HEAD)
    c.wrap(
        681,
        392,
        "L’aperçu contrôle identifiants, titres, empreinte, artefacts de production et historiques. Les projets divergents sont préservés pour comparaison.",
        535,
        SMALL,
        MUTED,
        5,
    )
    c.text(681, 477, "DOSSIER SOURCE", MICRO, SUBTLE)
    c.rect((680, 497, 1021, 534), CARD2, LINE, 5)
    c.text(694, 516, "C:\\Users\\…\\track_content\\project", MICRO, SUBTLE, "lm")
    c.button(1031, 497, 194, "Prévisualiser l’import", h=37)
    c.line((680, 557, 1224, 557), LINE)
    c.text(681, 581, "APRÈS L’APERÇU", MICRO, BLUE)
    c.text(681, 610, "Empreinte source et nombre de projets/fichiers", SMALL, MUTED)
    c.text(681, 638, "Nouveaux dossiers · versions divergentes · octets", SMALL, MUTED)
    c.text(681, 666, "Artefacts, historiques liés et exécutions", SMALL, MUTED)
    c.wrap(
        681,
        715,
        "Confirmer l’import exige que le chemin soit inchangé et que la source n’ait pas déjà été importée. L’aperçu doit être refait après toute modification.",
        530,
        MICRO,
        SUBTLE,
        4,
    )
    c.button(681, 784, 194, "Confirmer l’import", disabled=True, h=36)
    c.text(891, 802, "Disponible après un aperçu valide.", MICRO, SUBTLE, "lm")

    for x, width, label in (
        (96, 158, "Index des projets"),
        (264, 181, "Règles de project/"),
        (455, 190, "Mémoire opérationnelle"),
    ):
        c.button(x, 856, width, label, h=28)
    native_action(c)
    c.im.save(OUT / "dossiers-import-create-synthetic.png")


if __name__ == "__main__":
    projectless()
    active_reader()
    users_conflict()
    import_create_workspace()
