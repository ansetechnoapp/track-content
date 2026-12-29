# Avis Critique Local — Conflits Clavier & Saisie dans `ChatInlineComposer.svelte`

- **Date :** 2026-12-29
- **Mode exécuté :** Lecture seule stricte (0 modification de code source, 0 build/test `cargo`/`pnpm`, 0 `git commit`).
- **Référentiel :** `backend/desktop/docs/architecture-review/CHAT-INPUT-CONFLICT-CLOUD-BRIEF.md`.
- **Conclusion courte :** **0 cause côté Rust / Win32 / WebView2 / CEF.** Le problème est **100 % frontend (Svelte/TS/CSS)** : des écouteurs globaux sans garde `isContentEditable` + absence de `stopPropagation()` dans le compositeur + héritage de `user-select: none` + plusieurs bugs structurels de `contenteditable` / `removeEntity()` / `AppContextMenu` qui dégradent le curseur, le collage, le `Shift+Enter` et `Ctrl+Z`.

---

## 0. Verdict global (ce que le Cloud a bien vu vs ce qu'il a raté)

### Ce que le Cloud a bien vu (confirmé dans le code)
1. **`timelineShortcuts.ts:102`** (monté via `<svelte:window onkeydown>` dans `StudioTimelineStrip.svelte:225`) : filtre uniquement `INPUT` / `TEXTAREA` / `SELECT` sans `isContentEditable`. Confisque bien les **17 lettres** (`a, b, d, f, i, j, k, l, m, n, o, p, q, s, v, w, x`) + `Space` + `Arrow*` + `Home/End` + `Backspace/Delete` + `Ctrl+A/C/X/V/Z/Y/B/S/D/G` + `+/-/[/]`. C'est **la cause n°1** des symptômes observés en vidéo.
2. **`MotionDopeSheetPanel.svelte:269-279`** (`<svelte:window onkeydown>`) : pas de garde `isContentEditable` (`Delete`/`Backspace` suppriment les keyframes sélectionnées).
3. **`MotionVectorCanvasOverlay.svelte:255-320`** (`<svelte:window onkeydown>`) : pas de garde `isContentEditable` (`Enter`/`Backspace`/`Delete`/`Escape` valident ou suppriment des nœuds vectoriels).
4. **Bug mathématique du curseur dans `ChatInlineComposer.svelte:497`** : `Math.min(text.length, Math.max(savedCaretOffset, text.length))` vaut **toujours `text.length`**.
5. **Absence d'isolation (`stopPropagation`) et de garde `event.isComposing`** dans `ChatInlineComposer.svelte:363-416`.
6. **Absence de normalisation `\u00A0` → `' '`** dans `serializeNode()` (`ChatInlineComposer.svelte:117-137`).
7. **Menu clic droit (`App.svelte:152-170`)** : *Coller* n'implémente que `HTMLInputElement` / `HTMLTextAreaElement` (no-op sur `contenteditable`).
8. **Les 4 écouteurs `<svelte:window>` uniquement sur `Escape`** (`StudioAgentDiffBar.svelte:66`, `ReferenceSlotCard.svelte:105`, `PreviewHeaderBar.svelte:211`, `PreviewTransportBar.svelte:144`) ne volent aucune touche de saisie.

### Corrections / contradictions du diagnostic préliminaire du Cloud
1. **Faux positifs de portée DOM (`VisualsStoryboardView.svelte` et `VisualsStoryboardAnimatic.svelte`) :**
   - Contrairement à ce que suggère le brief, **ni l'un ni l'autre n'est un `<svelte:window>`**.
   - `VisualsStoryboardView.svelte:112` attache `onkeydown` sur `<div class="sb-root" tabindex="-1">`, et `VisualsStoryboardAnimatic.svelte:141` sur `<div class="sb-modal-scrim" tabindex="-1">`.
   - Or, dans `App.svelte:471-515`, `<main class="central-stage">` (qui contient les vues Studio) est un **frère** de `<AsyncView loader={loadWorkPanel} />` (pas un ancêtre). Les frappes dans `ChatInlineComposer.svelte` ne remontent **jamais** jusqu'à ces deux composants (ni jusqu'à `StudioTextAudioView`, `StudioAudioView`, `StudioVisualsView`). Ils méritent une garde `isEditableKeyboardTarget` par hygiène si un champ éditable y est ajouté un jour, mais ne causent **pas** la panne du Chat.

### Angles morts majeurs ratés par le Cloud
1. **4e écouteur `<svelte:window>` critique manquant : `GovernanceDecisionInbox.svelte:188-226`.**
   - `inField` (`ligne 194`) ne vérifie que `input | textarea | select` (sans `isContentEditable`).
   - Sur l'écran **Gouvernance** (mode non compact) avec une décision en attente, taper **`1`..`9`**, **`ArrowUp`**, **`ArrowDown`** dans le Chat sélectionne d'autres cartes/options !
   - De plus, `Ctrl+Enter` (`ligne 196-202`) est exécuté **avant** `if (inField) return;` (`ligne 204`) — il soumet donc la décision même depuis un champ texte/`contenteditable` !
2. **`user-select: none` hérité par `.lc-inline-editor` (`tokens.css:192,201` + `local-chat.css:580`).**
   - `html, body` impose `user-select: none;` (`tokens.css:179-192`).
   - `tokens.css:200-202` ne rétablit `user-select: text;` que sur `input, textarea` — **pas sur `[contenteditable]`**.
   - `.lc-inline-editor` (`local-chat.css:580`) ne redéclare pas `user-select: text;` (seul `.lc-inline-pill` force `user-select: none;` à la ligne `620`). Sous Chromium/WebView2, cela perturbe la sélection souris, le placement du curseur et `Ctrl+A`.
3. **Destruction des retours à la ligne et re-render destructif dans `localChat.svelte.ts:664-674` (`removeEntity`).**
   - Lors de `Backspace`/`Delete` sur une pilule (`ChatInlineComposer.svelte:387-388, 414-415`), `syncFromDom()` appelle `setDraftText(next)` (qui retire déjà le token et l'entité), puis `onRemoveEntity()` exécute **inconditionnellement** `.replace(/\s{2,}/g, ' ').trimStart()` (`localChat.svelte.ts:668-671`). Comme `\s` capture `\n`, cela **écrase les sauts de ligne et doubles espaces** de tout le brouillon, déclenche `text !== lastRenderedText` dans le `$effect`, détruit le DOM via `editorEl.replaceChildren(frag)` et projette le curseur à la fin (`ligne 497`). Même effet au clic sur `×` d'une pilule (`ligne 354`).
4. **Bug `Shift+Enter` / sentinelle `<br>` et wrappers `<div>`/`<p>` sous Chromium/WebView2 (`ChatInlineComposer.svelte:117-279, 296-303`).**
   - `serializeEditor()` (`ligne 150`) ne saute le dernier `<br>` que si `raw.length === 0`. Quand Chromium insère `<br><br>` après `Shift+Enter` derrière du texte, il sérialise `"\n\n"` au lieu de `"\n"`.
   - Inversement, `renderDraftIntoEditor()` (`lignes 296-303`) n'émet qu'**un seul** `<br>` final pour un brouillon finissant par `\n`, ce qui rend la dernière ligne vide non sélectionnable/invisible sous Chromium.
   - `offsetBeforePoint()` (`lignes 164-213`) et `placeCaretAtDraftOffset()` (`lignes 244-279`) ignorent les `\n` implicites des wrappers `DIV`/`P` créés par Chromium.
5. **Perte du `Range` / focus au clic droit dans `AppContextMenu.svelte:43-51` + actions manquantes.**
   - Cliquer sur un `<button>` du menu déplace le focus hors de `contenteditable` (aucun `onpointerdown`/`onmousedown` `preventDefault()`), puis `item.action()` s'exécute après `close()` et de manière asynchrone (`navigator.clipboard.readText().then(...)`). Même en ajoutant une branche `contenteditable` à *Coller*, il faut **sauvegarder le `Range` lors du `contextmenu`** et restaurer `editable.focus()` + `Range` avant d'insérer (et émettre `input` / utiliser `execCommand('insertText')`).
6. **`contenteditable="true"` autorise le rich-text (`Ctrl+B` / `Ctrl+I` / `Ctrl+U`) + `replaceChildren()` détruit la pile `Ctrl+Z`.**
   - Sans `contenteditable="plaintext-only"` (ou blocage explicite), Chromium applique `<b>`, `<i>`, `<u>` dans l'éditeur (et pendant ce temps `timelineShortcuts.ts:227` coupe aussi le clip à la tête de lecture sur `Ctrl+B` !).
   - `editorEl.replaceChildren(frag)` (`ligne 320`) et `range.insertNode(frag)` (`handlePaste`, `ligne 453`) cassent la pile native Undo/Redo de Chromium.
7. **AZERTY / `AltGr` dans `timelineShortcuts.ts` et `App.svelte:316-322`.**
   - De nombreuses branches `ctrl` / `alt` dans `timelineShortcuts.ts` (lignes `115, 118, 124, 168, 171, 204, 207, 213, 219, 222, 227-235, 273, 276, 279-290`) n'excluent pas `AltGr` (`ctrlKey && altKey` ou `getModifierState('AltGraph')`). Sur AZERTY, `[` et `]` exigent `AltGr` (rendant le trim `[` / `]` de la ligne `136` inutilisable en prime).
   - `App.svelte:316-322` (blocage zoom `Ctrl +/-/=/_/0`) n'exclut pas `!event.altKey` / `AltGraph`.
8. **Course au démarrage à froid dans `localChat.svelte.ts:556-557`.**
   - Si l'utilisateur commence à taper avant que `chat.threads.list` ne réponde (`activeThreadId === null`), `loadThreads()` appelle `selectThread(threads[0].threadId)` et **écrase silencieusement** le `draftText` en cours de frappe.
9. **Collision potentielle de tokens (`dragEntity.ts:87`).**
   - `buildEntityToken()` tronque `cleanId` à 32 caractères (`.slice(0, 32)`), ce qui peut fusionner deux entités partageant un même préfixe long. (Hors cause principale de la frappe, mais impacte les pilules.)
10. **Contrôle `event.target` pour `Node.TEXT_NODE` et enfants `contenteditable="false"`.**
    - Tous les écouteurs qui existent déjà avec `target.isContentEditable` ne résolvent pas `target instanceof Element ? target : target?.parentElement` ni `.closest('[contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]')` (utile notamment quand le curseur ou un clic touche un `TEXT_NODE` ou une pilule interne `.lc-inline-pill` / bouton `×`).

---

## 1. Inventaire exhaustif des écouteurs clavier Frontend & Backend

### A. Frontend — Écouteurs globaux (`<svelte:window>`, `window.addEventListener`, `document.addEventListener`)

Recherche effectuée sur tout `frontend/desktop-ui/src/` (`keydown`, `keyup`, `keypress`, `beforeinput`, `compositionstart`, `compositionend`, `svelte:window`, `document.addEventListener`). **Aucun écouteur clavier sur `document`** (`document.addEventListener` ne sert qu'à `play` et `visibilitychange` : `GovernanceAudioProof.svelte:51`, `VoiceTakeBinPanel.svelte:155`, `ipc.ts:178`, `studioLiveSync.svelte.ts:63`).

#### A.1. Écouteurs globaux **BUGGÉS** (peuvent intercepter des touches tapées dans `ChatInlineComposer.svelte`)

| Fichier:ligne | Mécanisme (phase) | Garde actuelle | Touches interceptées | Impact réel sur le Chat |
|---|---|---|---|---|
| `components/studio/timeline/timelineShortcuts.ts:102` (via `StudioTimelineStrip.svelte:225`) | `<svelte:window onkeydown>` (bulle) | `INPUT`/`TEXTAREA`/`SELECT` only | `Space`, `a,b,d,f,i,j,k,l,m,n,o,p,q,s,v,w,x`, `Shift+M/Z/I/O`, `Arrow*`, `Home/End`, `Backspace/Delete`, `Ctrl+A/C/X/V/Z/Y/B/S/D/G`, `Alt+Arrow/X`, `+/-/=/[/]` | **CRITIQUE** — actif sur Montage, Rythme, Comparaison, Conception d'image, Code & Artefacts et Motion (`tracks`). Cause directe de la vidéo utilisateur. |
| `components/governance/GovernanceDecisionInbox.svelte:188-226` | `<svelte:window onkeydown>` (bulle) | `input`/`textarea`/`select` only **et après `Ctrl+Enter`** | `Ctrl+Enter` (toujours), `ArrowUp`, `ArrowDown`, `1..9` | **ÉLEVÉ** — **raté par le Cloud**. Actif sur l'écran Gouvernance (mode non compact) avec décision en attente. |
| `components/studio/motion-workspace/MotionDopeSheetPanel.svelte:269-279` | `<svelte:window onkeydown>` (bulle) | `INPUT`/`SELECT`/`TEXTAREA` only | `Delete`, `Backspace` | **ÉLEVÉ** — actif sur Studio → Timeline en mode `dopesheet`. |
| `components/studio/motion-workspace/MotionVectorCanvasOverlay.svelte:255-320` | `<svelte:window onkeydown>` (bulle) | `INPUT`/`TEXTAREA`/`SELECT` only | `Enter`, `Backspace`, `Delete`, `Escape` | **ÉLEVÉ** — actif sur Studio → Timeline quand `isVectorOverlayActive`. |

#### A.2. Écouteurs globaux déjà gardés par `isContentEditable` (à durcir avec `isEditableKeyboardTarget` + `isComposing`)

| Fichier:ligne | Mécanisme (phase) | Garde actuelle | Touches | Note |
|---|---|---|---|---|
| `App.svelte:316-439` | `window.addEventListener('keydown')` (bulle) | `target.isContentEditable` (l. 362) | `Ctrl +/-/=/_/0` (zoom, **sans `!altKey`**), `Ctrl+J`, `Ctrl+Maj+J`, `Ctrl+K`, `Ctrl+T/W` (Navigateur), `Ctrl+Maj+1..5/B/E/S`, `Escape` | Détail complet en Section 3. |
| `components/studio/motion-workspace/StudioMotionWorkspace.svelte:110-199` | `<svelte:window onkeydown>` (bulle) | `target.isContentEditable` (l. 116) | `Ctrl+Z/Y`, `Escape`, `Alt+W`, `Alt+1..8`, `Shift+F3`, `F9`, `u`, `t`, `g` | `if (e.altKey)` (l. 142) sans garde `AltGr` hors champ éditable. |
| `components/studio/preview/ExpandedPreviewScrubber.svelte:61,113` | `window.addEventListener('keydown', ..., true)` (**capture**) | `target?.isContentEditable` (l. 61) | `Escape`, `Space`, `ArrowLeft/Right`, `Home/End`, `j/k/l`, `Shift+M` | Actif uniquement quand `studio.expandedPreviewOpen` est vrai (`App.svelte:535`). Phase capture ! |
| `components/studio/video-review/StudioVideoReviewView.svelte:73,196` | `window.addEventListener('keydown')` (bulle) | `element.isContentEditable` (l. 73) | `Space`, `Home/End`, `ArrowLeft/Right`, `c`, `Escape`, `f`, `m`, `j/k/l`, `1..5`, `i`, `o` | Exclut `ctrl/meta/alt` (l. 78). À aligner sur le helper partagé. |
| `components/studio/audio/VoiceTakeBinPanel.svelte:384,395` | `<svelte:window onkeydown>` (bulle) | `el.isContentEditable` (l. 384) | `1..9` | Actif seulement si `compareOpen && rootEl?.offsetParent`. |

#### A.3. Écouteurs globaux sans conflit sur les touches de frappe (uniquement `Escape`, `Tab` modal ou drag actif)

- **Drag actif uniquement (capture `true`, `Escape` seul) :** `PreviewTransformOverlay.svelte:239, 353, 433` (`startMoveDrag`, `startHandleResize`, `startRotateDrag`).
- **Focus-trap modal (`Tab` uniquement quand lecteur Radar ouvert) :** `CreatorsVideoPlayerModal.svelte:103`.
- **`Escape` uniquement :**
  - `WorkPanelChatView.svelte:180-187`
  - `ChatModelPicker.svelte:93-98`
  - `ChatQuotaPopover.svelte:62-67`
  - `PlannerNodeInspector.svelte:118`
  - `CreatorsRadarManageDrawer.svelte:53`
  - `ConnectionGuidePopover.svelte:15`
  - `ReferenceSlotCard.svelte:105`
  - `StudioAgentDiffBar.svelte:66`
  - `AudioMixerConsole.svelte:74-75`
  - `VoiceLabModal.svelte:87-88`
  - `CodeArtefactsPurgeModal.svelte:7-8`
  - `FrameReviewFeedSimulatorModal.svelte:127-128`
  - `PreviewHeaderBar.svelte:211`
  - `PreviewPickingHud.svelte:136`
  - `PreviewTransportBar.svelte:144`
  - `StudioChronologiesStrip.svelte:20-27`
  - `TimelineChronologiesBar.svelte:162-172`
  - `VisualsTimeline.svelte:95`
  - `lib/dragEntity.ts:285` (`if (ev.key === 'Escape' && activeCanvasDrag)`)
  - `lib/tooltip.ts:66` (`if (e.key === 'Escape') hideTooltip()`)
- **Non-clavier (`<svelte:window>` sans `onkeydown`) :** `StudioComparisonView.svelte:110` (`onblur`), `StudioMontageView.svelte:285` (`onpointer*`/`onblur`), `CreatorsVideoPlayerModal.svelte:220` (`onmessage`).

*(Note IME : aucun des écouteurs `Escape` ci-dessus ne vérifie `event.isComposing`, ce qui peut fermer un popover si l'utilisateur appuie sur `Échap` pour annuler une composition IME.)*

### B. Frontend — Écouteurs sur conteneurs locaux (`onkeydown` / `onkeyup`, **non ancêtres** de `WorkPanel`)

Vérifié dans `App.svelte:469-515` : `<AsyncView loader={loadWorkPanel} />` est un **frère** de `<main class="central-stage">`. Les écouteurs ci-dessous **ne reçoivent pas** les frappes venant de `ChatInlineComposer.svelte` :
- **Sans `isContentEditable` (à corriger par hygiène uniquement, hors cause Chat) :**
  - `VisualsStoryboardView.svelte:81-112` (`<div class="sb-root">`, `Escape/Enter/ArrowLeft/ArrowRight/v/c`)
  - `VisualsStoryboardAnimatic.svelte:103-141` (`<div class="sb-modal-scrim">`, `Space/Escape/c/v/ArrowLeft/ArrowRight`)
- **Déjà avec `isContentEditable` :**
  - `StudioTextAudioView.svelte:132,161` (`Ctrl+Z/Y` exécutés **avant** `if (editable) return;`, `s`, `Delete/Backspace`)
  - `StudioAudioView.svelte:130,170` (`Ctrl+Z/Y` exécutés **avant** `if (editable) return;`, `Enter`, `Delete/Backspace`, `Space`)
  - `StudioVisualsView.svelte:160,195` (`if (editable) return;` avant `Ctrl+Z/Y`, `Space`, `s`, `Delete/Backspace`)
- **Strictement locaux (inputs, boutons, séparateurs, menus, cartes) :**
  - `Sidebar.svelte:295`, `Tabstrip.svelte:36`, `WorkPanelDossier.svelte:259` (`users.md` textarea), `NavigatorRail.svelte:434`, `ChatModelPicker.svelte:95`, `ChatQuotaPopover.svelte:64`, `ScrubNumber.svelte:171,183`, `GovernanceDecisionInbox.svelte:295`, `GovernanceRulesPanel.svelte:172`, `CommandPaletteModal.svelte:475`, `PlannerAudiencePanel.svelte:230`, `PlannerCanvasStage.svelte:226,311`, `PlannerChannelPlanView.svelte:312`, `PlannerStepCard.svelte:122`, `CreatorsRadarManageDrawer.svelte:131`, `AgentScriptsCatalog.svelte:94`, `LibraryDrawer.svelte:91`, `StudioCaptionsPanel.svelte:350`, `StudioComparisonView.svelte:329,374`, `StudioMontageView.svelte:587` (séparateur de redimensionnement, pas le conteneur racine), `TabMediaSubprojects.svelte:59`, `TabSequences.svelte:122,155,212`, `ZoneLockShield.svelte:86`, `AudioSourcesTab.svelte:83,179`, `VoiceTakeCard.svelte:275`, `CodeArtefactsPurgeModal.svelte:18`, `FrameDesignCanvasStage.svelte:322,341`, `FrameDesignLayersPanel.svelte:114`, `FrameDesignStudioWorkspace.svelte:137`, `FrameReviewCommentsSection.svelte:108`, `StudioFrameReviewView.svelte:350,373`, `MotionActionBarsTimeline.svelte:308`, `MotionStageCastPanel.svelte:170,215`, `PreviewRetouchAsk.svelte:52`, `PreviewTransformOverlay.svelte:564`, `PreviewTransportBar.svelte:156`, `StudioChronologiesStrip.svelte:43,116`, `TimelineChronologiesBar.svelte:232`, `TimelineModals.svelte:80`, `TimelineTrackHeaders.svelte:146,200`, `VideoReviewCommentsPanel.svelte:381`, `VideoReviewCompareViewport.svelte:259`, `VideoReviewScrubber.svelte:98`, `VideoReviewStage.svelte:514`, `TextScriptTab.svelte:133` (`onkeyup`), `ChatInlineComposer.svelte:526-527` (`onkeydown`/`onkeyup`).

### C. Backend — Rust / Win32 / `tao` / `wry` (WebView2) / CEF

Recherche exhaustive sur `backend/desktop/src/` et `backend/desktop/browser-runtime/` :
- **`backend/desktop/src/ui_v2/mod.rs:157-205`** : la boucle `tao` ne traite que `CloseRequested`, `Resized`, `ScaleFactorChanged`, `ThemeChanged`, `Focused`, `NewEvents`, `UserEvent`. **Zéro** `KeyboardInput`, `ReceivedCharacter`, `Ime`, `RegisterHotKey`, `TranslateAccelerator` ou `SetWindowSubclass`.
- **`backend/desktop/src/ui_v2/mod.rs:355-370`** : `wry::WebViewBuilder` configure uniquement `url`, `bounds`, `background_color`, `with_hotkeys_zoom(true)` (`ligne 363`), `with_devtools(cfg!(debug_assertions))`. Note mineure : `with_hotkeys_zoom(true)` peut être passé à `false` pour être cohérent avec le blocage zoom JS d'`App.svelte:316-322` (aucun rapport avec les lettres manquantes).
- **`backend/desktop/src/ui_v2/mod.rs:307-319`** (`relay_shell_shortcuts`) : appelle `view.focus()` uniquement quand CEF émet un des 4 `ShellShortcut` (`Ctrl+K`, `Ctrl+Maj+E`, `Ctrl+Maj+B`, `Ctrl+Maj+S`). Jamais déclenché pendant la frappe dans le Chat.
- **`backend/desktop/src/ui_v2/cef_compositor.rs:429-435`** : modifie uniquement `WS_CLIPSIBLINGS | WS_CLIPCHILDREN` et `SetWindowRgn`. Zéro manipulation clavier ou focus.
- **`backend/desktop/src/ui_v2/webview_memory_guard.rs:109-120`** : ne s'active qu'après 30 s d'inactivité **si `!window_focused && !busy`**.
- **`backend/desktop/browser-runtime/src/keyboard_relay.rs:101-161` & `native_window_guard.rs:126, 515-794`** : strictement isolés sur le thread UI de CEF (`GetCurrentThreadId()`) et les HWNDs Chrome ; `keyboard_relay.rs:114` protège déjà AZERTY/AltGr (`if !ctrl || alt || altgr || meta`) et `focus_on_editable_field`. Aucun message `WM_KEY*` / `WM_CHAR` intercepté dans `window_proc`.
- **`backend/desktop/src/ui_bridge/local_chat.rs:158-176` & `backend/desktop/src/local_chat/store.rs:455-469`** : `chat.threads.save_draft` fait un simple `UPDATE chat_threads` SQLite et n'émet aucun événement push susceptible de reboucler sur `draftText`.
- **`backend/desktop/src/sites/workspace_routing.rs:111-116`** : WebView2 secondaire legacy (`sites`), non utilisé pour le Shell UI v2.

**Verdict backend : propre (0 conflit clavier natif).**

### D. Détail crucial sur `event.target` et `isContentEditable`

Utiliser un seul helper partagé `isEditableKeyboardTarget(target: EventTarget | null): boolean` :
- Si `target` est un `Node.TEXT_NODE` (ou autre `Node` non-`Element`), remonter à `target.parentElement` — car `Text.prototype.isContentEditable` est `undefined`.
- Tester `el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT'`.
- Tester `el.isContentEditable || Boolean(el.closest('[contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]'))` — couvre aussi les enfants non éditables internes (`.lc-inline-pill` avec `contentEditable = 'false'` et son bouton `×` à `ChatInlineComposer.svelte:92-108`) ainsi que `contenteditable="plaintext-only"`.
- Prévoir en complément dans chaque raccourci global la garde `event.isComposing || event.keyCode === 229` (touches mortes AZERTY / IME).

---

## 2. Bugs subtils trouvés dans `ChatInlineComposer.svelte` / `localChat.svelte.ts` / CSS (WebView2, curseur, `Shift+Enter`, AZERTY/AltGr)

| # | Sévérité | Fichier:ligne | Bug exact & mécanisme WebView2 / Svelte 5 |
|---|---|---|---|
| 1 | **Critique** | `ChatInlineComposer.svelte:497` | `const desiredCaret = wasFocused ? Math.min(text.length, Math.max(savedCaretOffset, text.length)) : undefined;` — vaut **toujours `text.length`** dès que le `$effect` se déclenche en cours d'édition (ex. après `removeEntity`, insertion de pilule, divergence DOM). Correctif : `Math.min(savedCaretOffset, text.length)`. |
| 2 | **Critique** | `ChatInlineComposer.svelte:363-416` | `handleKeydown` n'appelle **ni** `if (event.isComposing || event.keyCode === 229) return;` (un `Enter` de validation IME soumet le message !) **ni** `event.stopPropagation()` sur les touches de saisie (tout remonte vers `timelineShortcuts`, `GovernanceDecisionInbox`, `MotionDopeSheetPanel`, `MotionVectorCanvasOverlay`). Doit laisser passer uniquement `Ctrl+J`, `Ctrl+Maj+J`, `Ctrl+K`, `Escape` (hors composition IME). |
| 3 | **Élevée** | `tokens.css:179-202` + `local-chat.css:580` | `html, body` applique `user-select: none;` (`tokens.css:192`) et `tokens.css:201` ne rétablit `user-select: text;` que pour `input, textarea`. `.lc-inline-editor` hérite de `user-select: none;`, ce qui dégrade la sélection souris, le `Ctrl+A` et le placement de curseur sous WebView2. |
| 4 | **Élevée** | `localChat.svelte.ts:664-674` + `ChatInlineComposer.svelte:354,387-388,414-415` | Sur `Backspace`/`Delete` devant/derrière une pilule, `syncFromDom()` appelle `setDraftText(next)` (retire déjà token + entité), puis `onRemoveEntity()` exécute **quand même** `.replace(/\s{2,}/g, ' ').trimStart()`. `\s` capture **`\n`** : tous les sauts de ligne et espaces multiples du brouillon sont écrasés, `text !== lastRenderedText` déclenche le `$effect` → `replaceChildren(frag)` → curseur sauté en fin de texte. Même perte de `\n` au clic sur `×` d'une pilule. |
| 5 | **Élevée** | `ChatInlineComposer.svelte:117-162, 296-303` | **`Shift+Enter` et sentinelle `<br>` Chromium :** quand l'utilisateur tape `Shift+Enter` après `"a"`, Chromium insère `<br><br>`. `serializeEditor()` (`l. 150`) ne saute le `<br>` final que si `raw.length === 0` → renvoie `"a\n\n"`. À l'inverse, si un brouillon `"a\n"` est re-rendu par `renderDraftIntoEditor()`, un seul `<br>` terminal est inséré, ce qui rend la 2e ligne vide effondrée/inaccessible au curseur sous WebView2. |
| 6 | **Élevée** | `ChatInlineComposer.svelte:133-135, 164-213, 244-279, 369-415` | **Wrappers `<div>`/`<p>` créés par Chromium** (collage, retours ligne, éditions successives) : `serializeNode()` émet `\n`, mais `offsetBeforePoint()` ne compte pas ce `\n` (+1 de dérive par ligne), `placeCaretAtDraftOffset()` ignore les enfants `DIV`/`P` (`tokenLen = 0` → curseur projeté en début ou fin), et `handleKeydown` (`Backspace`/`Delete` pilule) ne cherche la pilule que dans `editorEl` / `TEXT_NODE` immédiat. |
| 7 | **Moyenne** | `ChatInlineComposer.svelte:119, 173, 184, 253, 438` | `serializeNode()` ne normalise pas `\u00A0` (`&nbsp;`) en `' '`. `handlePaste()` ne normalise ni `\r` isolé ni `\u00A0` ni `\u200B`. `placeCaretAtDraftOffset()` (`l. 253`) lit `nodeValue.length` brut alors que `offsetBeforePoint()` retire `\u200B`. |
| 8 | **Moyenne** | `ChatInlineComposer.svelte:320, 453, 515` | `contenteditable="true"` laisse Chromium exécuter `Ctrl+B`/`Ctrl+I`/`Ctrl+U` (balises `<b>`/`<i>`/`<u>` parasites). Passer à `contenteditable="plaintext-only"` (ou bloquer `b/i/u` dans `keydown`) évite cela tout en gardant `<span contenteditable="false">` pour les pilules sous Chromium/WebView2. De plus, `replaceChildren(frag)` (`l. 320`) et `range.insertNode(frag)` (`l. 453`) détruisent la pile native Undo/Redo (`Ctrl+Z`). |
| 9 | **Moyenne** | `localChat.svelte.ts:556-557` | **Race au démarrage à froid :** tant que `activeThreadId === null` avant la réponse de `chat.threads.list`, taper dans le champ est écrasé par `await this.selectThread(this.threads[0].threadId)`. |
| 10 | **Faible** | `localChat.svelte.ts:654` & `WorkPanelChatView.svelte:165` | Ternaire mort `padR = after.length > 0 && !/^\s/.test(after) ? ' ' : ' '`. Dans `WorkPanelChatView.svelte:165`, `handleComposerDrop` (fallback) appelle `focusEnd()` même si l'entité est insérée à `caret`. `dragEntity.ts:87` tronque `cleanId` à 32 caractères (collision de tokens si deux IDs longs ont le même préfixe). |

### Vérification `focusComposerSeq` / `setDraftText` / `scheduleDraftSave`
- `focusComposerSeq` (`localChat.svelte.ts:137, 237, 453, 612, 836`) n'est **jamais** incrémenté pendant la frappe normale (uniquement à l'insertion externe d'entité, `forkThreadWithSummary`, `createNewThread`, `sendActiveStudioSelectionToChat`).
- `setDraftText()` (`localChat.svelte.ts:676-685`) et `scheduleDraftSave()` ne volent pas le focus et n'induisent aucune boucle serveur (confirmé côté Rust : `save_draft` ne pousse aucun événement).

### Décision d'architecture sur l'éditeur
- **Le durcissement de `ChatInlineComposer.svelte` + helper global `isEditableKeyboardTarget()` SUFFIT** (pas besoin de remplacer le composant ni de revenir à un `<textarea>` qui casserait les pilules inline).
- Condition impérative : traiter ensemble les 5 piliers (1) garde `isEditableKeyboardTarget` + `isComposing` sur tous les écouteurs globaux et `stopPropagation()` dans le compositeur, (2) `user-select: text` sur `[contenteditable]`/`.lc-inline-editor`, (3) correction `desiredCaret` + suppression de `.replace(/\s{2,}/g, ' ')` sur `removeEntity()` quand le token est déjà retiré, (4) gestion propre `contenteditable="plaintext-only"` + `\u00A0` + sentinelle `<br>` + `DIV`/`P`, (5) sauvegarde du `Range` pour le menu clic droit.
- Un détail d'implémentation évite toute boucle réactive résiduelle : lors d'une modification interne (`handleInput` / `handlePaste` / `Backspace` pilule), garder `lastRenderedText === next` **et** `lastRenderedEntitySig` synchronisés avec les nouvelles entités conservées, afin que le `$effect` ne rappelle jamais `replaceChildren()` pendant la frappe.

---

## 3. Audit `App.svelte` (raccourcis globaux & menu clic droit)

### A. Raccourcis globaux (`App.svelte:316-433`)
- **`lignes 316-322` (blocage zoom `Ctrl +/-/=/_/0`) :** exécuté **avant** `isEditable` et **sans `!event.altKey` ni garde `AltGraph`**. Sur AZERTY Windows, `AltGr+0` (`@`), `AltGr+=` (`}`), `AltGr+-`/`_` produisent `ctrlKey && altKey` (avec `event.key` traduit en `@`, `}`, `\`, mais ajouter `!event.altKey && !event.getModifierState('AltGraph')` blinde tous les layouts/séquences).
- **`lignes 335-338` (`Ctrl+J`), `340-348` (`Ctrl+Maj+J`), `350-353` (`Ctrl+K`) :** intentionnels même depuis le Chat (`!event.altKey` déjà présent). Ajouter `!event.isComposing && !event.getModifierState('AltGraph')` par cohérence avec `keyboard_relay.rs:114`.
- **`lignes 357-363` (`isEditable`) :** vérifie `target.tagName` et `target.isContentEditable`, mais pas `Node.TEXT_NODE` ni `.closest('[contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]')`.
- **`lignes 366-378` (`Ctrl+T` / `Ctrl+W`) :** protégés par `!isEditable` et `!event.altKey` (actifs uniquement sur `app.isBrowser`).
- **`lignes 381-402` (`Ctrl+Maj+1..5`, `B`, `E`, `S`) :** protégés par `!isEditable` et `!event.altKey`.
- **`Ctrl+Z` / `Ctrl+Y` :** non capturés par `App.svelte` (capturés par `timelineShortcuts.ts:204-212`, `StudioMotionWorkspace.svelte:125`, `StudioAudioView.svelte:135`, `StudioTextAudioView.svelte:137`, `StudioVisualsView.svelte:165`).
- **`lignes 405-432` (`Escape`) :** vérifie ni `event.isComposing` ni `event.defaultPrevented`. Ne ferme pas le `WorkPanel` ancré (`workspaceLayout.workPanelAsOverlay` uniquement).

### B. Menu contextuel clic droit (`App.svelte:128-235` & `AppContextMenu.svelte:43-51`)
1. **Sélecteur incomplet (`App.svelte:132`) :** `target?.closest('input, textarea, [contenteditable="true"]')` rate `[contenteditable=""]` et `[contenteditable="plaintext-only"]` (critique si l'on bascule `ChatInlineComposer` vers `plaintext-only` !).
2. **`Coller` non implémenté pour `contenteditable` (`App.svelte:152-170`) :** ne traite que `HTMLInputElement` / `HTMLTextAreaElement` via `setRangeText`.
3. **Actions manquantes pour champs éditables :** ni **`Couper` (`Ctrl+X`)**, ni **`Tout sélectionner` (`Ctrl+A`)**.
4. **Perte de focus & `Selection` (`AppContextMenu.svelte:43-51`) :** les boutons du menu ne font pas `onpointerdown={(e) => e.preventDefault()}`, donc cliquer sur *Coller* ou *Couper* enlève le focus du champ `contenteditable` et efface/déplace la `Selection` avant l'exécution asynchrone de `item.action()`. Il faut capturer `savedRange = sel.getRangeAt(0).cloneRange()` dans `handleGlobalContextMenu`, puis restaurer `editable.focus()` + `savedRange` avant d'insérer/couper (via `document.execCommand('insertText', false, normalized)` + repli `Range` + `new InputEvent('input', { bubbles: true })`).

---

## 4. Plan de correction final recommandé (liste exacte des fichiers et correctifs)

1. **`frontend/desktop-ui/src/lib/keyboardTarget.ts`** *(nouveau helper partagé, ~20 lignes)*
   - Exporter `isEditableKeyboardTarget(target: EventTarget | null): boolean` (gère `Node.TEXT_NODE` via `parentElement`, `INPUT`/`TEXTAREA`/`SELECT`, `isContentEditable` et `.closest('[contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]')`) et `isAltGrModified(event: KeyboardEvent): boolean` (`event.getModifierState?.('AltGraph') || (event.ctrlKey && event.altKey)`).
   - Exporter aussi `isImeComposing(event: KeyboardEvent): boolean` (`event.isComposing || event.keyCode === 229`).
2. **`frontend/desktop-ui/src/components/studio/timeline/timelineShortcuts.ts`** (`l. 101-294`)
   - Remplacer le filtre `tag` par `if (isEditableKeyboardTarget(event.target) || isImeComposing(event)) return;`.
   - Bloquer `AltGr` sur les branches `ctrl` / `alt` (l. `115, 118, 124, 168, 171, 204, 207, 213, 219, 222, 227-235, 273, 276, 279-290`) afin de respecter AZERTY.
3. **`frontend/desktop-ui/src/components/governance/GovernanceDecisionInbox.svelte`** (`l. 188-205`)
   - Utiliser `isEditableKeyboardTarget(event.target)` et déplacer le garde `inField` / `isImeComposing` **avant** le bloc `Ctrl+Enter` (`l. 196`) et avant `ArrowUp`/`ArrowDown`/`1..9`.
4. **`frontend/desktop-ui/src/components/studio/motion-workspace/MotionDopeSheetPanel.svelte`** (`l. 269-277`)
   - Remplacer le filtre `tagName` par `isEditableKeyboardTarget(e.target) || isImeComposing(e)`.
5. **`frontend/desktop-ui/src/components/studio/motion-workspace/MotionVectorCanvasOverlay.svelte`** (`l. 255-276`)
   - Remplacer le filtre `tagName` par `isEditableKeyboardTarget(e.target) || isImeComposing(e)`.
6. **Hygiène d'uniformisation des autres gardes `isContentEditable` :**
   - `StudioMotionWorkspace.svelte:110-145` (ajouter `!e.ctrlKey` / `!isAltGrModified(e)` sur `Alt+W`/`Alt+1..8`), `ExpandedPreviewScrubber.svelte:59-64`, `StudioVideoReviewView.svelte:70-79`, `VoiceTakeBinPanel.svelte:377-388`, `StudioAudioView.svelte:128-135`, `StudioTextAudioView.svelte:130-136`, `StudioVisualsView.svelte:156-164`, et par hygiène locale `VisualsStoryboardView.svelte:81-84` et `VisualsStoryboardAnimatic.svelte:103-106`.
7. **`frontend/desktop-ui/src/components/chat/ChatInlineComposer.svelte`**
   - Passer l'éditeur à `contenteditable="plaintext-only"` (`l. 515`) (vérifier visuellement la compatibilité avec `<span contenteditable="false">` sous WebView2 ; sinon bloquer `Ctrl+B/I/U` dans `handleKeydown`).
   - Ajouter `if (isImeComposing(event)) return;` en tête de `handleKeydown` (`l. 363`), et `event.stopPropagation()` sur toute touche de saisie normale (laisser passer `Ctrl+J`, `Ctrl+Maj+J`, `Ctrl+K`, `Escape`).
   - Corriger `desiredCaret` (`l. 497`) en `Math.min(savedCaretOffset, text.length)`.
   - Normaliser `\u00A0` → `' '` (et `\r\n`/`\r` → `\n`) dans `serializeNode()` et `handlePaste()`; aligner `\u200B` dans `placeCaretAtDraftOffset()`.
   - Gérer correctement les `<br>` sentinelles Chromium dans `serializeEditor()` (`l. 150`) et `renderDraftIntoEditor()` (`l. 296-303`) + gérer les wrappers `DIV`/`P` dans `offsetBeforePoint()`, `placeCaretAtDraftOffset()` et la suppression pilule (`Backspace`/`Delete`).
   - Dans `handleKeydown` (`l. 387-388, 414-415`), ne plus déclencher la double mutation destructive `syncFromDom()` + `onRemoveEntity()` (laisser un seul flux propre, avec `lastRenderedEntitySig` mis à jour).
   - Dans `handlePaste()` (`l. 426-462`), privilégier `document.execCommand('insertText', false, normalized)` (préserve la pile native `Ctrl+Z`) avec repli `Range` existant.
8. **`frontend/desktop-ui/src/lib/localChat.svelte.ts`**
   - `removeEntity()` (`l. 664-674`) : ne nettoyer les espaces que si `target.token` était **réellement** présent dans `this.draftText`, et utiliser `/[^\S\n]{2,}/g` (ne **jamais** écraser `\n` !).
   - `loadThreads()` (`l. 556-557`) : ne pas appeler `selectThread()` par défaut si l'utilisateur a déjà commencé à saisir (`this.draftText.length > 0 || this.draftEntities.length > 0`).
   - Corriger le ternaire mort `padR` (`l. 654`).
9. **`frontend/desktop-ui/src/styles/tokens.css:200-202` & `frontend/desktop-ui/src/styles/local-chat.css:580`**
   - Ajouter `[contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]` à `user-select: text;` dans `tokens.css:200` et `user-select: text;` sur `.lc-inline-editor` dans `local-chat.css:580`.
10. **`frontend/desktop-ui/src/App.svelte` & `frontend/desktop-ui/src/components/AppContextMenu.svelte`**
    - `App.svelte:132` : élargir le sélecteur à `[contenteditable="true"], [contenteditable=""], [contenteditable="plaintext-only"]`.
    - `App.svelte:137-170` : sauvegarder le `Range` courant à l'ouverture du menu ; implémenter `Couper`, `Copier`, `Coller` (`execCommand('insertText')` + repli `Range` + `InputEvent('input')`), et `Tout sélectionner` sur `contenteditable`.
    - `AppContextMenu.svelte:43` : ajouter `onpointerdown={(e) => e.preventDefault()}` pour éviter la perte de focus/sélection.
    - `App.svelte:316-322` : ajouter `!event.altKey && !isAltGrModified(event)` sur le blocage zoom.
    - `App.svelte:357-363` : remplacer `isEditable` par `isEditableKeyboardTarget(event.target)`.
    - `App.svelte:405` : ajouter `if (isImeComposing(event) || event.defaultPrevented) return;` avant `Escape`.
11. **Bonus mineur (hors cause saisie) :**
    - `backend/desktop/src/ui_v2/mod.rs:363` : `.with_hotkeys_zoom(false)` pour aligner WebView2 sur `App.svelte` (exige un rebuild Rust uniquement si retenu).
    - `frontend/desktop-ui/src/lib/dragEntity.ts:87` : éviter la collision de tokens quand `id.length > 32` (ex. suffixe court déterministe).
    - `frontend/desktop-ui/src/components/chat/WorkPanelChatView.svelte:165` : placer le curseur après le token déposé plutôt que `focusEnd()`.

### Checklist de vérification recommandée après correctif
*(Note : `frontend/desktop-ui/package.json` n'embarque ni `vitest` ni script `test` — uniquement `dev`, `build`, `check`. Des tests unitaires purs sur `keyboardTarget.ts`, `timelineShortcuts.ts` et le parseur/sérialiseur peuvent être lancés via `node --test` (Node 22), puis `pnpm --dir frontend/desktop-ui check` et `pnpm --dir frontend/desktop-ui build`, suivis d'une vérif manuelle dans WebView2.)*

- [ ] **Tests unitaires purs (`node --test`)** : `isEditableKeyboardTarget` sur `<input>`, `<textarea>`, `<select>`, `<div contenteditable="true|''|plaintext-only">`, `Node.TEXT_NODE` enfant, `<span contenteditable="false">` interne (`.lc-inline-pill`), `<button>` de suppression `×`, `<div>` ordinaire ; `handleTimelineKeyDown` et `isAltGrModified`.
- [ ] **Frappe Studio (Montage, Rythme, Comparaison, Motion tracks)** : taper `bonjour jnsioxdafklmpqvw` + `Espace` + flèches + `Début/Fin` + `Retour arrière` + `Suppr` → aucun toast *Aimantation (N)* / *Axe (S)*, aucune zone In/Out, aucune lecture/pause ni suppression de clip.
- [ ] **Frappe Gouvernance** : avec une décision à choix en attente, taper `123456789`, `ArrowUp/Down`, `Ctrl+Enter` → aucune sélection d'option ni soumission de carte.
- [ ] **Frappe Motion (`dopesheet` + outil plume/nœud actif)** : `Entrée`, `Retour arrière`, `Suppr` → aucune suppression de keyframe ni validation/suppression de tracé.
- [ ] **AZERTY français & IME** : `AltGr` (`@`, `#`, `{`, `}`, `[`, `]`, `|`, `\`, `~`, `€`), touches mortes (`^` + `e` → `ê`, `¨` + `i` → `ï`) et `Entrée` pendant composition IME (ne soumet pas le message).
- [ ] **Multi-lignes & édition au milieu** : `a`, `Shift+Enter`, `b`, déplacer le curseur entre `a` et `b`, taper du texte, coller un texte multi-ligne (`\r\n` et `\r`), vérifier absence de `\n\n` fantôme et absence de saut en fin de phrase.
- [ ] **Pilules inline** : insérer une pilule au milieu d'un texte multi-ligne, la supprimer avec `Backspace` / `Delete` / `×` → les `\n` restent intacts et le curseur reste au bon endroit.
- [ ] **Raccourcis d'édition & clic droit** : `Ctrl+A` (sélectionne le texte du Chat, pas les clips), `Ctrl+C`/`X`/`V`, `Ctrl+Z`/`Y` (annule/rétablit le texte, pas la timeline), clic droit *Couper* / *Copier* / *Coller* / *Tout sélectionner*.
- [ ] **Raccourcis Shell préservés** : `Ctrl+J`, `Ctrl+Maj+J`, `Ctrl+K` continuent de fonctionner depuis le Chat.
