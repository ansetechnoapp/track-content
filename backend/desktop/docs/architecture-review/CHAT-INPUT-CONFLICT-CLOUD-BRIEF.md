# Brief d'Investigation Cloud -> Agent Local — Conflits Clavier & Saisie Cassée dans le Champ Chat (`ChatInlineComposer.svelte`)

- **Date :** 2026-12-29
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base dépôt vérifiée :** `main` @ `97da2773` (après Lots Q1/Q2 + `tc_v1.225.0`).
- **Mode demandé à l'agent local :** **LECTURE SEULE + RECHERCHE EXHAUSTIVE + RAPPORT CRITIQUE** (0 modification de fichier source, 0 build/test `cargo`/`pnpm`, 0 `git commit` ; seul fichier à créer : `backend/desktop/docs/architecture-review/CHAT-INPUT-CONFLICT-LOCAL-OPINION.md`).

---

## 1. Situation observée (symptômes réels en vidéo utilisateur)

Dans le panneau droit du Studio (`WorkPanelChatView.svelte`), l'utilisateur ne parvient plus à taper normalement dans le champ de saisie du Chat (`ChatInlineComposer.svelte`, un `<div contenteditable="true" role="textbox">`).
Pendant la frappe :
- Des lettres ordinaires (`j`, `n`, `s`, `i`, `o`, `x`, `d`, etc.) **ne s'écrivent pas** et déclenchent des fonctionnalités du Studio (toast *Aimantation automatique (N)*, *Axe de prévisualisation (S)*, création/suppression de zone de travail In/Out, lecture vidéo avec `Espace`, etc.).
- L'expérience de saisie globale dans le champ est perturbée (curseur, suppression, collage, caractères manquants).

---

## 2. Diagnostic préliminaire du Cloud (à vérifier, compléter et contredire si besoin)

### A. Cause principale déjà repérée par le Cloud
Le remplacement du `<textarea>` par `<div contenteditable="true">` dans `ChatInlineComposer.svelte` a exposé tous les écouteurs clavier qui filtrent uniquement `INPUT` / `TEXTAREA` / `SELECT` **sans vérifier `isContentEditable`** (ni `.closest('[contenteditable="true"]')`) :
1. **`frontend/desktop-ui/src/components/studio/timeline/timelineShortcuts.ts:102`** (`StudioTimelineStrip.svelte:225` via `<svelte:window onkeydown>`) :
   - Confisque 17 lettres (`a, b, d, f, i, j, k, l, m, n, o, p, q, s, v, w, x`) + `Space` + `Arrow*` + `Home/End` + `Backspace/Delete` + `Ctrl+A/C/X/V/Z/Y` + `+/-/[/]`.
2. **4 autres écouteurs sans garde `isContentEditable` déjà repérés :**
   - `frontend/desktop-ui/src/components/studio/motion-workspace/MotionDopeSheetPanel.svelte:271` (`<svelte:window>`, `Delete`/`Backspace`)
   - `frontend/desktop-ui/src/components/studio/motion-workspace/MotionVectorCanvasOverlay.svelte:257` (`<svelte:window>`, `Enter`/`Backspace`/`Delete`/`Escape`)
   - `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardView.svelte:83` (`Escape`/`Enter`/`ArrowLeft`/`ArrowRight`/`v`/`c`)
   - `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardAnimatic.svelte:105` (`Space`/`Escape`/`c`/`v`/`ArrowLeft`/`ArrowRight`)
3. **4 écouteurs `<svelte:window>` vérifiés sans conflit (uniquement `Escape`) :**
   - `StudioAgentDiffBar.svelte`, `ReferenceSlotCard.svelte`, `PreviewHeaderBar.svelte`, `PreviewTransportBar.svelte`.

### B. Faiblesses internes repérées dans `ChatInlineComposer.svelte` et `App.svelte`
1. **Absence d'isolation locale :** `ChatInlineComposer.svelte` ne fait pas `event.stopPropagation()` sur les frappes de saisie normales (tout en devant laisser passer `Ctrl+J`, `Ctrl+Maj+J`, `Ctrl+K`, `Escape`).
2. **Bug de saut de curseur :** dans le `$effect` de `ChatInlineComposer.svelte` (`~ligne 488`), la ligne :
   `const desiredCaret = wasFocused ? Math.min(text.length, Math.max(savedCaretOffset, text.length)) : undefined;`
   vaut **toujours `text.length`**, ce qui projette le curseur à la fin si une resynchronisation survient pendant une édition au milieu de la phrase.
3. **Normalisation & IME :** `\u00A0` (`&nbsp;`) inséré par WebView2/Chromium non normalisé en espace simple dans `serializeNode()`, absence de garde `event.isComposing` dans `handleKeydown` (accents circonflexes/trémas sur AZERTY et IME).
4. **Menu contextuel clic droit (`App.svelte:132-170`) :** détecte `[contenteditable="true"]` mais le *Coller* n'est implémenté que pour `HTMLInputElement` et `HTMLTextAreaElement`.

---

## 3. Ce que le Cloud te demande de rechercher (tout ce qu'on aurait pu rater)

Effectue une **recherche exhaustive en lecture seule** sur tout le dépôt (frontend Svelte/TS **et** backend Rust/Win32/WebView2) pour vérifier les 6 angles morts suivants :

1. **Audit 100 % exhaustif des écouteurs clavier Frontend :**
   - Liste **chaque** écouteur `keydown`, `keyup`, `keypress` (`<svelte:window`, `window.addEventListener`, `document.addEventListener`, et `onkeydown` sur des conteneurs parents comme `StudioMontageView`, `WorkPanel`, `App.svelte`, `StudioAudioView`, `StudioTextAudioView`, `StudioVisualsView`, `StudioVideoReviewView`, `StudioMotionWorkspace`, `ExpandedPreviewScrubber`, `PreviewTransformOverlay`, `FrameDesign*`, `FrameReview*`, `Browser*`, `Home*`, `Production*`, `Planner*`, `Sidebar`, `Tabstrip`) — y compris ceux en phase de **capture** (`true`).
   - Identifie **tous** ceux qui pourraient encore intercepter une touche (lettre, `Space`, `Enter`, `Backspace`, `Delete`, `Tab`, `Arrow*`, `Ctrl+Z/Y/A/C/X/V`, `AltGr` sur clavier AZERTY français !) quand le focus est dans `ChatInlineComposer.svelte` ou sur un nœud enfant interne (`#text`, `.lc-inline-pill`, `.lc-inline-editor`).
   - Vérifie un détail crucial : dans `event.target`, si le curseur est dans un nœud texte ou un élément enfant, `event.target` est-il toujours un `HTMLElement` avec `isContentEditable === true` ou faut-il aussi traiter `Node.TEXT_NODE` (`target.parentElement`) et `.closest('[contenteditable="true"]')` ?

2. **Audit Rust / WebView2 / Tao / CEF :**
   - Vérifie dans `backend/desktop/src/` (`ui_v2/`, `desktop_main.rs`, `sites/`, `browser-runtime/` si pertinent) s'il existe des raccourcis clavier natifs Win32 / accélérateurs WebView2 / `WM_KEYDOWN` susceptibles d'interférer avec la saisie dans WebView2.

3. **Analyse approfondie de `ChatInlineComposer.svelte` (bugs subtils d'édition `contenteditable` sous WebView2) :**
   - Relis intégralement `ChatInlineComposer.svelte` et `WorkPanelChatView.svelte` et `localChat.svelte.ts` :
     - Y a-t-il une boucle réactive Svelte 5 entre `syncFromDom()` -> `onDraftChange(next)` -> `localChat.setDraftText(next)` -> `$effect` -> `renderDraftIntoEditor()` qui recrée le DOM (`editorEl.replaceChildren(frag)`) **pendant la frappe** (par exemple sur `Shift+Enter`, double espace, saut de ligne `<div><br></div>` généré par Chromium, `\u00A0`, suppression du dernier caractère, ou présence d'une pilule) ?
     - Vérifie précisément ce que fait Chromium/WebView2 quand on tape `Shift+Enter`, `Enter`, `Space`, `Backspace` au début d'une ligne ou après une pilule, ou `Ctrl+A` + frappe : est-ce que `serializeEditor()` produit un `\n` différent de `lastRenderedText` et déclenche un re-render destructif ?
     - Vérifie si `localChat.setDraftText()` ou `scheduleDraftSave()` ou `WorkPanelChatView.svelte` vole le focus ou modifie `focusComposerSeq` pendant la frappe.
     - Vérifie le comportement du clavier **AZERTY français** (`AltGr` = `ctrlKey && altKey` sur Windows pour `@`, `#`, `{`, `}`, `[`, `]`, `\`, `|`, `~`, `€`, et touches mortes `^`, `¨`) face à `App.svelte` et `ChatInlineComposer.svelte`.

4. **Vérification de `App.svelte` (menu contextuel & raccourcis globaux) :**
   - Inspecte `App.svelte` lignes `120–195` et `315–445` : quels raccourcis (`Ctrl+J`, `Ctrl+K`, `Ctrl+Z`, `Ctrl+T/W`, `Ctrl+Shift+1..5`, etc.) ou actions du menu clic droit (`Couper`, `Copier`, `Coller`, `Tout sélectionner`) posent problème avec un `contenteditable` ?

5. **Décision d'architecture sur l'éditeur :**
   - Confirme si le durcissement de `ChatInlineComposer.svelte` + helper global `isEditableKeyboardTarget()` suffit à obtenir une saisie **100 % fluide, sans aucun saut de curseur ni conflit**, ou s'il y a un piège structurel dans notre implémentation actuelle de `contenteditable` qui justifie une refonte spécifique du mécanisme de synchronisation DOM <-> `draftText`.

6. **Suggestions de tests / vérification après correctif :**
   - Propose une courte checklist vérifiable (tests unitaires TS/Vitest ou vérifications ciblées) couvrant `isEditableKeyboardTarget`, les touches `j/n/s/i/o/Space/Backspace/Ctrl+A/Z`, les caractères `AltGr` AZERTY (`@`, `[`, `{`), les pilules inline et le `Shift+Enter`.

---

## 4. Format du Rapport de Retour Attendu

Écris ton rapport factuel dans :
`backend/desktop/docs/architecture-review/CHAT-INPUT-CONFLICT-LOCAL-OPINION.md`

Structure attendue (concis, sourcé `fichier:ligne`, 0 modification de code, 0 build, 0 commit) :
1. `## 0. Verdict global (ce que le Cloud a bien vu vs ce qu'il a raté)`
2. `## 1. Inventaire exhaustif des écouteurs clavier Frontend & Backend`
3. `## 2. Bugs subtils trouvés dans ChatInlineComposer.svelte / localChat.svelte.ts (WebView2, curseur, Shift+Enter, AZERTY/AltGr)`
4. `## 3. Audit App.svelte (raccourcis globaux & menu clic droit)`
5. `## 4. Plan de correction final recommandé (liste exacte des fichiers et correctifs)`
