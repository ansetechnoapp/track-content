from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).parent
BASE = ROOT / "baseline" / "live-text-audio-1920x1028.png"
MOCKUP_DIR = ROOT / "mockup"

FONT = Path("C:/Windows/Fonts/segoeui.ttf")
FONT_BOLD = Path("C:/Windows/Fonts/segoeuib.ttf")

BG = "#141519"
PANEL = "#1A1B20"
CARD = "#212228"
STROKE = "#32333A"
TEXT = "#E2E3E5"
MUTED = "#8E9098"
CYAN = "#00C1CD"
EMERALD = "#10B981"
ORANGE = "#F4A62A"
RED = "#EF4444"
PURPLE = "#8B5CF6"


def font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONT_BOLD if bold else FONT), size)


def render_top_tabs(draw: ImageDraw.ImageDraw, active_tab: str) -> None:
    # Redraw studio tabs area in the top header
    # Tabs: Montage vidéo | Timeline | Texte | Audio | Visuels du script
    draw.rectangle((360, 48, 880, 84), fill=BG)
    tabs = [
        ("Montage vidéo", False),
        ("Timeline", False),
        ("Texte", active_tab == "Texte"),
        ("Audio", active_tab == "Audio"),
        ("Visuels du script", active_tab == "Visuels du script"),
    ]
    x = 368
    for label, is_active in tabs:
        w = int(draw.textlength(label, font=font(11, is_active))) + 18
        if is_active:
            draw.rounded_rectangle((x, 52, x + w, 80), radius=4, fill="#23242B", outline=CYAN, width=1)
            draw.text((x + 9, 58), label, fill=CYAN, font=font(11, True))
        else:
            draw.rounded_rectangle((x, 52, x + w, 80), radius=4, fill=BG)
            draw.text((x + 9, 58), label, fill=MUTED, font=font(11))
        x += w + 6


def render_texte_mockup() -> None:
    img = Image.open(BASE).convert("RGB")
    draw = ImageDraw.Draw(img)

    render_top_tabs(draw, "Texte")

    # In Inspector (right panel, ~1390 to 1910, y: 110 to 670):
    # System créatif, Compréhension, Texte & mouvement, Revue (Son is removed)
    # Clear Inspector from y: 520 down to 670
    draw.rectangle((1395, 500, 1910, 670), fill=BG)
    
    # In Compréhension / Passage actions (add quick bridge buttons)
    draw.rectangle((1405, 510, 1900, 560), fill=CARD, outline=STROKE, width=1)
    draw.text((1415, 516), "PONT SCRIPT & VISUELS", fill=MUTED, font=font(9, True))
    # Button 1: Illustrer dans Visuels du script
    draw.rounded_rectangle((1415, 532, 1640, 554), radius=4, fill="#1B262C", outline=CYAN, width=1)
    draw.text((1425, 536), "🖼 Illustrer ce passage", fill=CYAN, font=font(9, True))
    # Button 2: Caler un SFX
    draw.rounded_rectangle((1650, 532, 1850, 554), radius=4, fill="#241E2D", outline=PURPLE, width=1)
    draw.text((1660, 536), "🔊 Caler un son / SFX", fill=PURPLE, font=font(9, True))

    # Review section accordion
    draw.text((1405, 575), "▶  Revue et cohérence globale", fill=TEXT, font=font(11, True))
    draw.line((1405, 595, 1900, 595), fill=STROKE, width=1)
    draw.text((1415, 605), "Diagnostic : 0 conflit de synchronisation détecté.", fill=MUTED, font=font(9))

    # Timeline panel at the bottom (y: 678 to 1020, x: 10 to 1910)
    # Redraw timeline with 5 comfortable rows instead of 7
    # Left track headers: x: 18 to 260
    # Right track canvas: x: 260 to 1905
    timeline_top = 718
    timeline_bottom = 1018
    draw.rectangle((18, timeline_top, 1905, timeline_bottom), fill="#121316")

    tracks = [
        ("Passages · manuel", "#3B82F6", True),
        ("Texte · narration", "#F59E0B", False),
        ("Sous-titres", "#E2E3E5", False),
        ("Texte graphique", "#EC4899", False),
        ("Voix (repère diction)", "#10B981", False),
    ]

    row_h = (timeline_bottom - timeline_top) // len(tracks)
    for i, (name, color, is_passage) in enumerate(tracks):
        y1 = timeline_top + i * row_h
        y2 = y1 + row_h
        draw.line((18, y2, 1905, y2), fill=STROKE, width=1)
        # Track label background
        draw.rectangle((18, y1, 260, y2 - 1), fill="#18191E")
        draw.line((260, y1, 260, y2 - 1), fill=STROKE, width=1)
        draw.text((28, y1 + row_h // 2 - 8), name, fill=TEXT if not is_passage else CYAN, font=font(10, True))

        # Example blocks on track
        if i == 0:  # Passages
            draw.rounded_rectangle((280, y1 + 4, 620, y2 - 5), radius=4, fill="#1E293B", outline="#3B82F6", width=1)
            draw.text((290, y1 + 10), "05/09/2012 15:54 · COMBE D1", fill="#93C5FD", font=font(9, True))
            draw.rounded_rectangle((630, y1 + 4, 1100, y2 - 5), radius=4, fill="#1E293B", outline="#3B82F6", width=1)
            draw.text((640, y1 + 10), "PARKING DU MARTINET · CUL-DE-SAC", fill="#93C5FD", font=font(9, True))
            draw.rounded_rectangle((1110, y1 + 4, 1600, y2 - 5), radius=4, fill="#1E293B", outline="#3B82F6", width=1)
            draw.text((1120, y1 + 10), "25 DOUILLES · 4 VICTIMES", fill="#93C5FD", font=font(9, True))
        elif i == 4:  # Voix repère
            draw.rounded_rectangle((280, y1 + 4, 1850, y2 - 5), radius=4, fill="#064E3B", outline="#10B981", width=1)
            draw.text((290, y1 + 10), "🎙 voicebooking-lucile-pa (Piste audio repère · cliquer pour éditer dans l'atelier Audio)", fill="#A7F3D0", font=font(9))

    out_path = MOCKUP_DIR / "01-texte-workbench.png"
    img.save(out_path)
    print(f"Saved: {out_path}")


def render_audio_mockup() -> None:
    img = Image.open(BASE).convert("RGB")
    draw = ImageDraw.Draw(img)

    render_top_tabs(draw, "Audio")

    # Left panel (x: 10 to 535, y: 110 to 665): SOURCES & PISTES AUDIO
    draw.rectangle((10, 110, 535, 665), fill=BG)
    draw.text((20, 122), "SOURCES AUDIO", fill=CYAN, font=font(11, True))
    draw.text((150, 122), "Repères du script", fill=MUTED, font=font(11))
    draw.text((285, 122), "Bibliothèque", fill=MUTED, font=font(11))
    draw.line((18, 145, 528, 145), fill=STROKE, width=1)
    draw.line((18, 145, 130, 145), fill=CYAN, width=2)

    # Actions: + Importer un audio
    draw.rounded_rectangle((20, 156, 170, 184), radius=4, fill="#1E293B", outline=CYAN, width=1)
    draw.text((30, 162), "➕ Importer un audio…", fill=CYAN, font=font(9, True))
    # Filter pills
    filters = ["Tout", "Voix", "Musique", "SFX"]
    fx = 185
    for f in filters:
        is_sel = f == "Tout"
        w = int(draw.textlength(f, font=font(9))) + 14
        draw.rounded_rectangle((fx, 158, fx + w, 182), radius=3, fill="#25262D" if is_sel else BG, outline=CYAN if is_sel else STROKE)
        draw.text((fx + 7, 163), f, fill=TEXT if is_sel else MUTED, font=font(9))
        fx += w + 6

    # Audio clip cards
    clips = [
        ("🎙 Voix off · Lucile (VoiceBooking)", "Voix", "00:00 - 00:33 (33s)", "0.0 dB", EMERALD),
        ("🎵 Suspense Drone Tension B", "Musique", "00:00 - 00:33 · Ducking actif", "-6.0 dB", "#3B82F6"),
        ("⚡ SFX Clochette Chronomètre", "SFX", "00:28 - 00:30 · ⚓ Ancré mot 'chrono'", "+1.5 dB", PURPLE),
    ]
    cy = 198
    for title, role, sub, gain, accent in clips:
        draw.rounded_rectangle((20, cy, 525, cy + 68), radius=6, fill=CARD, outline=accent, width=1)
        draw.rounded_rectangle((30, cy + 8, 75, cy + 28), radius=4, fill="#121316", outline=accent)
        draw.text((36, cy + 12), role, fill=accent, font=font(9, True))
        draw.text((85, cy + 10), title, fill=TEXT, font=font(10, True))
        draw.text((30, cy + 34), sub, fill=MUTED, font=font(9))
        draw.text((30, cy + 48), f"Gain : {gain}", fill=TEXT, font=font(9, True))
        # Button: centrer curseur
        draw.rounded_rectangle((410, cy + 38, 515, cy + 60), radius=4, fill="#1B1C22", outline=STROKE)
        draw.text((422, cy + 42), "Aller au clip", fill=MUTED, font=font(8))
        cy += 78

    # Right Inspector (x: 1395 to 1910, y: 110 to 665): INSPECTEUR AUDIO
    draw.rectangle((1395, 110, 1910, 665), fill=BG)
    draw.text((1405, 122), "INSPECTEUR AUDIO", fill=TEXT, font=font(11, True))
    draw.line((1405, 145, 1900, 145), fill=STROKE, width=1)

    # Section 1: Mixage & Dynamique
    draw.text((1405, 156), "▼  Mixage & Dynamique", fill=CYAN, font=font(11, True))
    draw.text((1415, 180), "Clip sélectionné : 🎵 Suspense Drone Tension B", fill=TEXT, font=font(9, True))
    draw.text((1415, 202), "Gain master · -6.0 dB", fill=MUTED, font=font(9))
    draw.rounded_rectangle((1415, 218, 1880, 224), radius=3, fill="#2C2D35")
    draw.rounded_rectangle((1415, 218, 1600, 224), radius=3, fill=CYAN)
    draw.ellipse((1594, 214, 1606, 228), fill="#FFFFFF")

    draw.text((1415, 238), "Fondu d'entrée (Fade in) : 1 200 ms", fill=MUTED, font=font(9))
    draw.text((1680, 238), "Sortie : 800 ms", fill=MUTED, font=font(9))

    # Ducking switch
    draw.rounded_rectangle((1415, 262, 1435, 280), radius=3, fill=CYAN)
    draw.text((1421, 264), "✓", fill="#000", font=font(10, True))
    draw.text((1445, 265), "Atténuer sous la voix (Auto-ducking -8 dB)", fill=TEXT, font=font(9, True))

    # Section 2: Ancrage temporel & Script
    draw.text((1405, 310), "▼  Ancrage temporel & Script", fill=CYAN, font=font(11, True))
    draw.line((1405, 332, 1900, 332), fill=STROKE, width=1)
    draw.text((1415, 342), "Mode d'ancrage : Lié à un mot (Token)", fill=TEXT, font=font(9))
    draw.rounded_rectangle((1415, 360, 1880, 386), radius=4, fill=CARD, outline=STROKE)
    draw.text((1425, 366), "Mot cible : 'CHRONO' (Passage 4 · 00:28.400)", fill=CYAN, font=font(9, True))
    draw.text((1415, 396), "Décalage (Offset) : -150 ms (juste avant l'impact du mot)", fill=MUTED, font=font(8))

    # Section 3: Pauses, Silences & Rythme
    draw.text((1405, 430), "▼  Détection des pauses & silences", fill=CYAN, font=font(11, True))
    draw.line((1405, 452, 1900, 452), fill=STROKE, width=1)
    draw.text((1415, 464), "Analyse de la piste voix : 3 silences > 400 ms détectés", fill=TEXT, font=font(9))
    draw.rounded_rectangle((1415, 484, 1600, 506), radius=4, fill="#1C2826", outline=EMERALD)
    draw.text((1425, 489), "⚡ Compacter les silences", fill=EMERALD, font=font(9, True))

    # Bottom Timeline: 4 tall rows (timeline_top: 718 to 1018)
    timeline_top = 718
    timeline_bottom = 1018
    draw.rectangle((18, timeline_top, 1905, timeline_bottom), fill="#101114")

    tracks = [
        ("Passages · repère script", "#3B82F6", True),
        ("Voix (Voiceover)", EMERALD, False),
        ("Musique (Music · Ducking)", "#3B82F6", False),
        ("Effets sonores (SFX)", PURPLE, False),
    ]

    row_h = (timeline_bottom - timeline_top) // len(tracks)
    for i, (name, color, is_passage) in enumerate(tracks):
        y1 = timeline_top + i * row_h
        y2 = y1 + row_h
        draw.line((18, y2, 1905, y2), fill=STROKE, width=1)
        # Track label
        draw.rectangle((18, y1, 260, y2 - 1), fill="#18191E")
        draw.line((260, y1, 260, y2 - 1), fill=STROKE, width=1)
        draw.text((28, y1 + row_h // 2 - 8), name, fill=color, font=font(10, True))

        if i == 0:  # Passages
            draw.rounded_rectangle((280, y1 + 6, 620, y2 - 7), radius=4, fill="#1E293B", outline="#3B82F6", width=1)
            draw.text((290, y1 + 14), "Passage 1 : COMBE D1", fill="#93C5FD", font=font(9))
            draw.rounded_rectangle((630, y1 + 6, 1100, y2 - 7), radius=4, fill="#1E293B", outline="#3B82F6", width=1)
            draw.text((640, y1 + 14), "Passage 2 : LE MARTINET", fill="#93C5FD", font=font(9))
            draw.rounded_rectangle((1110, y1 + 6, 1600, y2 - 7), radius=4, fill="#1E293B", outline="#3B82F6", width=1)
            draw.text((1120, y1 + 14), "Passage 3 : 25 DOUILLES", fill="#93C5FD", font=font(9))
        elif i == 1:  # Voix
            draw.rounded_rectangle((280, y1 + 6, 1850, y2 - 7), radius=4, fill="#064E3B", outline=EMERALD, width=2)
            draw.text((290, y1 + 14), "🎙 VoiceBooking Lucile · Gain: 0.0 dB · Enveloppe vocale stable", fill="#A7F3D0", font=font(10, True))
        elif i == 2:  # Musique
            draw.rounded_rectangle((280, y1 + 6, 1850, y2 - 7), radius=4, fill="#172554", outline="#3B82F6", width=1)
            draw.text((290, y1 + 14), "🎵 Suspense Drone · Gain: -6 dB (Ducking sous voix actif) · Fondu in: 1.2s", fill="#93C5FD", font=font(9))
        elif i == 3:  # SFX
            draw.rounded_rectangle((1520, y1 + 6, 1650, y2 - 7), radius=4, fill="#3B0764", outline=PURPLE, width=2)
            draw.text((1526, y1 + 14), "⚡ Clochette (⚓ Mot)", fill="#F5D0FE", font=font(9, True))

    out_path = MOCKUP_DIR / "02-audio-workbench.png"
    img.save(out_path)
    print(f"Saved: {out_path}")


def render_script_visuals_sync_mockup() -> None:
    img = Image.open(BASE).convert("RGB")
    draw = ImageDraw.Draw(img)

    render_top_tabs(draw, "Visuels du script")

    # In ScriptVisuals, the 3 columns are:
    # Col 1: Script et passages (x: 10 to 520)
    # Col 2: Recherche de visuels & B-roll (x: 525 to 1390)
    # Col 3: Inspecteur & Validation de transfert (x: 1395 to 1910)
    draw.rectangle((10, 110, 520, 665), fill=BG)
    draw.text((20, 122), "SCRIPT ET PASSAGES", fill=CYAN, font=font(11, True))
    draw.line((18, 145, 515, 145), fill=STROKE, width=1)

    # Synchronization status banner with Texte
    draw.rounded_rectangle((20, 155, 510, 192), radius=4, fill="#063529", outline=EMERALD, width=1)
    draw.text((30, 162), "✓ SYNCHRONISÉ AVEC L'ATELIER TEXTE", fill=EMERALD, font=font(9, True))
    draw.text((30, 175), "3 passages · Voix off reliée (33s) · Timecodes calés", fill="#A7F3D0", font=font(8))
    # Quick resync button
    draw.rounded_rectangle((415, 160, 500, 185), radius=3, fill="#0B4E3E", outline=EMERALD)
    draw.text((424, 166), "🔄 Réaligner", fill="#FFFFFF", font=font(8, True))

    # Passages list with quick bridge
    passages = [
        ("05/09/2012 15:54 · COMBE D1", "00:00 - 00:07", True, "Lieu isolé, route forestière"),
        ("PARKING DU MARTINET · CUL-DE-S...", "00:07 - 00:16", False, "Véhicule arrêté, découverte"),
        ("25 DOUILLES · 4 VICTIMES", "00:16 - 00:28", False, "Scène de crime, enquête"),
    ]
    py = 202
    for title, tc, is_active, note in passages:
        draw.rounded_rectangle((20, py, 510, py + 74), radius=6, fill=CARD, outline=CYAN if is_active else STROKE, width=2 if is_active else 1)
        draw.text((30, py + 8), title, fill=TEXT if is_active else MUTED, font=font(10, True))
        draw.text((410, py + 8), tc, fill=CYAN if is_active else MUTED, font=font(8, True))
        draw.text((30, py + 26), f"Intention : {note}", fill=MUTED, font=font(8))
        
        # Action bridge button to edit text in Texte
        draw.rounded_rectangle((30, py + 44, 210, py + 66), radius=3, fill="#1E232F", outline=STROKE)
        draw.text((38, py + 49), "✍ Éditer le titre dans Texte", fill="#93C5FD", font=font(8))

        draw.rounded_rectangle((220, py + 44, 380, py + 66), radius=3, fill="#1B2B28", outline=EMERALD)
        draw.text((228, py + 49), "✓ 2 visuels B-roll trouvés", fill="#6EE7B7", font=font(8))
        py += 84

    out_path = MOCKUP_DIR / "03-visuels-du-script-sync.png"
    img.save(out_path)
    print(f"Saved: {out_path}")


def main() -> None:
    MOCKUP_DIR.mkdir(parents=True, exist_ok=True)
    render_texte_mockup()
    render_audio_mockup()
    render_script_visuals_sync_mockup()


if __name__ == "__main__":
    main()
