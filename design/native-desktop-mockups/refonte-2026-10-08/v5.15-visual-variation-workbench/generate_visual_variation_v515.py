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


DESCRIPTION = "Inspection, précontrôle, rendu MP4 image-only et ajout transactionnel d’une piste miroir au brouillon CapCut lié."
NATIVE_STATUS = (
    "Adaptateur natif partiel : inspection, sélection manuelle, précontrôle, quatre recettes de rendu et ajout transactionnel d’une piste miroir au draft exact allowlistés; pistes existantes et miroirs vérifiés, restauration à l’échec/reprise; smoke r20 du paquet vérifié sur fixture CapCut; watcher continu, comparaison/aperçu intégrés, essai sur copie réelle et parcours egui restent à valider."
)
CONTEXT_WARNING = "Choisis un projet dont le draftId est lié et dont les titres Studio et CapCut correspondent exactement."
MEDIA_HELP = "Inspecte d’abord le brouillon. Coche explicitement chaque vidéo à traiter comme média réutilisé ou hybride; aucune vidéo n’est sélectionnée par défaut."
NO_REPORT = "Aucun rapport chargé. Utilise l’action d’inspection ci-dessous."
WATCHER_HELP = "Le watcher ne traite que les médias explicitement choisis. Son état est conservé dans SQLite et son worker est relancé au démarrage de Desktop."
WATCHER_EMPTY = "État non chargé. Sélectionne « Consulter l’état » dans les actions natives, puis exécute l’action de lecture."


def button(c, x, y, w, h, label, primary=False, disabled=False, font=SMALL):
    if disabled:
        fill, stroke, fg = "#080d14", LINE, SUBTLE
    elif primary:
        fill, stroke, fg = BLUE, BLUE, "#080d14"
    else:
        fill, stroke, fg = CARD2, LINE, TEXT
    c.rect((x, y, x + w, y + h), fill, stroke, 5)
    words, lines, current = label.split(), [], ""
    for word in words:
        candidate = f"{current} {word}".strip()
        if c.d.textbbox((0, 0), candidate, font=font)[2] <= w - 22 or not current:
            current = candidate
        else:
            lines.append(current)
            current = word
    if current:
        lines.append(current)
    line_height = font.size + 3
    first_y = y + (h - len(lines) * line_height) / 2 + line_height / 2
    for index, line in enumerate(lines):
        c.text(x + w / 2, first_y + index * line_height, line, font, fg, "mm")


def header(c):
    c.text(96, 117, "MODULES   /   VARIATIONS VISUELLES", MICRO, BLUE)
    c.text(96, 140, "Variations visuelles", TITLE)
    c.text(98, 178, DESCRIPTION, SMALL, MUTED)


def draw(active):
    c = Canvas()
    shell(
        c,
        selected_tab="Variations visuelles",
        context_active=active,
        module_category="Rendu",
        module_description="Rendre des variantes surveillées et appliquer les miroirs sûrs dans CapCut.",
        native_status=NATIVE_STATUS,
        project_association="Un projet CapCut est associé.",
    )
    header(c)

    c.card(96, 222, 1152, 128, fill="#142338" if active else CARD, outline="#46648a" if active else LINE, radius=10)
    if active:
        c.badge(118, 239, "FIXTURE SYNTHÉTIQUE", AMBER, AMBER_DARK, 148)
        c.text(118, 270, "Diagnostic natif — fixture synthétique", MED)
        c.text(118, 300, "projectId : gui-fixture", SMALL, MUTED)
        c.text(381, 300, "draftId : GUI-FIXTURE-DRAFT", SMALL, MUTED)
        c.text(118, 326, "Titre Studio : Diagnostic natif — fixture synthétique · titre CapCut : Diagnostic natif — fixture synthétique", MICRO, SUBTLE)
    else:
        c.badge(118, 239, "CONTEXTE VERROUILLÉ", AMBER, AMBER_DARK, 144)
        c.text(118, 270, "projectId : aucun", SMALL, MUTED)
        c.text(118, 296, "draftId : aucune liaison", SMALL, MUTED)
        c.text(118, 322, CONTEXT_WARNING, MICRO, AMBER)
    button(c, 976, 263, 240, 40, "Changer de projet actif…")

    # Draft media and its explicit selection occupy the primary work area.
    c.card(96, 372, 740, 216, fill=CARD, outline=LINE, radius=10)
    c.text(120, 395, "01  ·  MÉDIAS VIDÉO DU BROUILLON", MICRO, BLUE)
    c.text(120, 421, "Médias vidéo du brouillon", MED)
    c.wrap(120, 449, MEDIA_HELP, 680, SMALL, MUTED, 4)
    c.rect((120, 510, 808, 566), PANEL, LINE, 7)
    c.text(142, 528, NO_REPORT, SMALL, SUBTLE)

    c.card(96, 608, 740, 314, fill=CARD, outline=LINE, radius=10)
    c.text(120, 630, "02  ·  ACTIONS NATIVES DÉJÀ RACCORDÉES", MICRO, BLUE)
    c.text(120, 655, "Actions natives déjà raccordées", MED)
    c.wrap(120, 681, "Les formulaires utilisent les entrées et précontrôles du registre partagé; les écritures et rendus nécessitent une confirmation Desktop.", 680, MICRO, MUTED, 3)
    button(c, 120, 723, 334, 58, "Inspecter les médias CapCut pour variations", primary=True)
    button(c, 466, 723, 342, 58, "Précontrôler une variation visuelle")
    button(c, 120, 793, 334, 58, "Ajouter ou corriger une piste miroir du brouillon lié")
    button(c, 466, 793, 342, 58, "Créer les variantes vidéo image-only")
    c.wrap(120, 879, "Les commandes allowlistées apparaissent ici après sélection. Les modules sans commande enregistrée restent signalés comme non raccordés.", 680, MICRO, SUBTLE, 3)

    # Persistent watcher actions stay together with their explicit empty state.
    c.card(858, 372, 390, 550, fill=PANEL, outline=LINE, radius=10)
    c.text(882, 395, "SURVEILLANCE", MICRO, BLUE)
    c.text(882, 421, "Surveillance miroir persistante", MED)
    c.wrap(882, 451, WATCHER_HELP, 342, MICRO, MUTED, 3)
    button(c, 882, 504, 342, 44, "Choisir l’action « Consulter l’état »")
    c.rect((882, 566, 1224, 669), CARD, LINE, 7)
    c.text(902, 584, "ÉTAT NON CHARGÉ", MICRO, AMBER)
    c.wrap(902, 608, WATCHER_EMPTY, 304, SMALL, MUTED, 4)
    c.line((882, 689, 1224, 689), LINE)
    c.text(882, 707, "COMMANDES DE SURVEILLANCE", MICRO, SUBTLE)
    button(c, 882, 735, 342, 48, "Consulter l’état de la surveillance visuelle")
    button(c, 882, 794, 342, 48, "Démarrer la surveillance miroir automatique")
    button(c, 882, 853, 342, 48, "Arrêter la surveillance miroir automatique")

    name = "visual-variation-active-linked-empty.png" if active else "visual-variation-needs-exact-link.png"
    c.im.save(OUT / name)


if __name__ == "__main__":
    draw(active=True)
    draw(active=False)
