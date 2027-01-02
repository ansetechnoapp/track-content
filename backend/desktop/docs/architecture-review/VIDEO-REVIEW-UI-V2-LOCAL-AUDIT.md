# Audit local — Lecteur vidéo UI v2 (`tc_v1.288.0_video_review_ui_v2_responsive`)

Audit en lecture seule (statique). Aucune modification de source, aucun commit, aucun `cargo`/`pnpm`.
Base : HEAD `9f29450d`, arbre de travail au 2027-01-01 ~22:30.

## Verdict

**À CORRIGER AVANT FUSION (HAUT).** Le bundle est propre sur les garde-fous (pas de fichier protégé touché, tailles OK, tokens valides). Il garde les actions existantes, sauf deux écarts de libellé/raccourci listés plus bas. Il a cependant **2 régressions HAUT** (perte de brouillon au changement de chronologie, composeur invisible panneau fermé) et **plusieurs MOYEN** de clavier, de z-index et de responsive.

Limites de l'audit :
- `svelte-check` / a11y n'ont **pas** été lancés (interdit tant qu'Auto-Bridge tourne). Le « 0 warning » est **non vérifié**.
- Aucun constat visuel WebView2 (Clair/Sombre, 4/3/2 colonnes). Les points visuels sont déduits du code.
- Les 4 autres dossiers de workspace (`track_content-audio-timeline`, `-frame-conception`, `-quiz-template`, `-ressources-timeline`) n'existent pas sur disque. Conflits inter-workspaces : non vérifiables.

## 1. Git et garde-fous

| # | Sévérité | Constat |
|---|---|---|
| 1.1 | OK | Protégés inchangés : `git diff --stat` vide pour `Cargo.toml`, `package.json`, `pnpm-lock.yaml`, `backend/desktop/src/storage/mod.rs`, `scripts/bridge-watch.ps1`. |
| 1.2 | OK | Gate 2 (< 45 Ko) : Icon 17 631 o · LiveStage 6 796 · StudioVideoReviewView 10 680 · Stage 22 773 · TransportBar 24 201 · CommentsPanel 35 754 (le plus gros, 79 % du plafond) · Scrubber 7 039 · CSS 18 799. |
| 1.3 | OK | Les 8 fichiers ne se recoupent avec aucun autre changement non commité. Les ~250 autres modifications (backend Rust, schémas, skills, motion-runtimes) sont disjointes. Seul `frontend/desktop-ui/dist/` partage la zone : ce sont des artefacts régénérés (`StudioVideoReviewView-*.js/css`, `videoReviewStore.svelte-*.js`). |
| 1.4 | MOYEN | `VideoReviewTransportBar.svelte` est **non suivi** (`??`). `VideoReviewStage.svelte` l'importe. Un commit partiel sans `git add` de ce fichier casse le build. `dist/` est suivi : 3 bundles supprimés et 3 ajoutés, à committer avec le bon lot ou à ignorer. |
| 1.5 | MINEUR | Avertissements CRLF→LF sur deux fichiers du backend, hors périmètre. |
| 1.6 | NON VÉRIFIÉ | `svelte-check` et a11y : voir les limites ci-dessus. Risques a11y par lecture : voir 4.5 et 5.4. |

## 2. Chronologies et synchronisation live

Effet de synchro : `StudioVideoReviewView.svelte:65-91` (`lastSyncedCompId` à la ligne 65). Store : `videoReviewStore.svelte.ts:694-704` (`setSourceMode`), `videoReviewActions.ts:205-226` (`loadLiveReviewAction`).

| # | Sévérité | Constat |
|---|---|---|
| 2.1 | **HAUT** | **Perte définitive du brouillon au changement de chronologie** (Stage `<select>`, Bibliothèque ou agent). L'effet appelle `videoReview.cancelComposer()` (`StudioVideoReviewView.svelte:75`) dès que `liveCompositionId !== activeCompId`. Or `cancelComposer` (`videoReviewStore.svelte.ts:762-776`) vide texte et ancrage, et appelle `discardDraftRpc` sur le `versionId` de l'**ancienne** chronologie. Le brouillon autosauvegardé est supprimé côté backend sans confirmation. Correctif : ne pas appeler `cancelComposer` ; faire un reset local sans RPC (`composing=false`, `draftAnchor=null`, `draftText=''`, `clearDraftTimer()`), ou vider l'autosave (`saveDraftAction` si `draftDirty`) avant de recharger. `restoreDraft` restaure déjà le brouillon de la nouvelle chronologie. |
| 2.2 | MOYEN | **Pas de garde contre les réponses périmées.** `loadLiveReviewAction` n'a ni jeton ni comparaison de `compositionId` au retour. Avec A→B→A rapide, la dernière réponse résolue écrase `comments` et `draft`, même si elle concerne une autre chronologie. `liveCompositionId` peut aussi diverger de `studio.activeComp`. Correctif : jeton de requête dans le store (`if (token !== this.liveLoadToken) return`). |
| 2.3 | MOYEN | **`lastSyncedCompId` est positionné avant la réussite du chargement** (`:72`). Si `loadLiveReview` échoue (il ne fait que renseigner `error`), aucun nouvel essai tant que la chronologie ne change pas. Correctif : ne mémoriser qu'après succès, ou remettre `lastSyncedCompId = ''` dans le `catch` / sur `setSourceMode`. |
| 2.4 | MINEUR | Aller-retour `Direct ↔ Rendus` : pas de blocage. `setSourceMode('live')` recharge lui-même. Si la chronologie a changé en mode Rendus, l'effet déclenche un 2ᵉ chargement en doublon, inoffensif. |
| 2.5 | MINEUR | Pas de boucle infinie : l'écriture de `liveCompositionId` relance l'effet, qui sort par `activeCompId === lastSyncedCompId`. Les lignes 70-71 sont redondantes (la 2ᵉ condition subsume la 1ʳᵉ), et la lecture de `liveCompositionId` hors `untrack` ajoute une dépendance inutile. |
| 2.6 | NON VÉRIFIÉ | Changement de projet : l'effet ne suit pas `videoReview.projectId`. Une course est possible si `activeComp` change avant `projectId`, avec un `fetchLiveReviewState` sur un mauvais couple projet/chronologie. À tester en réel. |
| 2.7 | OK | `<select>` chronologie (`VideoReviewStage.svelte:258`) visible si `compositions.length > 1`, sinon badge. `studio.selectComposition` est idempotent (`studioClipboardHistory.ts:85`) et arrête la lecture. L'étoile `★` suppose que l'index 0 est la chronologie principale. |

## 3. Responsive et clipping

Seuils vérifiés dans `StudioVideoReviewView.svelte:11-13` : `>=1080` (large), `840..1079` (docké), `580..839` (tiroir), `<580` (tiroir plein), et `stageHeight < 460` dans `VideoReviewTransportBar.svelte:27`. **Conformes à la spec.** Le calcul `maximumPanelWidth` garde ≥ 500 px au lecteur.

| # | Sévérité | Constat |
|---|---|---|
| 3.1 | **HAUT** | **Composeur invisible en palier docké si le panneau est fermé.** `openCommentsIfDrawer` (`StudioVideoReviewView.svelte:58`) n'agit que si `isDrawerTier`. Avec `commentsMode='closed'` à ≥ 840 px, `C`, `I`, `O`, `[A`/`B]` et le marqueur lancent `beginComment()` mais le panneau reste masqué. L'utilisateur est en mode saisie sans champ visible. Correctif : rouvrir aussi en docké (`if (!videoReview.stageFullscreen && commentsMode==='closed') commentsMode='open'`), et dans l'effet `composing/selectedCommentId`. |
| 3.2 | MOYEN | **`.vr-popover` (`?` et `⋯`) coupé par `overflow:hidden`.** `.vr-stage-panel` a `overflow:hidden` (`studio-video-review.css:16`). `.vr-popover` est `position:absolute; bottom:calc(100%+6px)` (`:848`), sans détection de collision. Le popover `?` fait ~240 px de haut et est ancré sur la rangée Outils. Il se coupe en haut dès que le panneau fait moins de ~300 px de haut. `.vr-quick-share-menu` n'est **pas** concerné : il est `position:fixed` (`:216`), calcule un retournement haut/bas (`VideoReviewStage.svelte:77-86`) et n'est pas ancré dans le panneau. Correctif : même mécanique fixed+flip pour `.vr-popover`, ou `max-height` + `overflow:auto` selon `stageHeight`. |
| 3.3 | MOYEN | **Plein écran + tiroir ouvert : les menus passent sous le tiroir.** `.vr-stage-panel.is-fullscreen` (`:20`, fixed, z 95) crée un contexte d'empilement. Les z-index internes (popover 60, partage rapide 120) restent sous `.vr-fullscreen-drawer` (`:1036`, fixed, z 105, `top:82px;right:14px;bottom:72px;width:min(370px,90vw)`). Ce tiroir est aligné à droite comme les menus (`right:0` ou `rect.right`). Les menus `?`, `⋯` et Partage rapide sont alors recouverts en partie ou en totalité. Correctif : rendre les menus avec un z-index supérieur hors du contexte (portail sur `body`), ou décaler le tiroir. |
| 3.4 | MOYEN | **Hauteur de menu codée en dur** : `menuH = 148` (`VideoReviewStage.svelte:66`). Si la police ou la version change, le retournement est faux. Mesurer `quickShareMenuEl.offsetHeight` après `tick`. Le `scroll` n'est capté que sur `window` (non bulleux) : un défilement interne ne repositionne pas le menu. Le menu se ferme seulement au clic extérieur. |
| 3.5 | MINEUR | Fermer puis redimensionner : `commentsMode='open'` est collant. Ouvrir en docké puis rétrécir sous 840 px fait resurgir le tiroir et son scrim sans action utilisateur. Suggestion : repasser à `'auto'` au franchissement de palier. |
| 3.6 | MINEUR | `bind:clientHeight={height}` (`StudioVideoReviewView.svelte:236`) : `height` n'est jamais lue (état mort). Le seuil `<460` se fonde sur la hauteur du panneau (`stageHeight`), pas sur celle de la fenêtre, ce qui est cohérent. |
| 3.7 | MINEUR | Plein écran : `inset:38px 0 0 0` suppose une barre de titre de 38 px, et `top:82px; bottom:72px` suppose des hauteurs d'en-tête et de contrôles fixes. En faible hauteur (`<460`, rangée Outils repliée) le tiroir recouvre le scrubber. |
| 3.8 | NON VÉRIFIÉ | Chevauchement des badges `Avant/Après`, plein écran et CEF : aucun constat visuel. `.vr-popover` a z 60 contre 5-15 pour les éléments du viewport, donc il les recouvre sans conflit d'empilement. Aucun ancêtre avec `transform`/`filter` n'a été trouvé entre `.vr-quick-share-menu` et `.vr-stage-panel`. L'ascendance au-dessus de `.video-review-root` n'a pas été auditée. |

## 4. Clavier et focus

Le gestionnaire global est `StudioVideoReviewView.svelte` (fenêtre, phase de bulle). `isTextField` (`:98`) couvre `INPUT`, `TEXTAREA`, `SELECT` et `isContentEditable`, donc `ChatInlineComposer` (contenteditable, y compris ses descendants) et l'input timecode sont isolés pour tous les raccourcis.

| # | Sévérité | Constat |
|---|---|---|
| 4.1 | MOYEN | **`stopPropagation` inopérant pour `Échap` avec popover ouvert.** `VideoReviewTransportBar.svelte:78-86` écoute `svelte:window` et appelle `event.stopPropagation()`. La vue écoute aussi sur `window` : `stopPropagation` n'empêche pas les autres écouteurs du même nœud (il faut `stopImmediatePropagation`). Un seul `Échap` ferme donc le popover **et** quitte le plein écran / annule l'outil / ferme le tiroir. Le menu Partage rapide fait correctement en phase de capture (`VideoReviewStage.svelte:149`). Correctif : capture avec `stopImmediatePropagation`, comme Stage. |
| 4.2 | MOYEN | **Priorité `Échap` de la vue : plein écran > outil d'annotation > tiroir** (`:137-148`). Attendu : menu Partage, timecode, popovers, outil d'annotation, tiroir, plein écran. Avec un outil actif en plein écran, le 1ᵉʳ `Échap` quitte le plein écran au lieu de désarmer l'outil. `fullscreenDrawerOpen` n'est jamais fermé par `Échap`, et il se rouvre au plein écran suivant. Correctif : annotation → tiroir plein écran → plein écran. |
| 4.3 | MOYEN | **Double action flèches/Home/End quand le focus est dans le scrubber** (`VideoReviewScrubber.svelte:75`, `role=slider`) **ou dans le menu Partage** (`VideoReviewStage.svelte:113`). Les gestionnaires locaux font `preventDefault` sans `stopPropagation`, et la vue ne teste pas `event.defaultPrevented`. `←` fait `−1 s` (scrubber) puis `step(-1)` (vue). `Home`/`End` du menu déclenchent `goFirst`/`goLast`. Correctif : `if (event.defaultPrevented) return;` en tête d'`onKeydown` de la vue. |
| 4.4 | MINEUR | `Espace` : `preventDefault` + `togglePlay` même si le focus est sur un bouton ou un onglet (la vue n'exclut pas `BUTTON`). L'activation d'un bouton à l'`Espace` peut être altérée. Comportement déjà présent dans HEAD ; effet à valider en WebView2. |
| 4.5 | MINEUR | `1`-`5` arment l'outil même si `annotationDisabled` (pas de version, ou comparaison active). Seuls les boutons sont désactivés ; la garde côté store n'a pas été vérifiée. `Échap` ne ferme pas le tiroir quand le focus est dans un champ, car la vue sort en premier. |
| 4.6 | MINEUR | Ouverture auto du tiroir sur annotation : `setAnnotationTool` n'ouvre rien. L'ouverture dépend du passage à `composing`, qui n'a pas été tracé. Ouverture sur `C`/`I`/`O`/marqueur : conforme (`:58-62`, `:79-93`), sauf 3.1. |
| 4.7 | OK | Timecode : `Enter` valide, `Échap` annule (`VideoReviewTransportBar.svelte:~115-125`). `Aller` garde le focus via `onmousedown` → `preventDefault`. `onblur` ferme proprement. `Échap` du timecode n'atteint pas les actions de la vue (garde `isTextField`). |
| 4.8 | OK | `Échap` du menu Partage : capture + `stopImmediatePropagation` + retour du focus au bouton. Navigation `↑↓` cyclique. Le menu se referme sur changement de source, de projet ou de disponibilité. |
| 4.9 | MINEUR | `Dictée (V)` : le libellé et le `title` annoncent `V`, mais aucun raccourci `V` n'existe nulle part (déjà vrai dans HEAD). Fiche `?` cohérente avec le code, pas avec ce bouton. |

## 5. Fonctionnel et parité visuelle

| # | Sévérité | Constat |
|---|---|---|
| 5.1 | MOYEN | **`100 %` sans effet en mode `Direct`.** `VideoReviewLiveStage.svelte:22` calcule `boxDims` uniquement à partir de `stageWidth/Height` (toujours « Ajuster »). Le fichier ne lit jamais `fitMode`. Le bouton `100 %` devient actif et le conteneur `.vr-viewport.actual` bascule en `overflow:auto`, mais la boîte reste ajustée. En mode `Rendus`, le comportement est correct (`VideoReviewCompareViewport.svelte:49`). Correctif : en `actual`, `w=compWidth, h=compHeight` dans `boxDims` et défilement. Sinon, désactiver le bouton en live. |
| 5.2 | OK | `VideoReviewScrubber` : `seekToSeconds` (`:38`) route correctement vers `studio.seek` en live et `seekSeconds` en rendu. C'est une correction de bug par rapport à HEAD : le glisser et les flèches utilisaient `seekSeconds`/`currentTimeSeconds` même en live. L'info-bulle `img` utilise `effectiveFps` en live (`hoverFrameNum`), `aria-valuenow` suit `currentSec`. Reste 4.3 et, en a11y, des boutons interactifs imbriqués dans un `role=slider` (MINEUR). |
| 5.3 | OK | Temps affiché dans `VideoReviewCommentsPanel` : `effectiveTimeSeconds` pour l'instant courant (`:149`), `timestamp_us / 1_000_000` pour les commentaires (`:63-65`, `:306-309`, `:464`). Cohérent en live et en rendu. |
| 5.4 | MINEUR | Rôles ARIA : `role="menu"` du `⋯` contient un `label`/`input` et une grille non `menuitem`. Pas de gestion du focus ni de flèches dans ce menu (le Partage en a une). Aucun avertissement Svelte prévisible, mais un contrôle axe manuel est à faire. |
| 5.5 | MINEUR | Libellé modifié : « Envoyer au Plan & Skills (n) » (HEAD) devient « Plan & Skills (n) » (`VideoReviewCommentsPanel.svelte:638`). La fonction reste. Si la spec exige le libellé complet, à rétablir. |
| 5.6 | MINEUR | Code mort : le `$effect` de `VideoReviewStage.svelte:165-176` a deux branches identiques (`quickShareMenuOpen = false`), et `_avail`/`_running` ne servent que de dépendances. À simplifier. |
| 5.7 | MINEUR | En plein écran, deux instances de `VideoReviewCommentsPanel` sont montées : celle du panneau docké (`StudioVideoReviewView.svelte` l'affiche tant que `dockedOpen`) et celle de `.vr-fullscreen-drawer` (`VideoReviewStage.svelte:610`). Le brouillon est partagé via le store, mais il y a des champs et des `aria-label` en double. |
| 5.8 | OK | Actions conservées (par lecture) : 6 catégories (`:486`), Dictée (`:569`), route chips `timeline_fix`/`project_skill`/`niche_skill`/`software_gap` (`:39-56`, `:385-391`), `✦ Chat` (`:406`), `Plan & Skills` (`:638`), `Correction proposée` (`:221`, `:369`), comparaison `Rideau`/`Côte à côte`/`Simple` (`VideoReviewStage.svelte`, sous-barre rendus), Partage rapide 240p/360p et bannières. Les icônes `arrowUpRight`, `circleOutline`, `comment`, `help` sont ajoutées à `Icon.svelte`. Toutes les autres icônes utilisées existent. |
| 5.9 | OK | Tokens : 100 % des `var(--…)` des 7 fichiers résolus dans `tokens.css`, sauf `--player-bg`, qui est définie localement sur `.vr-stage-panel` (`:4`) et a un repli `#0d0f14` dans `VideoReviewLiveStage`. Les tokens de thème (`--accent-fg`, `--error-soft`, `--shadow-popup`, `--bg-elevated`, `--border-hairline`, `--preview-vignette`…) sont définis dans les blocs sombre et clair (`tokens.css:7`, `:90`). `--yt-dark-*`, `--radius-panel`, `--ease-smooth` sont uniques, thème-indépendants et voulus (surface vidéo sombre). Le lecteur garde un fond sombre en Clair : c'est cohérent avec le choix `--player-bg`. |
| 5.10 | NON VÉRIFIÉ | Constat visuel réel (Clair/Sombre, 4/3/2 colonnes, fenêtre réduite) : non réalisé. À faire après la fin du cycle Auto-Bridge. |

## Correctifs recommandés (par priorité)

1. **2.1** : supprimer l'appel à `cancelComposer()` (RPC de suppression) dans l'effet de synchro. Reset local uniquement.
2. **3.1** : rouvrir le panneau Commentaires en docké quand il est `closed` et qu'un composeur démarre.
3. **4.1 + 4.2 + 4.3** : une seule règle pour `Échap` (capture, ordre annotation → tiroir → plein écran) et `if (event.defaultPrevented) return;` dans `onKeydown`.
4. **3.2 + 3.3** : popovers `?` et `⋯` en `fixed` avec retournement et z-index au-dessus du tiroir plein écran.
5. **2.2 + 2.3** : jeton anti-course dans `loadLiveReviewAction` ; n'enregistrer `lastSyncedCompId` qu'après succès.
6. **5.1** : gérer `fitMode==='actual'` dans `VideoReviewLiveStage`, ou désactiver le bouton en live.
7. **1.4** : ajouter `VideoReviewTransportBar.svelte` au commit du lot.
8. MINEUR : 3.4 à 3.7, 4.4 à 4.6, 4.9, 5.4 à 5.7.

## Suivi après Auto-Bridge

- Lancer `svelte-check` (0 warning attendu) et relire les tailles après correctifs (CommentsPanel : 35 754 o sur 45 056).
- Constat visuel aux 4 paliers et en faible hauteur, Clair et Sombre.
- Tester à la main : changement de chronologie avec brouillon non vide, `C` avec panneau fermé en 1280 px, `Échap` avec `?` ouvert en plein écran, `100 %` en Direct.

---

# Revalidation post-v1.288.1

Relecture du code après application de `tc_v1.288.1_video_review_ui_v2_audit_fixes.zip`. Aucun fichier n'a été modifié ni commité dans cette passe.

## Vérifications outillées

| Contrôle | Résultat |
|---|---|
| `pnpm --dir frontend/desktop-ui check` | **0 erreur, 0 warning** (svelte-check, durée 1 min 25) |
| `track-content-desktop.exe` | Fermé (aucun processus) avant la recompilation |
| `cargo build` (debug, tous les cœurs) dans `backend/desktop` | OK, `dist/` du 22:42 embarqué |
| `cargo test video_review` | **5 passés, 0 échec** (`ui_bridge::studio_video_review::tests::*`, `perf3_canvas_timelines_and_video_review_budgets`) |
| `vitest run` (UI) | 11/11 passés. Aucun test UI ne cible le lecteur vidéo (fichiers de `tests/` : `dragEntity`, `stageEval`, `motionPatterns`, `imageSequencer`). |
| Fichiers protégés (`Cargo.toml`, `package.json`, `pnpm-lock.yaml`, `storage/mod.rs`, `bridge-watch.ps1`) | Inchangés (`git status` vide) |
| Tailles (< 45 056 o) | Icon 17 631 · LiveStage 7 126 · StudioVideoReviewView 11 988 · Stage 23 019 · TransportBar 27 344 · CommentsPanel 35 765 · Scrubber 7 039 · CSS 18 875 · `videoReviewStore.svelte.ts` 28 668 · `videoReviewActions.ts` 25 797. Tous conformes. |

`cargo test` sans filtre n'a pas été relancé : seuls les tests du lecteur vidéo le sont. Le verrou Windows signalé par Auto-Bridge ne s'est pas reproduit, puisque l'exe était fermé.

## État des points de l'audit (par relecture du code)

| Point | État | Preuve |
|---|---|---|
| 2.1 Perte de brouillon | **Soldé** | L'effet appelle `suspendComposerForSwitch()` (`StudioVideoReviewView.svelte`, effet de synchro). Le brouillon modifié est sauvegardé via `saveDraftRpc` sur l'ancienne version, puis l'état local est remis à zéro, sans `discardDraftRpc` (`videoReviewStore.svelte.ts:766-787`). |
| 2.2 Réponses périmées | **Soldé** | `liveLoadToken` et contrôle projet/chronologie au retour (`videoReviewActions.ts:208-225`). |
| 2.3 Échec non retenté | **Soldé** | `loadLiveReview` renvoie un booléen. `lastSyncedKey` n'est posé qu'en cas de succès, avec un `inFlightKey` anti-doublon. |
| 2.6 Changement de projet | **Soldé (code)** | La clé de synchro est `projectId:compId`. Le chargement vérifie `target.projectId` au retour. À confirmer en réel. |
| 3.1 Composeur invisible | **Soldé** | `ensureCommentsVisible()` rouvre le panneau docké, le tiroir ou le tiroir plein écran. Appelé par `C`, `I`, `O`, et par l'effet `composing`/`selectedCommentId`. |
| 3.2 Popovers coupés | **Soldé** | `.vr-popover` est `position:fixed` avec `max-height` + `overflow-y:auto` et un calcul haut/bas (`computeFixedPopoverStyle`, `VideoReviewTransportBar.svelte:58`). |
| 3.3 Menus sous le tiroir plein écran | **Soldé** | Menus à z-index 130 dans le même contexte d'empilement que `.vr-fullscreen-drawer` (105). Les deux sont dans `.vr-stage-panel`. |
| 3.4 Hauteur de menu, scroll | **Soldé** | Hauteur mesurée (`offsetHeight`), écouteur `scroll` en capture et `resize` (`VideoReviewStage.svelte:79-87`, `:144-162`). |
| 3.5 Mode collant | **Soldé** | Retour à `'auto'` au franchissement de 840 px. |
| 3.6 État mort | **Soldé** | `height`/`bind:clientHeight` supprimés de la vue. |
| 3.7 Valeurs fixes du tiroir plein écran | **Partiel (MINEUR)** | `.vr-fullscreen-drawer` garde `top:82px; bottom:72px` et `inset:38px` côté panneau. Risque résiduel de recouvrement du scrubber en faible hauteur. Non bloquant. |
| 4.1 `Échap` et popovers | **Soldé** | Capture + `stopImmediatePropagation` dans la barre de transport (`:144-160`) avec retour de focus au bouton. |
| 4.2 Priorité d'`Échap` | **Soldé** | Ordre de la vue : annotation → tiroir plein écran → tiroir → plein écran. En amont : menu Partage et popovers (capture), puis timecode (input). |
| 4.3 Double action | **Soldé** | `if (event.defaultPrevented) return;` en tête d'`onKeydown`. |
| 4.5 Raccourcis `1`-`5` | **Soldé** | `canUseAnnotationShortcuts()` exige une source active et `live` ou comparaison `single`. |
| 5.1 `100 %` en Direct | **Soldé (code)** | `VideoReviewLiveStage` lit `fitMode`. En `actual`, la boîte prend la taille de la chronologie et le conteneur défile. |
| 5.4 Rôles ARIA | **Soldé** | Le popover `⋯` est un `dialog` avec `aria-label="Contrôles secondaires"`. |
| 5.5 Libellé Plan & Skills | **Soldé** | « Envoyer au Plan & Skills (n) » est rétabli (`VideoReviewCommentsPanel.svelte:638`). |
| 5.6 Code mort | **Soldé** | L'effet du menu Partage a été refondu. |
| 5.7 Deux panneaux en plein écran | **Soldé** | Le panneau et le séparateur dockés ne sont rendus que si `!stageFullscreen`. Le store referme `fullscreenDrawerOpen` en sortant du plein écran. |

Restes non demandés, inchangés : libellé `Dictée (V)` sans raccourci `V` (4.9), et `Home`/`End` sur un bouton (4.4).

## Revue visuelle WebView2 : NON EFFECTUÉE

Je n'ai pas réalisé la revue de fidélité visuelle en direct (Clair et Sombre, 4/3/2 colonnes, fenêtre réduite) ni les 4 scénarios manuels. Je n'ai pas de moyen autorisé de piloter la fenêtre WebView2 de l'application. Je ne me suis pas connecté aux processus `msedgewebview2` déjà ouverts. Lancer l'interface dans un navigateur ordinaire ne serait pas un constat WebView2 fidèle, et ne fournit pas les données du bridge.

Aucun constat visuel n'est donc affirmé ici. À exécuter à la main :
1. Clair et Sombre, largeurs ≥ 1080, 840-1079, 580-839, < 580 avec hauteur < 460 : en-tête sur une ligne, tiroir Commentaires, popovers `?` et `⋯` non coupés, pas de chevauchement avec `Avant/Après` ni le plein écran.
2. Changement de chronologie avec brouillon non vide : brouillon restauré au retour, commentaires de la bonne chronologie.
3. `C` avec panneau fermé à ≥ 840 px : le panneau se rouvre avec le composeur.
4. `Échap` avec `?` ouvert en plein écran : seul le popover se ferme. Un 2ᵉ `Échap` ferme le tiroir, un 3ᵉ quitte le plein écran.
5. `Ajuster` / `100 %` en Direct : la boîte passe à la taille native avec défilement.

## Verdict final

**Code : conforme. Fusion : EN ATTENTE.** Tous les points HAUT et MOYEN sont soldés par relecture, et `svelte-check`, le build debug et les tests Rust du lecteur sont verts. Le seul reste côté code est MINEUR (3.7).

Le critère demandé (« aucun défaut visuel ») n'est pas démontré tant que la revue WebView2 n'a pas été faite. **Je laisse donc le commit en attente.** Rien n'a été commité, et `VideoReviewTransportBar.svelte` reste à ajouter au lot avec les autres fichiers du lecteur.

Tests UI : aucun test ne couvre le lecteur vidéo. Recommandation : ajouter des tests `vitest` pour la synchro par `projectId:compId` (2.1 à 2.3) et la priorité d'`Échap` (4.1 à 4.3).

---

# Vérification finale post-v1.288.2

Vérification exécutée après retour du watcher Auto-Bridge à l'état idle (verdict watcher à 23:16:28 : `SUCCES` pour `tc_v1.288.2_video_review_micro_fixes_and_tests.zip`, 9 fichiers, mode `full`, 785.2 s). Aucun fichier source modifié, aucun commit effectué.

## Résultats outillés

| Commande | Résultat |
|---|---|
| `pnpm --dir frontend/desktop-ui test` | **ÉCHEC (1 suite bloquée)** : 4 fichiers passés (11/11 tests : `dragEntity`, `stageEval`, `motionPatterns`, `imageSequencer`), **`tests/lib/videoReview.test.ts` échoue au chargement (0 test exécuté)** avec `ReferenceError: window is not defined` dans `src/lib/ipc.ts:51:40` (`new BridgeClient()` instancié à l'import du module `src/lib/ipc.ts:345:23`). Chaîne d'import : `tests/lib/videoReview.test.ts:2` → `src/lib/videoReviewActions.ts` → `src/lib/videoReviewRpc.ts` / `src/lib/state.svelte` / `src/lib/studio.svelte` → `src/lib/ipc.ts`. |
| `pnpm --dir frontend/desktop-ui lint:ts` | **0 erreur**, 140 warnings, 21 infos sur 192 fichiers (656 ms). Sur le périmètre `videoReview*` / `studio-video-review.css` (4 fichiers : `videoReviewUiLogic.ts`, `videoReviewActions.ts`, `videoReviewStore.svelte.ts`, `studio-video-review.css`) : **0 erreur**, **5 warnings `lint/style/noDescendingSpecificity`** dans `src/styles/studio-video-review.css` (lignes 176, 844, 845, 846, 1005 : `:disabled` placé après `:hover:not(:disabled)`). Aucun diagnostic sur les 3 fichiers TS. |
| `cargo test --manifest-path backend/desktop/Cargo.toml video_review` | **5 passés, 0 échec** (`ui_bridge::studio_video_review::tests::*`, `perf3_canvas_timelines_and_video_review_budgets`, 0.01 s). |
| `cargo build --manifest-path backend/desktop/Cargo.toml` | **OK** (`Finished dev profile` en 32.16 s). Binaire debug régénéré à **23:35:35**, embarquant le dernier `frontend/desktop-ui/dist/index.html` du **23:05:47**. |

## Verdict post-v1.288.2

**EN ATTENTE (1 régression de test UI + revue visuelle WebView2 toujours en attente).**

- La nouvelle suite `tests/lib/videoReview.test.ts` ne s'exécute pas en environnement Vitest Node car `src/lib/ipc.ts:51` accède à `window.location.search` lors de l'initialisation eager du singleton `bridge` (`ipc.ts:345`). Correctif minimal recommandé : soit mocker `../../src/lib/ipc` (ou `window.location`) en tête de `tests/lib/videoReview.test.ts`, soit garder `typeof window !== 'undefined'` dans le constructeur de `BridgeClient`.
- Les 5 warnings Biome CSS (`noDescendingSpecificity`) sont mineurs et faciles à solder en plaçant les règles `:disabled` avant `:hover:not(:disabled)`.
- Le commit reste en attente, avec `VideoReviewTransportBar.svelte` et `videoReviewUiLogic.ts` toujours non suivis (`??`).
