from pathlib import Path
import sys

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
    shell,
)


DESCRIPTION = "Classe l’origine de chaque média et ordonne les traitements. Le résumé et les étapes de workflow sont calculés depuis les fiches individuelles."
MODULE_DESCRIPTION = "Classer l’origine, le type et le traitement des médias du projet."
NATIVE_STATUS = (
    "Adaptateur natif partiel : catalogue projet, filtres, origine, traitements, dérivés, workflow adaptatif, révisions et opérations SQLite; CLI fermée list/validate/save; inspection CapCut allowlistée dans le module puis import explicite; test sur brouillon de copie et installateur à achever"
)
PROJECT_TITLE = "Diagnostic natif — fixture synthétique"


def header(c):
    c.text(96, 117, "MODULES   /   ANALYSE", MICRO, BLUE)
    c.text(96, 140, "Classification des médias", TITLE)
    c.wrap(98, 178, DESCRIPTION, 1120, SMALL, MUTED, 3)


def filter_control(c, x, y, width, label, value):
    c.text(x, y, label.upper(), MICRO, SUBTLE)
    c.rect((x, y + 19, x + width, y + 52), CARD2, LINE, 5)
    c.text(x + 12, y + 36, value, SMALL, TEXT, "lm")
    cx = x + width - 16
    c.d.polygon(((cx - 4, y + 32), (cx + 4, y + 32), (cx, y + 37)), fill=MUTED)


def active_empty_catalog():
    c = Canvas()
    shell(
        c,
        selected_tab="Classification des médias",
        context_active=True,
        module_category="Analyse",
        module_description=MODULE_DESCRIPTION,
        native_status=NATIVE_STATUS,
        active_project_title=PROJECT_TITLE,
        project_association="Un projet CapCut est associé.",
    )
    header(c)

    c.card(96, 210, 1152, 90, fill="#142338", outline="#46648a", radius=10)
    c.badge(116, 226, "FIXTURE SYNTHÉTIQUE", AMBER, AMBER_DARK, 148)
    c.text(116, 258, PROJECT_TITLE, MED)
    c.text(116, 282, "projectId : gui-fixture   ·   draftId : GUI-FIXTURE-DRAFT   ·   révision active 1", SMALL, MUTED)
    c.button(978, 236, 238, "Changer de projet actif…", h=38)

    c.card(96, 314, 740, 150, fill=CARD, outline=LINE, radius=10)
    c.text(118, 337, "CLASSIFICATION CALCULÉE DU PROJET", MICRO, BLUE)
    c.badge(663, 327, "À CLASSER", AMBER, AMBER_DARK, 132)
    c.text(118, 367, "0", TITLE)
    c.text(150, 375, "média", SMALL, MUTED)
    c.line((257, 366, 257, 431), LINE)
    c.text(281, 367, "0", HEAD, TEXT)
    c.text(281, 394, "classé(s)", SMALL, MUTED)
    c.text(418, 367, "0", HEAD, TEXT)
    c.text(418, 394, "à classer", SMALL, MUTED)
    c.line((532, 366, 532, 431), LINE)
    c.text(554, 369, "0 original  ·  0 réutilisé  ·  0 hybride", SMALL, MUTED)
    c.text(554, 397, "Catalogue vide · aucune origine calculée", MICRO, SUBTLE)

    c.card(858, 314, 390, 150, fill=PANEL, outline=LINE, radius=10)
    c.text(880, 337, "WORKFLOW CONSERVATEUR", MICRO, BLUE)
    c.wrap(880, 362, "Étapes nécessaires selon les traitements", 344, MED, TEXT, 3)
    c.wrap(880, 392, "idea · niche · type · rights · brief · script · prompts · images · animation · voice · capcut · quality · publication", 342, MICRO, MUTED, 3)
    c.text(880, 441, "Voix optionnelle selon les traitements.", MICRO, SUBTLE)

    c.rect((96, 478, 1248, 528), TOP, LINE, 8)
    c.button(108, 486, 214, "Enregistrer la révision locale", disabled=True, h=34)
    c.button(332, 486, 186, "Recharger la révision", h=34)
    c.button(528, 486, 266, "Importer l’inventaire CapCut inspecté", disabled=True, h=34)
    c.button(804, 486, 206, "Copier le catalogue JSON", h=34)
    c.text(1026, 503, "Révision chargée 1 · aucune modification", MICRO, SUBTLE, "lm")

    c.card(96, 542, 1152, 144, fill=CARD, outline=LINE, radius=10)
    c.text(116, 559, "RECHERCHE ET FILTRES", MICRO, BLUE)
    c.rect((116, 581, 656, 613), PANEL, LINE, 5)
    c.text(130, 597, "nom, identifiant, chemin, segment, note, traitement…", SMALL, SUBTLE, "lm")
    c.button(667, 581, 90, "Effacer", h=32)
    filters = [
        (116, "Origine", "Toutes"),
        (338, "Classement", "Tous"),
        (560, "Détail", "Tous"),
        (782, "Surface", "Toutes"),
        (1004, "Traitement", "Tous"),
    ]
    for x, label, value in filters:
        filter_control(c, x, 626, 204, label, value)

    c.card(96, 700, 740, 220, fill=CARD, outline=LINE, radius=10)
    c.text(118, 714, "REGISTRE MÉDIA", MICRO, BLUE)
    c.text(118, 741, "Aucun média dans le catalogue du projet actif.", MED)
    c.wrap(118, 771, "L’inspection CapCut ci-dessous reste en lecture seule; son inventaire ne rejoint ce registre qu’après un import explicite.", 690, SMALL, MUTED, 4)
    c.rect((118, 820, 814, 892), PANEL, LINE, 7)
    c.text(466, 846, "0 média · 0 résultat de filtre", SMALL, SUBTLE, "mm")
    c.text(466, 870, "Les fiches apparaîtront ici après import ou ajout validé.", MICRO, SUBTLE, "mm")

    c.card(858, 700, 390, 220, fill=PANEL, outline=LINE, radius=10)
    c.text(880, 714, "HISTORIQUE DE CLASSIFICATION", MICRO, BLUE)
    c.text(880, 744, "0 opération", MED)
    c.wrap(880, 773, "Les sauvegardes et leurs résultats apparaîtront ici.", 340, SMALL, MUTED, 3)
    c.button(880, 813, 342, "Ouvrir l’historique complet des opérations", h=34)
    c.line((880, 860, 1222, 860), LINE)
    c.text(880, 875, "LECTURE CAPCUT", MICRO, SUBTLE)
    c.button(880, 884, 342, "Inspecter les médias CapCut pour variations", primary=True, h=30)

    c.im.save(OUT / "media-active-empty-catalog.png")


def needs_project():
    c = Canvas()
    shell(
        c,
        selected_tab="Classification des médias",
        context_active=False,
        module_category="Analyse",
        module_description=MODULE_DESCRIPTION,
        native_status=NATIVE_STATUS,
        project_association="Aucun projet actif.",
    )
    header(c)

    c.card(96, 222, 1152, 294, fill=CARD, outline=LINE, radius=12)
    c.badge(126, 253, "CONTEXTE REQUIS", AMBER, AMBER_DARK, 132)
    c.text(126, 302, "Inventaire non chargé", TITLE)
    c.wrap(
        128,
        350,
        "Les médias, filtres et traitements viennent du projet CapCut actif. Choisis un projet pour les afficher.",
        760,
        REG,
        MUTED,
        7,
    )
    c.button(128, 430, 250, "Choisir un projet natif…", primary=True, h=42)
    c.line((840, 260, 840, 478), LINE)
    c.text(876, 276, "APRÈS LE CHOIX DU PROJET", MICRO, BLUE)
    c.text(876, 313, "Catalogue média", MED)
    c.text(876, 343, "Résumé et workflow calculés", SMALL, MUTED)
    c.text(876, 372, "Recherche et filtres", MED)
    c.text(876, 402, "Origine · classement · détail", SMALL, MUTED)
    c.text(876, 426, "Surface · traitement", SMALL, MUTED)
    c.text(876, 455, "Révisions locales et historique", MED)
    c.im.save(OUT / "media-needs-project.png")


if __name__ == "__main__":
    active_empty_catalog()
    needs_project()
