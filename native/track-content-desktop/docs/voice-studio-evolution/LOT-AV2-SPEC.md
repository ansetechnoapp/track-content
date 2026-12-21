# LOT-AV2-SPEC — Refonte Visuelle & Ergonomique de `Studio → Audio` (UI v2 + Waveforms Rapides + `V1 · Frames`)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-19  
**Plan parent :** `native/track-content-desktop/docs/voice-studio-evolution/MASTER-PLAN.md`  
**Rapport obligatoire :** `native/track-content-desktop/docs/voice-studio-evolution/LOT-AV2-REPORT.md`

---

## 0. Règles Non Négociables

1. **Ne modifier AUCUN des fichiers protégés :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `scripts/bridge-watch.ps1`, `studio.svelte.ts`, `state.svelte.ts`.
2. **100 % `tokens.css` (Thème Clair + Thème Sombre) :** zéro couleur hexadécimale ou `rgba(255,255,255,...)` en dur qui détruit le contraste en thème clair.
3. **Budget modularité UI v2 :** chaque fichier `.svelte` / `.ts` modifié doit rester strictement `< 45 Ko` (`AudioTimeline.svelte` est à 40,1 Ko : ne pas dépasser `44 Ko` ; extraire le parseur WAV rapide dans `src/components/studio/timeline/timelineMediaVisuals.ts` ou un nouveau helper `src/components/studio/audio/audioWaveformFast.ts` < 6 Ko).
4. **0 `<form>` HTML natif**, **0 erreur et 0 warning `pnpm check`**, **`pnpm build` propre**.

---

## 1. Correctifs Chirurgicaux Panneau Gauche (`AudioLeftPanel`, `AudioVoiceGeneratorTab`, `AudioSourcesTab`, `AudioCuesTab`, `TabSkills`)

### 1.1 `AudioLeftPanel.svelte` — Fix étirement vertical de la barre d'onglets
- Ajouter `flex: 0 0 auto;` (et `align-items: center;`) sur `.aa-tabbar` afin que la barre d'onglets (`Sources | Audacity | Repères | Skills | Bibliothèque | Voix`) conserve toujours une hauteur compacte (~34 px) même lorsque l'onglet actif (`Sources`, `Skills`, `Repères`) contient peu de lignes.

### 1.2 `AudioVoiceGeneratorTab.svelte` + `voiceStudioTypes.ts` + `voiceStudio.svelte.ts` — Ergonomie Voix Humaine v3
1. **Pied d'action fixe (bouton `Générer` toujours visible sans scroller) :**
   - Structurer `.vg-root` en flex vertical `height: 100%; min-height: 0;` avec une zone scrollable `.vg-scroll` (`flex: 1 1 auto; overflow: auto;`) pour les réglages + texte + chutier, et une barre d'action collée en bas `.vg-footer` (`flex: 0 0 auto; position: sticky; bottom: 0; background: var(--bg-panel); border-top: 1px solid var(--separator);`) contenant les compteurs compacts et le bouton principal `.vg-primary`.
2. **En-tête moteurs & étapes propre sans ligne orpheline :**
   - Regrouper les 2 boutons moteurs (`Edge TTS` | `Gemini 3.8`) en grille 2 colonnes compacte, avec une 2ᵉ ligne fine pour le quota (`0 req · 0 €`) + bouton `Studio Voix (2 000+ & Créer)`.
   - Mettre les 3 boutons d'étape sur **une seule ligne** (`display: grid; grid-template-columns: repeat(3, minmax(0, 1fr));`) avec libellés concis : `1 · Audition`, `2 · Complet`, `3 · Segment` (avec `title` détaillé).
3. **Intégration AV1 (Style vide par défaut + Mastering Studio + Audit Oral) :**
   - Initialiser `stylePrompt = $state('')` (mode **Naturel pur** recommandé par Google) et placeholder `"Vide = naturel pur (recommandé) · ou 3–6 mots en anglais"`.
   - Retirer `'/IPA/'` de `EXPRESSIVE_TAGS` ; proposer `['<short pause>', '<long pause>', '<breath>', '<sigh>', '<chuckle>', '<gasp>']`.
   - Ajouter `let masteringProfile = $state<'documentary_warm' | 'podcast_close' | 'clean_broadcast' | 'raw'>('documentary_warm');` et le transmettre à `voiceStudio.generateBatch(...)` (et mettre à jour `voiceStudioTypes.ts` + `voiceStudio.svelte.ts`).
   - Afficher le sélecteur compact **Mastering Studio** (`Documentaire Chaud` | `Podcast Proche` | `Neutre` | `Brut`) dans les réglages.
   - Si `serverPlan?.oralAudit` est présent, afficher une pastille discrète d'oralité (`Oralité {score}/100`) et, uniquement si `oralAudit.warnings.length > 0`, un encart compact listant les avertissements actionnables (phrases longues, risque de dérive style).
   - Passer `style: provider === 'gemini' ? stylePrompt : undefined` dans l'appel `planGeneration(...)` pour que l'audit d'oralité évalue aussi le style en direct.

### 1.3 `AudioSourcesTab.svelte` — Format `mm:ss`, Repli `Rendus · 0` & Import Direct
1. Remplacer l'affichage brut `{formatSeconds(clip.duration_us, 1)}s` (`504.2s`) par un format `mm:ss` lisible (`08:24`, helper local `formatDurationClock(us)`).
2. Replier `Rendus de production` par défaut lorsque `audio.projectResults.length === 0` (ou ne montrer la zone vide que si l'utilisateur déplie manuellement la section).
3. Ajouter un bouton compact `+ Importer` dans la barre de recherche/tri permettant d'ouvrir le sélecteur de fichier audio (`studio.importMediaFile('audio')` ou ouverture directe de la bibliothèque/import existant dans `studio` — vérifier la méthode exacte présente dans `studio.svelte.ts` / `TabMedia.svelte` sans modifier `studio.svelte.ts`).

### 1.4 `AudioPausesSection.svelte` & `AudioCuesTab.svelte`
- `AudioPausesSection.svelte` : remplacer le texte technique ``Sélectionne un clip audio puis lance l’analyse (`studio.silence.analyze`).`` par un texte utilisateur propre : `Sélectionne un clip audio sur la timeline pour détecter et raccourcir les silences longs.`
- `AudioCuesTab.svelte` : dans l'état vide (`0 passage(s)`), ajouter un bouton `Ouvrir l’atelier Texte →` qui appelle `app.openStudioView('text_audio_workshop')`.

### 1.5 `TabSkills.svelte` — Grille Responsive Lisible
- Modifier les seuils de `ResizeObserver` dans `TabSkills.svelte` :
  - `if (width >= 560) colCount = 3;`
  - `else if (width >= 330) colCount = 2;`
  - `else colCount = 1;`
- Garantit des cartes confortables (>= 160 px de large) au lieu de 3 colonnes écrasées dans le panneau Audio gauche.

---

## 2. Correctifs Panneau Droit (`AudioMixerConsole.svelte` & `AudioInspector.svelte`)

### 2.1 `AudioMixerConsole.svelte` — Alignement Strict 4 Bus, Échelle dB & Contraste Thème Clair/Sombre
1. **Alignement vertical identique des 4 tranches (`Voix`, `Musique`, `Effets`, `Master`) :**
   - Passer `.mc-strips` en `display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 6px;` pour la rangée de tranches (et placer `.measures` en dessous en pleine largeur, proprement séparée).
   - Donner à chaque `.strip` une structure rigoureusement alignée :
     - En-tête fixe (`.strip-label` + `.strip-db` affichant l'unité `dB`, ex. `+0.0 dB`).
     - `.fader-zone` de **hauteur fixe identique** (`height: 112px;`) sur les 4 tranches, contenant :
       - micro-repères dB discrets (`+6`, `0`, `-12`, `-36`),
       - VU-mètre vertical,
       - fader vertical.
     - Zone `.strip-flags` de hauteur fixe (`height: 20px;`) pour `M` / `S` (ou spacer de même hauteur sur `Master`).
     - Zone `.strip-foot` de hauteur fixe (`height: 22px;`) pour le bouton `Duck` compact sur 1 seule ligne (`Duck` / `Duck ON` avec `title="S'efface sous la voix — clic droit pour le palier"`) sur `Musique` & `Effets`, et vide réservé sur `Voix` & `Master`.
2. **100 % `tokens.css` (contraste thème clair + sombre) :**
   - Remplacer tous les `rgba(255, 255, 255, ...)`, `#0f1418`, `#1b2026`, `#fff`, `rgba(0, 0, 0, 0.45)` par `var(--border)`, `var(--bg-surface)`, `var(--bg-panel)`, `var(--text-primary)`, `var(--text-secondary)`, `var(--accent-fg)`, `var(--bg-surface-hover)`.
3. **Lisibilité Phase :**
   - Ajouter les repères `-1`, `0`, `+1` aux extrémités/centre de la barre `Phase`.

### 2.2 `AudioInspector.svelte` — Ergonomie & Bouton Retouche Segment
- Déplier `mix` par défaut quand un clip est sélectionné, et activer le bouton `Régénérer…` sur les prises candidates en basculant vers l'onglet gauche `Voix` en mode `segment` (`audio.setLeftTab('voice')`) au lieu d'un bouton grisé mort.

---

## 3. Correctifs Lecteur Central (`PreviewHeaderBar.svelte`, `studio-preview.css`, `StudioAudioView.svelte`)

1. **`PreviewHeaderBar.svelte` & `studio-preview.css` :**
   - Donner à `.stage-head-group:first-child` `min-width: 0; flex: 1 1 auto;` et à `.stage-title` `min-width: 0; max-width: 200px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex-shrink: 1;` afin que les titres longs (ex. `Lecteur · EP01 — ASML : Le monopole invisible de l'IA`) s'ellipsent proprement **sans jamais couper** `16:9 ▾`, `Instant t → Design`, `Entier ▾` ni `Zoom auto` à droite.
   - En mode compact (`StudioAudioView.svelte`), renommer l'onglet `'Sources & Skills'` en `'Voix & Sources'` pour ne plus masquer l'accès à l'onglet `Voix`.

---

## 4. Correctifs Timeline Audio (`AudioTimeline.svelte` + `audioWaveformFast.ts`)

### 4.1 Formes d'Onde Garanti-Visibles sur Longs Fichiers WAV (`audioWaveformFast.ts` < 6 Ko)
Cause racine prouvée : sur un master WAV PCM de 8–12 minutes (~50 Mo), `AudioContext.decodeAudioData()` dans WebView2 échoue ou sature la mémoire et laisse la barre totalement plate.
- Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/audioWaveformFast.ts` :
  - Inspecte les 44+ premiers octets du `ArrayBuffer` (en-tête RIFF/WAVE PCM 16-bit ou 32-bit float, recherche réelle du chunk `fmt ` et `data`).
  - Si c'est un WAV PCM standard : échantillonne directement les pics en **O(bins)** sur `DataView` / `Int16Array` (lecture de 240–320 bins en **< 15 ms** avec **zéro `AudioContext.decodeAudioData()`** et zéro pic RAM !).
  - Pour les autres codecs (MP3/OGG/M4A) : conserve le repli `AudioContext.decodeAudioData` (borné à `< 30 Mo` pour protéger la RAM).
- Brancher `extractFastWaveformPeaks(arrayBuffer, WAVEFORM_BINS)` dans `AudioTimeline.svelte::loadWaveformForPath`, augmenter `WAVEFORM_BINS` à `320` et afficher la forme d'onde dans `.clip` avec un contraste net en thème clair comme sombre (même sur les clips longs).
- Formater la durée dans `.clip-gain` en `mm:ss` (`08:24`).

### 4.2 Réparation de la Piste `V1 · Frames` (`AudioTimeline.svelte`)
Cause racine prouvée : `.ref-row` n'itérait que `audio.composition?.video_clips`, ignorant totalement `audio.composition?.image_clips` (qui représentent la majorité des visuels documentaires sur EP01 !).
- Fusionner `video_clips` et `image_clips` dans un dérivé `refVisualClips` trié par `start_us`.
- Afficher chaque bloc visuel sur la piste `V1 · Frames` avec :
  - vignette image réelle (`background-image: url(...)` via `bridge.mediaUrl(asset.path)`) pour les `image_clips` (et miniature / teinte propre + nom d'asset en `title` pour les `video_clips`),
  - clic pour positionner la tête de lecture au début du plan visuel correspondant.

### 4.3 Contraste Barre d'Outils Timeline & Zoom Initial
- Améliorer le contraste des boutons d'outils de la barre d'outils timeline en thème clair (`var(--text-secondary)` au repos, `var(--text-primary)` au survol, `var(--accent)` actif).

---

## 5. Validation Finale Combinée (AV1 + AV2)

Exécuter séquentiellement toutes les portes (sur les 8 cœurs logiques, sans contourner aucune vérification) :
1. Vérifier les tailles exactes de tous les fichiers créés/modifiés (0 Rust > 200 Ko, 0 UI v2 > 45 Ko).
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error, 0 warning**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **EXIT 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **0 warning**.
5. Suites `cargo test` ciblées (`--test-threads=1`) : `voice_studio`, `audio_skills`, `niche_forge`, `parity_contract_tests`, `agent_registry`, `no_unprotected_commands` (7/7 PASS).
6. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests` → **PASS (FAIL: 0, WARN: 0)**.
7. Recompiler le binaire debug : `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` → **EXIT 0**.
8. Smoke tests CLI avec le binaire fraîchement compilé :
   - `editing-studio skills show audio human_voice_direction` → EXIT 0
   - `editing-studio audio voice plan` (avec un court JSON de test dans `$env:TEMP` supprimé ensuite) → retourne `oralAudit` avec `score` et `warnings`
   - `agent schema voice-studio-batch-generate-request.v1` → contient `masteringProfile`
9. Rédiger les rapports courts `LOT-AV1-REPORT.md` et `LOT-AV2-REPORT.md` sous `native/track-content-desktop/docs/voice-studio-evolution/`.
