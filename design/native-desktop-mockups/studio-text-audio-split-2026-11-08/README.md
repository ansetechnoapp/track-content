# Fiche de conception : Séparation « Texte » / « Audio » et Unification Script avec « Visuels du script »

Date : 8 novembre 2026  
Statut : Implémenté, validé par tests unitaires et captures post-build natives 1920 × 1028.

## 1. Contexte et friction initiale

Dans le Studio de montage, l'atelier `Texte & audio` regroupait à la fois l'édition du texte, le motion design typographique, et la gestion du son (mixage voix, musique, SFX, ducking, ancrages). Cette surcharge entraînait :
- Une timeline tassée sur 7 rangées étroites (`row_height: 28 px`) difficilement manipulables.
- Un inspecteur surchargé mélangeant des réglages de typographie/mouvement et des réglages sonores.
- Une redondance avec `Visuels du script`, où l'utilisateur devait réimporter une copie figée du montage pour retrouver les mêmes passages et la même voix off.

## 2. Décisions de conception

1. **Séparation nette dans les onglets du Studio** :
   - `Montage vidéo` | `Timeline` | `Texte` | `Audio` | `Visuels du script`
   - Les deux vues partagent le même lecteur central WebView2/CEF avec prévisualisation active.
2. **Atelier « Texte » (`EditingStudioView::TextAudioWorkshop`)** :
   - Inspecteur épuré : `Système créatif`, `Compréhension`, `Texte & mouvement`, `Revue` (suppression de l'accordéon `Son`).
   - Timeline aérée à 5 pistes : `Passages · manuel`, `Texte · narration`, `Sous-titres`, `Texte graphique`, et `Voix (repère)` pour caler le texte sur la diction vocale.
   - Pont direct : boutons `🖼 Illustrer ce passage` (ouvre `Visuels du script` sur ce passage) et `🔊 Caler un SFX` (ouvre `Audio`).
3. **Nouvel atelier « Audio » (`EditingStudioView::AudioWorkshop`)** :
   - Panneau gauche : `SOURCES AUDIO` (+ filtre Tout/Voix/Musique/SFX, bouton `+ Importer un audio…`, liste des clips) et onglet `Repères du script` pour naviguer par passage.
   - Inspecteur droit : `Mixage & Dynamique` (Gain master, Fondu in/out, Ducking automatique sous la voix), `Ancrage temporel & Script` (`AudioAnchor::Passage` / `Token`), et `Détection des pauses & silences`.
   - Timeline haute à 4 pistes : `Passages · repère`, `Voix`, `Musique`, `Effets sonores`.
4. **Socle Script & Passages unifié avec `Visuels du script`** :
   - Auto-hydratation et synchronisation directe des `TextPassage` $\leftrightarrow$ `ScriptVisualPassage` (texte, `start_us`, `end_us`, `intent`, `word_cues`) et de la voix de référence sans bloquer l'utilisateur sur l'écran d'import manuel.
   - Préservation stricte des décisions visuelles B-roll (`ScriptVisualDecision`) lors des réalignements.

## 3. Inventaire des maquettes déterministes

- [`baseline/live-text-audio-1920x1028.png`](baseline/live-text-audio-1920x1028.png) : capture de référence de l'ancien atelier `Texte & audio`.
- [`mockup/01-texte-workbench.png`](mockup/01-texte-workbench.png) : vue de l'atelier `Texte` à 5 pistes avec ponts de passage.
- [`mockup/02-audio-workbench.png`](mockup/02-audio-workbench.png) : vue de l'atelier `Audio` dédié (mixage, ancrage, pauses, timeline 4 pistes).
- [`mockup/03-visuels-du-script-sync.png`](mockup/03-visuels-du-script-sync.png) : vue `Visuels du script` montrant le bandeau de synchronisation active avec l'atelier `Texte` et les raccourcis d'édition.

## 4. Preuves post-build natives (1920 × 1028)

Les captures natives ont été générées via `--gui-snapshot` sur le binaire `track-content-desktop.exe` compilé avec `--features gui-diagnostics` dans un profil isolé :
- [`postbuild/editing-studio-texte-1920x1028.png`](postbuild/editing-studio-texte-1920x1028.png) : capture native réelle de l'atelier `Texte` confirmant les 5 rangées de timeline, l'Inspecteur épuré sans section son, et les boutons de pont contextuel `🖼 Illustrer ce passage` et `🔊 Caler un son / SFX`.
- [`postbuild/editing-studio-audio-1920x1028.png`](postbuild/editing-studio-audio-1920x1028.png) : capture native réelle de l'atelier `Audio` confirmant les sources audio filtrables, le mixage multipoints, l'ancrage temporel, les pauses et la timeline 4 rangées hautes.
- [`postbuild/editing-studio-script-visuals-1920x1028.png`](postbuild/editing-studio-script-visuals-1920x1028.png) : capture native réelle confirmant la présence du bandeau `✓ Synchronisé avec l'atelier Texte` et le lien croisé d'édition.

## 5. Tests automatisés validés
- `editing_studio::script_visuals::tests::test_sync_script_visual_document_with_composition_and_preserve_decisions` : validation de la synchronisation automatique des passages, timecodes, word cues et de la préservation stricte des décisions B-roll existantes.
- `app::panel_resize::tests::*` : validation des contraintes ergonomiques des 3 colonnes et préservation de l'aperçu sous tous les viewports.

