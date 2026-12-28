# LOT-3-SPEC — Plans Enrichis (1..N Vignettes), Aperçu Composite A-Roll / B-Roll, Verrou Carte de Travail & Planches-Contacts Agent

- **Plan parent :** `backend/desktop/docs/storyboard-evolution/MASTER-PLAN.md`
- **Objectif :** Permettre 1 à N vignettes par plan (sans plafond à 12), représenter les A-roll et B-roll vidéo en images fixes compositées avec leurs modifications visuelles prévues, empêcher définitivement toute « carte de travail » d'atteindre la timeline, et donner aux agents des planches-contacts PNG paginées 4×3 pour leur auto-audit multimodal.

## 1. Vignettes 1..N Sans Plafond 12 & Aperçu Composite A-Roll / B-Roll (`storyboard/mod.rs` & `sheet.rs` — livrés)
- Chaque `StoryboardPlan` porte :
  - `keyframes: Vec<StoryboardKeyframeSpec>` (de 1 à N entrées sans plafond à 12 : chaque vignette possède `index`, `time_offset_ms`, `label`, `caption`, `image_path`, `source_kind`: `still | video_frame | live_scene_still | intention_card`, `overlay_note`).
  - `video_overlay: Option<StoryboardVideoOverlaySpec>` pour tout plan A-roll / B-roll vidéo :
    - `source_role`: `a_roll | b_roll`
    - `crop_or_zoom`: ex. `"punch_in 1.18x"`, `"split_screen_ab"`, `"reframe_9x16"`
    - `overlay_text`: titre / punchline / sous-titre clé posé sur la vidéo
    - `overlay_graphic`: badge / KPI / callout / schéma incrusté
    - `world_or_grade`: ambiance ou étalonnage prévu
    - `subject_mask_effect`: ex. `"text_behind_subject"`
- **Rendu statique composite (`sheet.rs`) :**
  - Si un fichier vidéo A-roll/B-roll existe sur disque → extraction d'une frame nette à l'instant cible via `crate::system_command::background_command(&ffmpeg)` (zéro `Command::new`, zéro Edge headless) puis **incrustation visuelle directe** sur l'image (cadre de zoom/recadrage en pointillés nets, bandeau texte/punchline simulé, puces des modifications visuelles prévues : `[A-ROLL · Punch-in 1.18x · Texte derrière sujet]`).
  - Si aucun média n'est encore sourcé → **carte d'intention dessinée nativement par Rust** (`preview_text::rasterize_text`) affichant titre du plan, matière, foyer d'attention, extrait voix et modifications visuelles prévues.
  - Mise en cache disque déterministe par SHA-256 dans `<project_dir>/cache/storyboard/` (0 recalcul si inchangé).

## 2. Garde-fous Déterministes (`storyboard/check.rs` — livré)
- `VOICE_UNCOVERED` / `TIMING_OVERLAP` : bloque la porte A si la voix n'est pas couverte sans trou ni chevauchement.
- `INTENTION_INCOMPLETE` : bloque la porte A si intention, foyer ou matière manquent.
- `FORMAT_REPETITION` : signale 3+ plans consécutifs du même format / matière.
- `MISSING_LICENSE` : bloque le transfert si un média externe n'a pas `rights_declared`.
- `WORKING_CARD_BLOCKED` : bloque tout transfert vers la timeline (`script_visuals_transfer.rs`) ou livraison si un candidat/plan porte `is_working_card == true`.
- `HUMAN_APPROVAL_REQUIRED` : bloque `require-approved` **uniquement** si `pause_after_storyboard == true` et que des plans de l'acte visé n'ont pas de verdict humain valide sur leur empreinte courante.

## 3. Planches-Contacts Paginées Agent (`editing-studio storyboard render-sheet`)
- Génère des grilles PNG **4×3 (12 plans par page, 1920 px de large)** paginées automatiquement sur tout l'épisode ou sur un acte précis (`--act <id>`), avec en-tête de tuile `#01 · 00:00–00:04 · [format/médium] · statut` et résumé des modifications A-roll/B-roll.
- Retourne le manifeste JSON compact + chemins des PNG afin que l'agent exécute son auto-audit multimodal avant de continuer ou d'appeler l'humain.
