# LOT-UX6-4-SPEC — Finitions Visuelles Studio (`Audio`, `Texte`, `Visuels`)

- **Plan parent :** `native/track-content-desktop/docs/studio-polish-ux6/MASTER-PLAN.md`
- **Mode d'exécution :** **100 % CODE-ONLY — NE LANCE NI `cargo`, NI `pnpm`, NI `Invoke-MaintenanceGate.ps1` ici.** Une fois le Lot 4 écrit, exécute l'unique passe finale dans `FINAL-VERIFICATION-CHECKLIST.md`.

---

## 0. Problèmes constatés sur la vidéo à régler dans ce lot

1. **En-tête & transport du lecteur tronqués en 3 colonnes (`Audio` & `Visuels`) :** `PreviewHeaderBar` est coupé à gauche et à droite (`Zoom auto`, `IC/Design`, `Quitter l'aperç`), et la barre de transport perd la durée totale (`/ 08:24.21`) et le contrôle volume.
2. **Cassure responsive dans `Audio → Voix` :** réduire le panneau gauche écrase et fait chevaucher les cartes moteurs (`Edge TTS`, `Google Gemini 3.8`, `Studio Voix`).
3. **Onglet `Bibliothèque` incohérent dans `Audio` :** cliquer cet onglet à gauche ouvre un tiroir flottant à droite tout en laissant `Skills` ouvert à gauche.
4. **Infos brutes et coquilles dans `Audio` :** mention confuse `-5 gratuit / mois`, libellé `Google Gemini 3.8` bruité, durées en secondes brutes (`507.2s` au lieu de `08:27`), prises vocales affichées à `0:00 / 0:00`, et section `Rendus de production · 0` toujours affichée en tête même vide.
5. **Panneau mort `Système créatif` dans `Texte` :** occupe ~31 % de l'écran avec un message technique (`non exposée par le bridge Desktop`), 4 boîtes vides et des vestiges `HyperFrames` / `pixi_webcodecs`.

---

## 1. Inventaire exact des fichiers

1. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` & `src/styles/studio-preview.css`
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte`
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioLeftPanel.svelte`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioVoiceGeneratorTab.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioSourcesTab.svelte`
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/VoiceTakeBinPanel.svelte`
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextCreativeSystemSection.svelte`
8. `native/track-content-desktop/src/ui_bridge/studio_text_audio.rs` *(retirer la chaîne technique morte `proposalsNotice` et filtrer les labels obsolètes HyperFrames/PixiJS si exposés)*

*(NE PAS modifier les fichiers protégés ni dépasser 45 Ko sur aucun composant UI v2.)*

---

## 2. Spécification Détaillée

### 2.1 `PreviewHeaderBar.svelte` & `PreviewTransportBar.svelte` — Zéro troncature jusqu'à 260 px
- Dans `PreviewHeaderBar.svelte` (qui dispose déjà de `effectiveBarWidth` via `ResizeObserver`) :
  - Définir 2 paliers clairs :
    - `isNarrowBar = $derived(!expandedMode && effectiveBarWidth < 620);`
    - `isCompactBar = $derived(!expandedMode && effectiveBarWidth < 460);`
  - **En mode `isNarrowBar` (< 620 px) :**
    - Masquer `.stage-title` (déjà évident par le contexte) et `showResolutionBadge`.
    - Compacter `Instant t → Design` en `Design` et `◎ Suivre l'agent` en bouton icône compact `◎` (avec tooltip complet).
  - **En mode `isCompactBar` (< 460 px) :**
    - Garder en ligne uniquement les essentiels : `[16:9 ▾]`, `[Entier ▾]`, `[Zoom ▾]`, un bouton overflow **`⋯`** ouvrant un popover propre contenant (`Design (Instant t)`, `Suivre l'agent`, `Qualité`, `Capture`), et le bouton icône **`⤢`** (`Agrandir` / `Quitter`).
    - Ajouter `overflow: visible; flex-wrap: nowrap; min-width: 0;` propre dans `studio-preview.css` pour garantir **0 texte rogné** (`Quitter l'aperç` ne doit plus jamais être coupé).
- Dans `PreviewTransportBar.svelte` & `studio-preview.css` :
  - Garantir que le timecode courant, la durée totale (`/ 08:24.21` en format compact `MM:SS` sous 420 px) et le bouton volume/mute restent visibles dans les 3 colonnes d'`Audio` et `Visuels` en repliant d'abord les boutons secondaires (`skipStart`, `stepBack`, `stepForward`, `loop`).

### 2.2 `AudioLeftPanel.svelte` — Sortir `Bibliothèque` des onglets gauches
- Retirer `{ id: 'library', ... }` du tableau `TABS` (il ne reste que 5 vrais onglets : `Sources`, `Audacity`, `Repères`, `Skills`, `Voix`).
- À droite de `.aa-tabbar` (`margin-left: auto`), ajouter un bouton d'action distinct avec icône (`<Icon name="folder" size={13} />` ou `layers`), `class="studio-tab aa-lib-btn"`, `class:active={studio.libraryDrawerOpen}`, `title="Ouvrir la bibliothèque média du projet (tiroir droit)"` qui bascule uniquement `studio.libraryDrawerOpen = !studio.libraryDrawerOpen` sans perturber l'onglet actif à gauche.

### 2.3 `AudioVoiceGeneratorTab.svelte` — Contrôle segmenté 1 ligne & Nettoyage quota
- Remplacer `.vg-engine-grid` (les 2 grosses cartes qui se chevauchent au rétrécissement) par un **contrôle segmenté 1 ligne** (`display: grid; grid-template-columns: 1fr 1fr; gap: 4px;`) :
  - `Edge TTS` (pastille verte `edgeAvailable`) | `Gemini TTS` (pastille verte `geminiKeyConfigured`) — libellés courts qui tiennent sur 1 ligne même à **260 px de large**.
- Sur la ligne secondaire `.vg-engine-meta` (`display: flex; justify-content: space-between; align-items: center; gap: 6px; flex-wrap: wrap;`) :
  - Quota clair et jamais négatif : `Math.max(0, ...)` — supprimer toute occurrence produisant `-5 gratuit / mois` (dans `AudioVoiceGeneratorTab.svelte` ou `VoiceTakeBinPanel.svelte` ou `voiceStudio.svelte.ts`) et remplacer par `Gratuit illimité` (Edge) ou `{dailyGeminiRequests} req aujourd'hui · 0 €` (Gemini).
  - Bouton compact `Studio Voix` ouvrant `voiceStudio.labOpen = true`.
- **Modèles Gemini :** conserver intacts les `value="gemini-3.8-flash-tts"` et `value="gemini-3.8-flash-lite-tts"` attendus par le backend Rust, mais afficher des libellés utilisateur propres (`Gemini Flash (Recommandé)` / `Gemini Flash-Lite (Rapide)`).
- Vérifier que le pied contenant le bouton primaire `Générer … voix` reste ancré visible en bas de `.vg-root` sans scroller.

### 2.4 `AudioSourcesTab.svelte` & `VoiceTakeBinPanel.svelte` — Durées `MM:SS` & Propreté
- **Toutes les durées en `MM:SS` :**
  - Dans `AudioSourcesTab.svelte`, remplacer `{result.audio.durationSeconds.toFixed(1)}s` par `formatDurationClock(result.audio.durationSeconds * 1_000_000)`.
  - Vérifier tous les autres composants `components/studio/audio/*.svelte` pour remplacer tout affichage brut `{sec}s` > 60s (comme `507.2s`) par `MM:SS` (`08:27`).
- **Masquer `Rendus de production · 0` quand vide :**
  - Dans `AudioSourcesTab.svelte`, n'afficher la section `.src-results` en haut que lorsque `audio.projectResults.length > 0 || Boolean(audio.state?.projectResultsError)`. Quand elle est vide, afficher un discret bouton icône `Actualiser les rendus` à côté de `+ Importer` (zéro bloc vide prenant de la place en haut de la liste).
- **Fin du `0:00 / 0:00` dans `VoiceTakeBinPanel.svelte` :**
  - Passer les `<audio>` de prises à `preload="metadata"` et afficher immédiatement la durée stockée du session/take (`durationSeconds` / `durationMs` formatée en `MM:SS`) avant même que l'utilisateur ne clique Lecture.

### 2.5 `TextCreativeSystemSection.svelte` & `studio_text_audio.rs` — Vrai Inspecteur de Passage (fin du panneau mort)
- Dans `src/ui_bridge/studio_text_audio.rs` :
  - Ne plus renvoyer de `proposalsNotice` technique (`"non exposée par le pont UI v2"`) : mettre `Value::Null`.
  - Filtrer ou renommer proprement tout libellé d'engine mentionnant encore `HyperFrames` / `pixi_webcodecs` vers des noms utilisateur propres (`Moteur natif Studio`).
- Dans `TextCreativeSystemSection.svelte` :
  - **Supprimer** le bouton mort `Rafraîchir les propositions`, le badge `Partitions non raccordées`, le bloc `proposalsNotice`, les 4 accordéons vides (`Piloté par la partition créative active du pack`) et la section obsolète `Motion design et composants HyperFrames`.
  - **Construire en tête un vrai « Inspecteur de Passage » (100 % utile & réactif au curseur) :**
    1. Lit `activePassage = textAudio.selectedPassage ?? textAudio.passages.find((p) => studio.playheadUs >= p.start_us && studio.playheadUs < p.end_us) ?? textAudio.passages[0] ?? null`.
    2. Si `activePassage` existe :
       - En-tête : plage `MM:SS – MM:SS` + durée exacte (`4.2 s`) + badge état de revue.
       - Métriques vocales calculées en direct : nombre de mots + débit estimé en **`mots/min`** avec pastille couleur sémantique (`Lent < 115`, `Idéal 115–175`, `Rapide > 175` via `var(--success)` / `var(--warning)`).
       - **Visuels liés sur cet intervalle :** filtre les `image_clips` / `video_clips` de `studio.activeComp` qui chevauchent `[activePassage.start_us, activePassage.end_us]` et affiche leurs vignettes + noms, avec bouton 1-clic **`Illustrer dans Visuels →`** (`studio.seek(activePassage.start_us); app.openStudioView('script_visuals')`) et **`Caler un son →`** (`studio.seek(activePassage.start_us); app.openStudioView('audio_workshop')`).
    3. Si aucun passage : message concis actionnable (`Écris ou synchronise le script pour inspecter chaque passage.`).
  - Garder en bas, dans un seul `<details class="cs-sub">` proprement replié par défaut (`Direction & Pack créatif`), les vrais champs éditables déjà raccordés (`Intention`, `Contraintes`, `Pack créatif`, `Profil d'aperçu`).

---

## 3. Suite immédiate
Une fois le Lot 4 entièrement écrit, passe immédiatement à la **seule passe de compilation, tests et Porte Qualité** définie dans `native/track-content-desktop/docs/studio-polish-ux6/FINAL-VERIFICATION-CHECKLIST.md`.
