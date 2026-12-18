# LOT-UP123-COMBINED-SPEC — Finition UI/UX Pro du Studio (Vagues UP1 + UP2 + UP3)

Date : 2026-12-18  
Plan directeur : [MASTER-PLAN.md](MASTER-PLAN.md)  
Mode d'exécution : **3 Vagues Code-Only (0 `cargo` / 0 `pnpm` intermédiaire) → 1 Passe de Vérification Unique**

---

## 0. Garde-Fous Non Négociables (À vérifier avant et après)

1. **Zéro modification sur les 11 fichiers protégés :**
   `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
2. **Budgets de modularité stricts :**
   - 0 fichier `.rs` > `204 800` octets (200 Ko)
   - 0 fichier UI v2 (`.svelte`, `.ts`, `.css`) > `46 080` octets (45 Ko) — attention particulière à `TabMedia.svelte` (30,2 Ko → doit rester `< 36 Ko`), `shell.css` (37,5 Ko → doit rester `< 41 Ko`), `studio-timeline.css` (25,0 Ko → doit rester `< 30 Ko`).
3. **Design System 100 % `tokens.css` :**
   - Toute nouvelle couleur sémantique (notamment les accents de famille de piste `--track-visual`, `--track-text`, `--track-audio`, `--track-template`) est déclarée dans `tokens.css` pour `[data-theme="dark"]` **et** `[data-theme="light"]`.
   - **Zéro** nouvelle couleur hexadécimale (`#...`) ou `rgba(...)` codée en dur dans les composants `.svelte` modifiés. Utiliser uniquement `var(--...)` et `color-mix(in srgb, var(--...) X%, transparent)`.
4. **Rétrocompatibilité totale des contrats JSON/RPC/CLI :**
   - Aucune signature RPC ni schéma JSON v1 cassé ; les tests existants (`timeline_diff`, `parity_contract_tests`, `no_unprotected_commands`, etc.) doivent rester 100 % verts.
5. **Accessibilité Svelte 5 (`0 error, 0 warning` sur `svelte-check`) :**
   - Aucun nouvel avertissement a11y (`a11y_*`) ; privilégier `<button type="button">` pour toute action cliquable.

---

## VAGUE 1 (Code-Only) — Lot UP1 : Calme, Discrétion & Espace Utile (`Montage vidéo`)

*Rappel : ne lancer aucune commande `pnpm` ni `cargo` durant la Vague 1.*

### UP1.1 — Résolution des vrais noms d'assets dans `src/editing_studio/timeline_diff.rs`
- **Problème observé :** `collect_clip_snaps(comp)` écrit `c.asset_id.clone()` (UUID brut) dans `ClipSnap.label` pour les clips `video`, `image` et `audio`. L'utilisateur voit `22ef8624-1b19-4134-a478-9d25c42e88a2` au lieu du vrai nom de fichier.
- **Correction exacte dans `src/editing_studio/timeline_diff.rs` :**
  1. Dans `collect_clip_snaps(comp: &Composition)`, construire une table `asset_names: std::collections::HashMap<&str, &str>` à partir de `comp.assets` : pour chaque `asset`, si `!asset.name.trim().is_empty()`, associer `asset.asset_id.as_str() -> asset.name.trim()`, sinon extraire le nom de fichier (`Path::new(&asset.path).file_name()`), et à défaut `asset.asset_id.as_str()`.
  2. Utiliser un helper `resolve_asset_label(&asset_names, &c.asset_id)` pour `video_clips`, `image_clips` et `audio_clips`.
  3. Pour `text_clips`, conserver l'extrait tronqué proprement (`c.text.trim().chars().take(36).collect()`).
  4. Ajouter un test unitaire dans `mod tests` (`diff_resolves_human_asset_name_instead_of_uuid`) qui vérifie qu'un clip référençant un asset nommé `"1002-asml-wafer.png"` produit `entry.label == "1002-asml-wafer.png"`.

### UP1.2 — Bandeau Diff Agent non-destructif avec Stepper & Popover borné (`StudioAgentDiffBar.svelte`)
- **Problème observé :** cliquer `Détails` déroule 263 lignes dans le flux flex normal et expulse le lecteur et la timeline hors de l'écran.
- **Correction exacte dans `resources/ui-v2/src/components/studio/StudioAgentDiffBar.svelte` :**
  1. **Barre compacte calme (`min-height: 32px; padding: 4px 10px; position: relative; z-index: 30;`) :**
     - À gauche : pastille discrète `Agent` (`ownerLabel ?? 'Assistant'`) + compteurs sémantiques séparés (`+{added}`, `~{modified}`, `-{removed}`) colorés via `var(--success)`, `var(--accent)`, `var(--error)`.
     - Au centre : **Stepper de revue** (`‹`, `{activeIndex + 1} / {entries.length}`, `›`) :
       - Cliquer `‹` ou `›` met à jour `activeIndex` (bouclant proprement `0..entries.length-1`), appelle `studio.seek(entry.startUs)`, et sélectionne le clip (`studio.selectedClipId = entry.clipId` si `entry.changeKind !== 'removed'`).
       - Afficher un aperçu concis de l'élément courant (ex. `1002.png · 00:14.20`) sur largeur suffisante.
     - À droite : `Tout garder`, `Tout annuler`, et bouton `Détails ({entries.length})` (avec `aria-expanded={showDetails}`).
  2. **Popover flottant borné pour `Détails` (ZÉRO poussée du layout !) :**
     - Quand `showDetails` est vrai, afficher :
       - un `<button type="button" class="diff-backdrop" aria-label="Fermer les détails" onclick={() => (showDetails = false)}></button>` (`position: fixed; inset: 0; z-index: 44; background: transparent; border: 0;`),
       - un panneau flottant `.diff-popover` (`position: absolute; top: calc(100% + 4px); right: 10px; z-index: 45; width: min(560px, calc(100vw - 24px)); max-height: min(360px, 52vh); display: flex; flex-direction: column; background: var(--bg-panel); border: 1px solid var(--border-strong); border-radius: var(--radius-panel); box-shadow: var(--shadow-popup);`).
     - En-tête fixe du popover : filtres par type de changement (`Tous`, `Ajoutés`, `Modifiés`, `Supprimés`) + bouton fermer `×`.
     - Liste défilante interne (`.diff-list { overflow-y: auto; flex: 1; min-height: 0; }`) : chaque ligne montre une pastille colorée (`+` / `~` / `−`), le **nom humain** (`entry.label`), le **nom de piste** résolu depuis `studio.activeComp?.tracks.find(t => t.track_id === entry.trackId)?.name ?? entry.trackId`, le **timecode formaté** (`formatTimecode(entry.startUs, fps)`), et un bouton discret `Annuler`. Cliquer la ligne saute sur le clip (`studio.seek(entry.startUs)` + sélection) sans détruire la vue.
     - Fermer le popover sur `Escape` via `<svelte:window onkeydown={...} />`.
  3. **Règle CSS :** 100 % `tokens.css` (remplacer aussi tout fallback non conforme) et taille `< 9 000` octets.

### UP1.3 — Compacter `TabMedia.svelte` & Cartes Hover-Reveal propres
- **Problèmes observés :** en-tête de ~230 px ne laissant qu'1 rangée de cartes ; 4 sous-onglets sur 2 lignes + `+ Importer` rejeté à la ligne ; double rangée de filtres avec deux boutons bleus `Tous` ; checkbox blanche `☐` au-dessus de chaque carte ; badges superposés ; `00:00` affiché sur les images fixes.
- **Correction exacte dans `resources/ui-v2/src/components/studio/TabMedia.svelte` et `resources/ui-v2/src/styles/studio-layout.css` :**
  1. **En-tête compact sur 3 lignes max (~105 px au total) :**
     - **Ligne 1 (`.media-top-bar`) :** `flex-wrap: nowrap; gap: 4px;` avec 4 sous-onglets courts sur une seule ligne (`white-space: nowrap; padding: 0 7px; font-size: 11px;`) : `Projet ({compAssets.length})`, `Sous-proj.`, `IA`, `Banques` (avec `title` complet sur les formes courtes) + bouton `+ Importer` compact (`padding: 0 8px; height: 24px; white-space: nowrap;`) sur la **même ligne à droite**.
     - **Ligne 2 (`.media-filters-row`) :** recherche + sélecteur de tri + bascule Grille / Liste (inchangé, compact `26 px`).
     - **Ligne 3 unique (`.media-filter-bar`) :** fusionner `.type-pills` et `.usage-pills` en une seule rangée :
       - À gauche : `Tous ({typeCounts.all})`, `Vidéo ({typeCounts.video})`, `Images ({typeCounts.image})`, `Audio ({typeCounts.audio})`.
       - Séparateur discret + bouton-bascule unique à droite : **`Non utilisés ({usageFilterCounts.unused})`** (`class:active={usageFilter === 'unused'}`, clic bascule `usageFilter = usageFilter === 'unused' ? 'all' : 'unused'`, `title="Filtrer uniquement les médias non encore posés sur la timeline"`). Supprimer la seconde rangée `.usage-pills` et son second bouton `Tous` redondant !
  2. **Anatomie de carte Hover-Reveal (discrétion maximale) :**
     - Déplacer `<input type="checkbox" class="media-select-cb" ... />` **à l'intérieur de `.media-thumb`** (en haut à droite : `position: absolute; top: 5px; right: 5px; z-index: 4;`).
     - Dans `studio-layout.css` :
       - `.media-select-cb` : `opacity: 0; margin: 0; width: 15px; height: 15px; accent-color: var(--accent); cursor: pointer; transition: opacity 120ms ease;`.
       - Révéler `.media-select-cb` à `opacity: 1` lorsque : `.media-card:hover .media-select-cb`, `.media-card:focus-within .media-select-cb`, `.media-select-cb:checked`, ou `.media-grid.has-selection .media-select-cb` (ajouter `class:has-selection={selectedMediaIds.length > 0}` sur `.media-grid`).
       - `.media-insert-fab` : au repos `opacity: 0; transform: scale(0.92);`, révélé à `opacity: 1; transform: scale(1);` sur `.media-card:hover .media-insert-fab` et `.media-card:focus-within .media-insert-fab`.
       - `.media-badge-tl.added` : compacter le texte à `{count === 1 ? '✓' : '×' + count}` avec `title={count === 1 ? 'Utilisé 1 fois sur la timeline' : 'Utilisé ' + count + ' fois sur la timeline'}` pour ne plus manger le haut de la vignette.
       - **Correctif `00:00` sur images :** remplacer `{#if asset.duration_us > 0}` par `{#if asset.kind !== 'image' && asset.duration_us > 0}` (en vue grille ET en vue liste).

### UP1.4 — Dock créatif scrollable, Cache + `requestSeq`, Responsive `@container` & Bornes Lecteur
- **Problèmes observés :** 4 onglets cachés hors écran sans indicateur ; flash `Chargement du catalogue...` + bug de race condition `Effets` affichant `Filtres` ; `.cb-sidebar` fixe `112px` cassant le texte sur 3 lignes en panneau étroit ; badge chaîne non tronqué ; mode compact avec vieux onglets anglais ; lecteur central écrasable à `220 px`.
- **Corrections exactes :**
  1. **`resources/ui-v2/src/lib/studio/studioCatalog.svelte.ts` :**
     - Ajouter un compteur monotone `private requestSeq = 0` et un cache mémoire `private cache = new Map<string, CatalogSearchResponse>()` indexé par `${pid ?? ''}|${domain}|${query}|${selectedFilter}|${selectedCategory}|${aspectFilter}`.
     - Au début de `search(...)` : incrémenter `const seq = ++this.requestSeq;`. Si le cache contient déjà la clé, hydrater immédiatement `this.items`, `this.categories`, `this.nicheMatchCount`, `this.favoriteCount`, `this.channelName` et laisser `this.loading = false` (revalidation silencieuse en arrière-plan, **0 flash blanc**). Sinon `this.loading = true`.
     - À réception de `bridge.call(...)` : si `seq !== this.requestSeq`, **ignorer silencieusement** (zéro race condition !). Sinon mettre en cache et appliquer.
     - Dans `toggleFavorite(...)`, purger `this.cache.clear()` après succès pour garder les favoris synchronisés.
  2. **`resources/ui-v2/src/components/studio/StudioMontageView.svelte` & `resources/ui-v2/src/styles/studio-layout.css` :**
     - Envelopper `.studio-tabbar` dans `.studio-tabbar-wrap` (`position: relative; display: flex; align-items: stretch; flex-shrink: 0; background: var(--bg-surface); border-bottom: 1px solid var(--separator);`).
     - Mesurer `canScrollLeft` et `canScrollRight` sur l'élément `.studio-tabbar` (`onscroll` + `ResizeObserver` sur `tabbarEl`) :
       - Afficher un micro-bouton chevron `‹` (`class="studio-tab-scroll left"`) quand `canScrollLeft` est vrai, et `›` (`class="studio-tab-scroll right"`) quand `canScrollRight` est vrai, avec dégradé de bord vers `var(--bg-surface)`.
       - Cliquer `‹` / `›` fait défiler `tabbarEl.scrollBy({ left: ±140, behavior: 'smooth' })`.
       - Ajouter `onwheel` sur `.studio-tabbar` : si `Math.abs(e.deltaY) > Math.abs(e.deltaX)`, appeler `e.preventDefault(); tabbarEl.scrollLeft += e.deltaY;`.
     - **Correctif mode compact :** remplacer la condition fragile `compactPane !== 'media' && compactPane !== 'text' && ...` par `compactPane === 'preview' || compactPane === 'inspector'` (plus propre, fonctionne automatiquement pour tous les onglets X1–X7 !).
     - **Retirer le doublon `<CopilotFloatingPill />`** de `StudioMontageView.svelte` (et son import) afin de libérer 100 % du coin bas-droit de la timeline (le bouton Copilote unifié reste dans `Titlebar.svelte`).
  3. **`resources/ui-v2/src/lib/catalog.ts` :**
     - Compléter `COMPOSITION_TAB_TOOLTIPS` pour les 11 onglets exacts (`Médias`, `Son`, `Texte`, `Légendes`, `Transitions`, `Effets`, `Filtres`, `Ajustement`, `Modèles & Worlds`, `Séquences`, `Skills`).
     - Aligner `COMPOSITION_COMPACT_PANES` sur les onglets français actuels (`Médias`, `Son`, `Texte`, `Légendes`, `Transitions`, `Effets`, `Filtres`, `Ajustement`, `Modèles & Worlds`, `Séquences`, `Skills`, `Aperçu`, `Inspecteur`) — zéro reliquat `'Effects'` / `'Template'`.
     - Ajuster `MONTAGE_PANEL_RESIZE` pour protéger le lecteur vidéo central :
       - `mediaMin: 260`, `mediaMax: 560`, `inspectorMin: 240`, `inspectorMax: 480`, `previewMin: 360`, `mediaRatio: 0.29`, `inspectorRatio: 0.25` (le lecteur reçoit ainsi **~46 %** par défaut et ne peut plus être écrasé en timbre-poste ; dans `StudioMontageView.svelte`, remplacer `minmax(220px, 1fr)` par `minmax(${MONTAGE_PANEL_RESIZE.previewMin}px, 1fr)`).
  4. **`resources/ui-v2/src/components/studio/StudioCatalogBrowser.svelte` :**
     - Ajouter `container-type: inline-size;` sur `.catalog-browser`.
     - Ajouter `@container (max-width: 319px)` : `.cb-body { flex-direction: column; }`, `.cb-sidebar { width: 100%; border-right: none; border-bottom: 1px solid var(--separator); flex-direction: row; flex-wrap: nowrap; overflow-x: auto; padding: 6px 8px; gap: 4px; }`, `.cb-nav-btn { width: auto; flex-shrink: 0; white-space: nowrap; }`, `.cb-divider { width: 1px; height: 18px; margin: 2px; }`, `.cb-workshop-link { margin-top: 0; flex-shrink: 0; white-space: nowrap; }`.
     - Borner `.cb-channel-badge` : `max-width: 132px; overflow: hidden; text-overflow: ellipsis;`.
     - Passer `.cb-fav-btn` (quand pas `is-fav`) et `.cb-apply-btn` en **Hover-Reveal** (`opacity: 0; transition: opacity 120ms ease;`, révélés à `opacity: 1` sur `.cb-card:hover` et `.cb-card:focus-within`; `.cb-fav-btn.is-fav` reste toujours à `opacity: 1`).
     - Améliorer le rendu de `.cb-thumb` : utiliser `style:background={item.previewStyle?.gradientHex || item.previewStyle?.bgHex || 'var(--bg-surface)'}` et adoucir le style de `.cb-thumb-pill` pour un rendu éditorial plus propre.

---

## VAGUE 2 (Code-Only) — Lot UP2 : Cohérence Shell, Comparaison & Lecteur Vidéo

*Rappel : ne lancer aucune commande `pnpm` ni `cargo` durant la Vague 2.*

### UP2.1 — Barre de titre apaisée & lisible (`Titlebar.svelte` + `shell.css`)
- **Problèmes observés :** 13 icônes similaires à droite ; bouton `Exporter` ambigu (flèche montante sans libellé) ; bouton `Panneau inférieur` grisé en permanence dans le Studio ; doublon Copilote ; statut de sauvegarde trop présent au repos.
- **Corrections exactes dans `resources/ui-v2/src/components/Titlebar.svelte` et `resources/ui-v2/src/styles/shell.css` :**
  1. **Masquer le bouton `Panneau inférieur` quand indisponible :** entourer le bouton `bottomPanel` de `{#if !bottomDisabled} ... {/if}` (propre dans `editing_studio` et `hyperframes_studio`, toujours présent sur les autres écrans où il fonctionne réellement).
  2. **Rendre `Exporter` immédiatement reconnaissable :**
     - Transformer `.tb-export-icon-btn` en bouton capsule compact (`width: auto; padding: 0 10px; gap: 5px; font-size: 11.5px; font-weight: 600;`) affichant `<Icon name="export" size={13} /><span class="tb-export-label">Exporter</span>` (et `Annuler {renderPct}%` pendant un rendu actif).
     - Sur fenêtre étroite (`@media (max-width: 1020px)`), masquer `.tb-export-label` pour garder une barre fluide sans débordement.
  3. **Rendre l'accès unique `Copilote` lisible :**
     - Dans `.tb-studio-group`, styler le bouton Copilote avec une classe `.tb-copilot-btn` affichant `<Icon name="sparkles" size={13.5} /><span class="tb-copilot-label">Copilote</span>` (masquer `.tb-copilot-label` sous `1140px`), conservant le badge compteur `copiloteBadgeText` si `copiloteIssues > 0`.
  4. **Calmer les indicateurs passifs :**
     - Quand `studio.saveStatus === 'saved'`, réduire visuellement l'icône de sauvegarde à une discrétion totale (`opacity: 0.48`, `opacity: 0.9` au survol) afin que l'œil soit attiré uniquement lorsqu'il y a une action requise (`dirty`, `saving`, `error`).

### UP2.2 — Suppression du double état vide dans `Lecteur vidéo` (`VideoReviewStage.svelte`)
- **Problème observé :** `VideoReviewCompareViewport` affiche déjà une carte d'état vide complète avec 2 boutons, et `VideoReviewStage.svelte` affiche immédiatement en dessous un second bandeau `.vr-empty-cta` quasi identique + 3 rangées de contrôles désactivés (`Image 1 / 0`).
- **Correction exacte dans `resources/ui-v2/src/components/studio/video-review/VideoReviewStage.svelte` :**
  1. Supprimer le bloc redondant `{:else if videoReview.renders.length === 0} <div class="vr-empty-cta">...</div>` (lignes 193–213) et ses classes CSS devenues inutiles (`.vr-empty-cta`, `.vr-empty-msg`, `.vr-empty-actions`).
  2. Conditionner les 3 rangées de transport/annotations : afficher `<div class="vr-controls">...</div>` uniquement `{#if hasVersion}`, et afficher `{:else}` un bandeau de statut calme d'une seule ligne (`<div class="vr-empty-footer">Les contrôles de lecture, de comparaison A/B et d’annotation s’activent dès qu’un rendu est chargé.</div>` en `var(--text-muted)`).

### UP2.3 — Vue `Comparaison` sur 1 ligne, Popover `Médias` non rogné & En-tête Lecteur harmonisé
- **Problèmes observés :** `.cmp-bar` déborde sur 2 lignes (renvoyant `Copier comparaison` seul sur la 2e ligne) ; `.cmp-media-popover` déborde au bord droit ; `PreviewHeaderBar.svelte` change brusquement de titre et affiche un gros badge résolution en `compactMode`.
- **Corrections exactes :**
  1. **`resources/ui-v2/src/components/studio/StudioComparisonView.svelte` & `resources/ui-v2/src/styles/studio-comparison.css` :**
     - Mettre `.cmp-bar` en **une seule ligne propre** (`flex-wrap: nowrap; overflow-x: auto; scrollbar-width: none; height: 38px; min-height: 38px;`).
     - Raccourcir les libellés longs sans perte de sens (infobulles riches conservées) :
       - `Couper Montage en solo` → remplacer la checkbox large par un bouton-toggle compact `<button type="button" class="cmp-action icon-only" class:active={comparison.muteMontageOnExampleAudio} ...><Icon name={comparison.muteMontageOnExampleAudio ? 'volumeOff' : 'volume'} size={12} /></button>` avec `use:tooltip` explicite.
       - `Lire sélection` / `Pause sélection` → `Lire sél.` / `Pause sél.`.
       - `Top 3 Niche (YouTube)` → `Top 3 Niche`.
       - `Verdict & Manque` → `Verdict`.
       - `Copier comparaison` → `Capturer A/B`.
  2. **`resources/ui-v2/src/components/studio/ReferenceSlotCard.svelte` & `resources/ui-v2/src/styles/studio-comparison.css` :**
     - Borner `.cmp-media-popover` à `width: min(300px, calc(100vw - 16px)); max-width: calc(100vw - 16px); box-sizing: border-box;`.
     - Forcer `width: 100%; min-width: 0; display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;` sur les boutons candidats (et `display: inline-flex; width: 100%;` sur `.cmp-media-import-btn`).
     - Dans `toggleMediaMenu()`, garder `align: 'end'` avec `margin: 10` afin que `clampToViewport` ne touche jamais le bord droit de la fenêtre.
  3. **`resources/ui-v2/src/components/studio/preview/PreviewHeaderBar.svelte` :**
     - Harmoniser `previewTitle` : en `compactMode`, afficher simplement `'Montage'` (avec `title={comp.name}`) au lieu de `'Lecteur · EP01 — ASML...'` qui mange toute la largeur.
     - Harmoniser `showResolutionBadge` : n'afficher le badge `1920 × 1080` qu'en `expandedMode` ou quand `effectiveBarWidth >= 540` (le format `16:9 ▾` est déjà juste à côté et son tooltip affiche la résolution exacte).

---

## VAGUE 3 (Code-Only) — Lot UP3 : Ergonomie NLE Timeline, Transport & Micro-Aperçus

*Rappel : ne lancer aucune commande `pnpm` ni `cargo` durant la Vague 3.*

### UP3.1 — Tokens de familles de pistes (`tokens.css`) & En-têtes NLE (`TimelineTrackHeaders.svelte` + `studio-timeline.css`)
- **Problème observé :** en thème clair, toutes les pistes (`Piste 1`, `Script`, `Voix off`, `Piste 2..5`) ont le même gris plat, les contrôles verrou/œil/muet/kebab sont bruyants en permanence, et les pistes vides ne se distinguent pas des pistes actives.
- **Corrections exactes :**
  1. **`resources/ui-v2/src/styles/tokens.css` :**
     - Ajouter 4 tokens sémantiques de famille de piste dans `[data-theme="dark"]` et `[data-theme="light"]` :
       - Dark : `--track-visual: #38d6e8;`, `--track-text: #a78bfa;`, `--track-audio: #66d98a;`, `--track-template: #f0ca5c;`
       - Light : `--track-visual: #0f7b96;`, `--track-text: #6d28d9;`, `--track-audio: #157337;`, `--track-template: #b45309;`
  2. **`resources/ui-v2/src/components/studio/timeline/TimelineTrackHeaders.svelte` :**
     - Enrichir `getTrackFamily(track)` pour retourner `'template' | 'audio' | 'text' | 'visual' | 'empty'` :
       - Si la piste contient des `video_clips`, `image_clips`, `graphic_clips` ou `quiz_clips` → `'visual'`.
       - Sinon si la piste contient des `text_clips` → `'text'`.
       - Sinon si la piste contient des `audio_clips` → `'audio'`.
       - Sinon `'empty'`.
     - Ajouter `class:family-text={trackFamily === 'text'}` et `class:family-empty={trackFamily === 'empty'}` sur `.tl-track-head`.
     - Utiliser l'icône `text` pour `trackFamily === 'text'` dans `.tl-track-family-icon`.
     - Remplacer `<div style="display:flex; gap:1px;">` autour des boutons de piste par `<div class="tl-track-actions">`.
  3. **`resources/ui-v2/src/styles/studio-timeline.css` :**
     - Ajouter un **filet latéral gauche de 3 px codé par couleur** sur `.tl-track-head` via `box-shadow: inset 3px 0 0 ...` :
       - `.tl-track-head.family-visual { box-shadow: inset 3px 0 0 var(--track-visual); }` + `.tl-track-family-icon { color: var(--track-visual); }`
       - `.tl-track-head.family-text { box-shadow: inset 3px 0 0 var(--track-text); }` + `.tl-track-family-icon { color: var(--track-text); }`
       - `.tl-track-head.family-audio { box-shadow: inset 3px 0 0 var(--track-audio); }` + `.tl-track-family-icon { color: var(--track-audio); }`
       - `.tl-track-head.family-template { box-shadow: inset 3px 0 0 var(--track-template); }` + `.tl-track-family-icon { color: var(--track-template); }`
       - `.tl-track-head.family-empty { opacity: 0.72; }` (revient à `1` au `:hover` ou `.selected`).
     - **Hover-Reveal sur `.tl-track-actions` :**
       - `.tl-track-actions .icon-btn:not(.active)` : `opacity: 0.28; transition: opacity 120ms ease, background 120ms ease, color 120ms ease;`.
       - Sur `.tl-track-head:hover .tl-track-actions .icon-btn`, `.tl-track-head.selected .tl-track-actions .icon-btn`, `.tl-track-head:focus-within .tl-track-actions .icon-btn` : `opacity: 1;`.
       - Les boutons `.active` (piste verrouillée, masquée ou mutée) restent **toujours** à `opacity: 1` pour une sécurité d'édition immédiate.
     - **Contraste net de `.tl-toolbar` en thème clair :**
       - `.tl-tool-btn` : utiliser `color: color-mix(in srgb, var(--text-primary) 78%, transparent);` pour que les icônes actives/disponibles soient franches et lisibles.
       - `.tl-tool-btn:disabled` : ajuster à `opacity: 0.42;` (lisible sans paraître effacé).

### UP3.2 — Nettoyage du double point `• •` Chronologie (`TimelineChronologiesBar.svelte`)
- **Problème observé :** l'onglet Chronologie principal actif affiche à la fois `.tl-chrono-dot` ET `<Icon name="pin" />` côte à côte, créant un artefact visuel `• •`.
- **Correction exacte dans `resources/ui-v2/src/components/studio/timeline/TimelineChronologiesBar.svelte` :**
  - Si `idx === 0`, afficher uniquement `<span class="tl-chrono-pin" class:active={isActive} aria-hidden="true"><Icon name="pin" size={11} /></span>` (coloré `var(--accent)` quand actif).
  - Si `idx > 0 && isActive`, afficher `<span class="tl-chrono-dot" aria-hidden="true"></span>`.
  - Plus jamais les deux indicateurs simultanément.

### UP3.3 — Réparation du menu Panneaux dans `PreviewTransportBar.svelte`
- **Problème observé :** `PANEL_MENU_ITEMS` contient encore les anciens identifiants morts `'Effects'` et `'Template'` qui ne correspondent plus aux onglets actuels de `StudioMontageView.svelte`.
- **Correction exacte dans `resources/ui-v2/src/components/studio/preview/PreviewTransportBar.svelte` :**
  - Mettre à jour `PANEL_MENU_ITEMS` avec les vrais identifiants de `COMPOSITION_PANELS` :
    `Médias`, `Son`, `Texte`, `Légendes`, `Transitions`, `Effets`, `Filtres`, `Ajustement`, `Modèles & Worlds`, `Skills`, `Séquences`.

### UP3.4 — Micro-vignettes typographiques réelles dans `StudioCaptionsPanel.svelte`
- **Problème observé :** les 4 boutons de styles de légendes (`Doc Propre`, `Cinétique Jaune`, `Pilule Accent`, `Minimal Bas`) sont de simples cases texte sans aucun aperçu visuel du style.
- **Correction exacte dans `resources/ui-v2/src/components/studio/StudioCaptionsPanel.svelte` :**
  - Transformer chaque `.cp-style-card` en carte à 2 étages :
    - Haut (`.cp-style-preview` sur fond `var(--bg-app)` / `var(--bg-code)`, hauteur `38px`, centré) affichant un court échantillon typographique stylé selon `st.id` :
      - `doc_clean` : texte propre bien contrasté avec léger cadre sombre subtil (`font-weight: 600; letter-spacing: 0.01em;`)
      - `kinetic_yellow` : texte gras majuscule avec mot-clé accentué en `var(--warning)` (`text-transform: uppercase; font-weight: 800;`)
      - `pill_accent` : texte encapsulé dans une pilule `background: var(--accent); color: var(--accent-fg); border-radius: var(--radius-pill); padding: 2px 8px; font-weight: 700;`
      - `minimal_bottom` : texte fin discret calé en bas du cadre (`align-self: flex-end; font-size: 10px; opacity: 0.9;`)
    - Bas (`.cp-style-name`) : le libellé `{st.label}`.
  - 100 % `tokens.css`, zéro hex codé en dur.

---

## 4. Passe de Vérification Unique (Exécutée UNE SEULE FOIS après les 3 Vagues Code-Only)

1. **Contrôle rapide compile/types (batch-fix si nécessaire) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → exiger **`0 errors and 0 warnings`**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests` → code retour `0`
2. **Contrôle d'hygiène & fichiers protégés :**
   - `git diff --name-only` : **0** des 11 fichiers protégés modifiés.
   - Vérifier les tailles exactes (`Get-Item`) : **0** fichier UI v2 > `46 080` o, **0** fichier `.rs` > `204 800` o.
   - Vérifier **0** nouvelle couleur hex/`rgba()` dans les composants `.svelte` modifiés.
3. **Porte Qualité Complète 6/6 (UN SEUL passage, SANS `-SkipTests`) :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
   ```
   → **BLOQUANT :** `Overall Status : PASS (FAIL: 0, WARN: 0)` (couvre Hygiène, Modularité, `cargo check`, `cargo clippy --bins --tests -- -D warnings`, `cargo test` incluant le nouveau test `timeline_diff`, et `pnpm check` + `pnpm build`).
4. **Compilation finale du binaire debug :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   ```
   → code retour `0`.
5. **Rapport final obligatoire :**
   Écrire `native/track-content-desktop/docs/ux-polish/LOT-UP123-REPORT.md` contenant :
   - Résumé des 3 vagues (UP1, UP2, UP3),
   - Tableau des fichiers modifiés avec leurs tailles exactes en octets (`Get-Item`),
   - Contrôle des 11 fichiers protégés (`0` modifié) et du 100 % `tokens.css`,
   - Résultats exacts de `pnpm check`, `Invoke-MaintenanceGate.ps1` (6/6 PASS) et `cargo build`.
