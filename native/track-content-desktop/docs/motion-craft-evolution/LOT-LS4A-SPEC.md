# LOT-LS4A-SPEC — Fiabilisation Moteur LiveScene (« Ce que je vois = Ce que j'exporte » · Sous-Lot A : Runtime & Preuve Navigateur)

- **Date :** 2026-12-24
- **Plan parent :** `native/track-content-desktop/docs/motion-craft-evolution/MASTER-PLAN.md`
- **Origine :** Avis technique indépendant `docs/architecture-review/THREE-PILLARS-LOCAL-OPINION.md` (§1 & §6.2) confirmé ligne par ligne sur `main` @ `adc04b19`.
- **Taille estimée :** S (4 fichiers existants + 1 nouvelle suite de tests navigateur isolée, **0 fichier UI v2 Svelte touché**, **0 conflit** avec les 8 fichiers de réordonnancement des chronologies).
- **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4A-REPORT.md`

---

## 0. Garde-fous Absolus & Fichiers Protégés (ZÉRO CONFLIT)

### 0.1 Fichiers STRICTEMENT INTERDITS à la modification (0 octet)
- **Socle & build :** `native/track-content-desktop/Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs`, `scripts/bridge-watch.ps1`.
- **Fichiers UI v2 (aucune retouche UI v2 dans LS4-A) :** `resources/ui-v2/**` (notamment `studio.svelte.ts`, `studioActions.ts`, `motionCraftLive.svelte.ts`, `PreviewHeaderBar.svelte`, `StudioPreviewStage.svelte`, `StudioFrameReviewView.svelte`, `dist/**`).
- **Fichiers Rust de la session parallèle en cours :** `src/editing_studio/composition_store.rs`, `src/ui_bridge/handlers/studio_dispatch.rs`, `src/ui_bridge/studio_timeline_ops.rs`, `src/agent_cli/editing_studio/timeline.rs`, `src/agent_registry/catalog_cli_studio_ext.rs`.
- **Données utilisateur & pilote :** base SQLite utilisateur, `medias/00000020/**`, `project/00000020/**`, `.agents/skills/**`.

### 0.2 Périmètre EXACT autorisé (5 fichiers + rapport)
1. `native/track-content-desktop/resources/motion-runtimes/motion-craft-stage.html`
2. `native/track-content-desktop/resources/motion-runtimes/live-scene-runtime.js`
3. `native/track-content-desktop/resources/motion-runtimes/studio-motion-craft-render.mjs`
4. `native/track-content-desktop/src/editing_studio/motion_craft.rs`
5. *(Nouveau)* `native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs`
6. *(Rapport)* `native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4A-REPORT.md`

### 0.3 Règles Qualité
- **Mode 100 % Code-Only** jusqu'à fin d'écriture des 5 fichiers (0 `cargo`, 0 `node --test` pendant l'écriture).
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new` brut**, **0 warning Clippy (`-D warnings`)**.
- **0 commit Git** tant que l'audit Cloud n'a pas validé `LOT-LS4A-REPORT.md`.

---

## 1. Correctif 1 — Préserver GSAP & Signaler les Erreurs de Script (`motion-craft-stage.html`)

### Causes racines vérifiées
1. `motion-craft-stage.html:540–547` : sur `CFG.component === 'custom_html'`, la boucle `timedNodes.forEach(...)` écrit `el.style.opacity = '1'` dès que `t` est dans `[st, st + du]`, **après** `gsap.globalTimeline.pause(t, false)`, ce qui détruit toute animation d'opacité GSAP (`gsap.from(..., { opacity: 0 })`).
2. `motion-craft-stage.html:191–196` & `555` : `live-scene-runtime.js:132` attribue `data-mc-box` à tous les éléments `data-tc-id`. Ensuite, à chaque `seekTo(t)`, `applyAllStaticOffsets()` voit `data-mc-box` sans `data-mc-anim-xform="1"` et exécute `applyBoxOffsetToEl(el, '')`, ce qui écrase `el.style.transform = ''` et **efface toute animation de déplacement/échelle GSAP** (sur un bloc annoté comme sur l'exemple `custom_html` de l'UI).
3. `motion-craft-stage.html:522–529` : une exception de syntaxe ou d'exécution dans `P.script` est avalée par `catch (err) { console.error(...); }` ; la scène marque tout de même `window.__tcReady = true` et l'export sort une vidéo figée avec `ok: true`.

### Spécification exacte dans `resources/motion-runtimes/motion-craft-stage.html`
1. **Règle CSS de fenêtre temporelle non destructive** (dans le `<style>` principal) :
   ```css
   [data-tc-window-hidden="1"] {
     opacity: 0 !important;
     visibility: hidden !important;
     pointer-events: none !important;
   }
   ```
2. **Collecteur d'erreurs runtime déterministe** (tout en haut de l'IIFE `<script>`) :
   ```js
   window.__tcErrors = Array.isArray(window.__tcErrors) ? window.__tcErrors : [];
   function recordTcError(stageName, err) {
     const message = err instanceof Error ? err.message : String(err ?? 'Unknown error');
     const stack = err instanceof Error && err.stack ? String(err.stack).slice(0, 600) : '';
     const key = `${stageName}:${message}`;
     if (!window.__tcErrors.some((e) => `${e.stage}:${e.message}` === key)) {
       window.__tcErrors.push({ stage: stageName, message, stack });
     }
   }
   window.addEventListener('error', (ev) => {
     recordTcError('window_error', ev.error || ev.message || 'Script error');
   });
   window.addEventListener('unhandledrejection', (ev) => {
     recordTcError('unhandled_rejection', ev.reason || 'Promise rejection');
   });
   ```
3. **Ne jamais effacer les transforms GSAP dans `applyAllStaticOffsets()`** (l. 191–196) :
   ```js
   function applyAllStaticOffsets() {
     if (CFG.component === 'custom_html') return;
     document.querySelectorAll('[data-mc-box]').forEach((el) => {
       if (el.getAttribute('data-mc-anim-xform') === '1') return;
       const id = el.getAttribute('data-mc-box');
       if (!id || !boxOffsets[id]) return;
       applyBoxOffsetToEl(el, '');
     });
   }
   ```
4. **Exécution & seek `custom_html` fidèles à GSAP** (l. 517–549) :
   - Sur `P.script` : dans le `catch (err)`, appeler `recordTcError('custom_html_script', err); console.error('LiveScene custom_html script error:', err);`.
   - Dans `seekImpl(t)` pour `custom_html` :
     - Forcer un ré-échantillonnage GSAP déterministe même si `seekTo` est rappelé deux fois au même `t` (nécessaire lorsque `live-scene-runtime.js` restaure les styles avant `baseSeek`) :
       ```js
       function seekGsapTimeline(tl, t) {
         if (!tl) return;
         try {
           if (typeof tl.pause === 'function') {
             const prev = typeof tl.time === 'function' ? tl.time() : NaN;
             if (Number.isFinite(prev) && Math.abs(prev - t) < 1e-6) {
               const eps = t > 0.0005 ? t - 0.0005 : t + 0.0005;
               tl.pause(eps, true);
             }
             tl.pause(t, false);
           } else if (typeof tl.seek === 'function') {
             tl.seek(t);
           }
         } catch (err) {
           recordTcError('custom_html_seek', err);
         }
       }
       ```
     - Appliquer `seekGsapTimeline(window.gsap.globalTimeline, t)` puis sur chaque `tl` de `window.__timelines`.
     - Remplacer l'écrasement `el.style.opacity = ...` sur `timedNodes` par l'attribut `data-tc-window-hidden` :
       ```js
       timedNodes.forEach((el) => {
         if (!(el instanceof HTMLElement)) return;
         const st = Number(el.getAttribute('data-tc-start') ?? el.getAttribute('data-start') ?? 0);
         const duRaw = el.getAttribute('data-tc-duration') ?? el.getAttribute('data-duration');
         const du = duRaw !== null ? Number(duRaw) : CFG.durationSec;
         const inWindow = t >= st && t <= st + Math.max(0.05, du);
         if (inWindow) el.removeAttribute('data-tc-window-hidden');
         else el.setAttribute('data-tc-window-hidden', '1');
       });
       ```
       Ainsi : hors `[st, st + du]`, le bloc est caché ; **dans `[st, st + du]`, GSAP contrôle librement `opacity` et `transform`** (et un bloc sans GSAP garde son opacité CSS native `1`).
   - Dans `seekTo(timeSec)`, entourer `seekImpl(currentTimeSec)` d'un `try { ... } catch (err) { recordTcError('seek_error', err); }`.

---

## 2. Correctif 2 — Idempotence Absolue d'Opacité & Préservation du Transform CSS (`live-scene-runtime.js`)

### Causes racines vérifiées
1. `live-scene-runtime.js:322–330` : sur un élément statique (dont `baseSeek` ne réécrit pas `el.style.opacity`), `applyOverridesAtTime` relit `baseOp = Number(el.style.opacity)` — qui contient la valeur **déjà multipliée** de la frame précédente — puis remultiplie par `ovOp * timeOp`. Conséquences prouvées :
   - `ov.opacity = 0.9` décroît exponentiellement (`0.9^n` : `0.48` à la frame 5, `0.03` après 1 s, `≈ 0` après 3 s).
   - `enterPreset = 'fade'` seul part de `0` à `t = 0` et reste bloqué à `0` définitivement.
2. `live-scene-runtime.js:338–346` : `baseX = el.style.transform || ''` ignore le `transform` issu de la feuille de style CSS (ex. `translate(-50%, -50%)`), que `el.style.transform = combined` écrase complètement (saut de `310 × 100 px` sur un déplacement `dx: 10`), et sur un élément statique, les appels successifs à `wrappedSeek` ré-empilent `translate(dx, dy)` sur lui-même !

### Spécification exacte dans `resources/motion-runtimes/live-scene-runtime.js`
1. **Restauration idempotente avant chaque `baseSeek(t)` :**
   - Ajouter une `Map` `appliedInlineBackup = new Map()` qui mémorise, pour chaque `id` modifié par `applyOverridesAtTime`, la valeur exacte qu'avaient `el.style.opacity` et `el.style.transform` **avant** application des overrides (`{ opacity, transform }`).
   - Ajouter une helper `restorePreOverrideInlineStyles()` appelée **au tout début de `wrappedSeek(timeSec)`**, **avant** `baseSeek(currentTimeSec)` :
     ```js
     function restorePreOverrideInlineStyles() {
       appliedInlineBackup.forEach((snap, id) => {
         const el = findElementById(id);
         if (!el || el.getAttribute('data-tc-added') === '1') return;
         if (snap.touchedOpacity) el.style.opacity = snap.opacity;
         if (snap.touchedTransform) el.style.transform = snap.transform;
       });
       appliedInlineBackup.clear();
     }
     ```
   - Vérification mentale de tous les cas :
     - **Titre statique + `ov.opacity = 0.9` :** avant chaque frame, `el.style.opacity` revient à `''` → `baseSeek` ne le touche pas → `applyOverridesAtTime` lit `baseOp = 1` (depuis le style calculé/inline propre) et écrit `0.9`. Après 1, 5, 30 ou 90 frames : **exactement `0.90`**.
     - **Titre statique + `enterPreset: 'fade'` seul :** à `t = 0`, `el.style.opacity = '0'` ; à `t = 0.5 s`, `restorePreOverrideInlineStyles()` remet `''` → `baseOp = 1` → `timeOp = 1` → `el.style.opacity = '1'`. **Plus jamais bloqué à `0`**.
     - **Bloc animé (`seekImpl` ou GSAP) :** `restorePreOverrideInlineStyles()` remet l'inline d'origine, puis `baseSeek(t)` (avec le force-seek GSAP du §1.4) recalcule exactement l'opacité et le transform de la frame `t`, puis `applyOverridesAtTime(t)` compose les surcharges humaines par-dessus !
2. **Calcul propre de `baseOp` dans `applyOverridesAtTime(timeSec)` :**
   - Si `hasExplicitTiming` est `true`, retirer `el.removeAttribute('data-tc-window-hidden')` afin que la fenêtre temporelle explicite choisie par l'humain prime toujours sur `data-tc-start` / `data-tc-duration` du HTML.
   - Quand `hasOv || hasTimingOv` :
     - Mémoriser `prevInlineOpacity = el.style.opacity` dans `snap`.
     - Si `hasExplicitTiming` : `el.style.opacity = String(ovOp * timeOp)`.
     - Sinon : lire `baseOp` depuis `el.style.opacity !== '' ? Number(el.style.opacity) : parseFloat(window.getComputedStyle(el).opacity)` (avec repli `1` si non fini), puis écrire `el.style.opacity = String(baseOp * ovOp * timeOp)`.
     - Marquer `snap.touchedOpacity = true`.
3. **Composition fidèle du `transform` CSS dans `applyOverridesAtTime(timeSec)` :**
   - Quand `hasXform` est `true` :
     - Mémoriser `prevInlineTransform = el.style.transform` dans `snap` et marquer `snap.touchedTransform = true`.
     - Déterminer `baseX` :
       - Si `isAdded` : `baseX = 'translate(-50%, -50%)'`.
       - Sinon si `el.style.transform && el.style.transform.trim()` : `baseX = el.style.transform.trim()` (ex. animation `seekImpl` ou GSAP).
       - Sinon : lire `const csT = window.getComputedStyle(el).transform;` → `baseX = (csT && csT !== 'none') ? csT : ''` (préserve intégralement `translate(-50%, -50%)` ou toute autre règle de la feuille de style CSS !).
     - Composer le transform final en plaçant le décalage écran `translate(dx, dy)` à gauche de `baseX` et les rotations/échelles locales à droite de `baseX` :
       ```js
       const preParts = [];
       const postParts = [];
       if (Math.abs(dx) > 0.1 || Math.abs(dy) > 0.1) {
         preParts.push(`translate(${dx.toFixed(1)}px, ${dy.toFixed(1)}px)`);
       }
       if (Math.abs(rot) > 0.05) postParts.push(`rotate(${rot.toFixed(1)}deg)`);
       if (Math.abs(sx - 1) > 0.001 || Math.abs(sy - 1) > 0.001) {
         postParts.push(`scale(${sx.toFixed(4)}, ${sy.toFixed(4)})`);
       }
       const combined = [...preParts, baseX, ...postParts].filter(Boolean).join(' ').trim();
       if (combined) el.style.transform = combined;
       ```
     - Vérification mathématique : sur un bloc centré `left: 50%; top: 50%; transform: translate(-50%, -50%)` avec `dx = 10, dy = 0`, `combined` vaut `translate(10.0px, 0.0px) matrix(1, 0, 0, 1, -w/2, -h/2)` → décalage exact **`+10 px` en X et `0 px` en Y**, zéro saut de `310 × 100 px`, et rotation/échelle centrées sur le milieu visuel du bloc.
   - Enregistrer `appliedInlineBackup.set(id, snap)` uniquement si `snap.touchedOpacity || snap.touchedTransform`.
4. **Ne pas casser `indexSceneElements()` :**
   - Conserver la compatibilité `data-tc-id` / `data-mc-box`, mais capturer `baseStyleMap` sans altérer le DOM.

---

## 3. Correctif 3 — Rejet des Erreurs de Script & Dérogation Humaine sur l'Audit DOM (`studio-motion-craft-render.mjs` & `motion_craft.rs`)

### Causes racines vérifiées
1. `studio-motion-craft-render.mjs` n'inspecte jamais `window.__tcErrors` ni `Runtime.exceptionThrown` : un script GSAP mal formé passe en `ok: true` et génère une vidéo figée.
2. `studio-motion-craft-render.mjs:365–371` bloque avec `process.exitCode = 2` sur toute `BOX_COLLISION`, `OUT_OF_FRAME` ou `BOTTOM_SAFE_ZONE_INTRUSION`, même lorsque c'est l'utilisateur humain qui a volontairement déplacé un élément via `sceneOverrides` (ex. titre remonté de 70 px).
3. `src/editing_studio/motion_craft.rs::execute_headless_render` (l. 1315–1324) ne transmet pas au moteur Node l'information indiquant si la scène porte des retouches humaines `sceneOverrides`.

### Spécification exacte dans `resources/motion-runtimes/studio-motion-craft-render.mjs`
1. **Détection CDP des exceptions JS non capturées :**
   - Étendre légèrement `CdpClient` pour supporter un listener optionnel `onEvent(method, fn)` (ou capturer `msg.method === 'Runtime.exceptionThrown'` dans `ws.addEventListener('message', ...)` dans un tableau `cdpExceptions = []`).
   - Après `__tcReady` + `waitForAssetsLoaded(cdp, 4000)`, interroger `window.__tcErrors` via `Runtime.evaluate`.
   - Fusionner `window.__tcErrors` et `cdpExceptions` dans `scriptErrors`.
   - Si `scriptErrors.length > 0` :
     ```js
     console.log(JSON.stringify({
       ok: false,
       stage: 'custom_html_script_error',
       errors: scriptErrors,
     }));
     process.exitCode = 3;
     return;
     ```
   - Revérifier aussi `window.__tcErrors` après `runDomPreRenderAudit` (au cas où une erreur se déclenche pendant le premier `window.__tcSeek(t)`). Si non vide → même sortie `ok: false, stage: 'custom_html_script_error', process.exitCode = 3`.
2. **Audit DOM strict pour les agents, avertissement non bloquant après retouche humaine :**
   - Lire `const allowHumanOverrideWarnings = Boolean(job.allowHumanOverrideWarnings);`.
   - Dans `runDomPreRenderAudit`, classer les `issues` en :
     - **`blockingIssues` :** toujours les `BROKEN_IMAGE`, plus (`OUT_OF_FRAME`, `BOTTOM_SAFE_ZONE_INTRUSION`, `BOX_COLLISION`) lorsque `allowHumanOverrideWarnings === false`.
     - **`warnings` :** (`OUT_OF_FRAME`, `BOTTOM_SAFE_ZONE_INTRUSION`, `BOX_COLLISION`) lorsque `allowHumanOverrideWarnings === true`.
   - Retourner :
     ```js
     return {
       passed: blockingIssues.length === 0,
       allowHumanOverrideWarnings,
       checkedTimesSec: auditTimesSec,
       issues: blockingIssues,
       warnings,
     };
     ```
   - Si `!audit.passed` → `console.log(JSON.stringify({ ok: false, stage: 'dom_pre_render_audit', audit })); process.exitCode = 2; return;`.
   - Sinon, poursuivre l'encodage FFmpeg et inclure `audit` (avec ses éventuels `warnings`) dans le JSON final `{ ok: true, ..., audit }`.

### Spécification exacte dans `src/editing_studio/motion_craft.rs`
1. Ajouter la fonction pure `pub(crate) fn has_human_scene_overrides(overrides: Option<&Value>) -> bool` :
   - Retourne `true` si `overrides` est un objet JSON contenant :
     - soit `"elements"` objet avec au moins 1 clé dont la valeur est un objet non vide,
     - soit `"added"` tableau non vide.
   - Sinon `false`.
2. Ajouter le champ `pub has_human_overrides: bool` sur `BuiltMotionCraftScene`, renseigné dans `build_motion_craft_scene_with_mode` via `has_human_scene_overrides(req.scene_overrides.as_ref())`.
3. Dans `execute_headless_render` (l. 1315–1324), ajouter au JSON `job` :
   ```rust
   "allowHumanOverrideWarnings": built.has_human_overrides,
   ```
4. Ajouter un test unitaire dans `src/editing_studio/motion_craft.rs::tests` :
   - `has_human_scene_overrides_distinguishes_empty_and_edited_scenes` vérifiant `None`, `json!({})`, `json!({ "elements": {}, "added": [] })` (`false`) vs `json!({ "elements": { "title": { "dy": -70 } }, "added": [] })` et `json!({ "elements": {}, "added": [{ "id": "a1", "kind": "text" }] })` (`true`), ainsi que `built.has_human_overrides`.

---

## 4. Correctif 4 — Suite de Tests Navigateur Automatisée des 7 Cas (`tests/live-scene-engine-fidelity.test.mjs`)

Créer **`native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs`** (utilisant `node:test`, `node:assert/strict`, `os.tmpdir()` et nettoyage garanti `finally` — **0 écriture dans le dépôt ou la base utilisateur**).

Le test assemble le HTML de scène à partir des **vrais fichiers du dépôt** (`resources/motion-runtimes/motion-craft-stage.html`, `resources/motion-runtimes/live-scene-runtime.js`, `resources/motion-runtimes/gsap-3.14.2/gsap.min.js`), lance le vrai navigateur Edge/Chromium headless via CDP (ou appelle `studio-motion-craft-render.mjs` pour les tests #6 et #7), et vérifie les **7 assertions bloquantes** correspondant aux 7 essais du rapport local §1 :

1. **`custom_html_annotated_preserves_gsap_opacity_and_transform`** :
   - HTML : `<div data-tc-id="hero" data-tc-label="Hero" data-tc-kind="text" data-tc-start="0.2" data-tc-duration="3.0">Test GSAP</div>`
   - Script : `gsap.from('[data-tc-id="hero"]', { y: 36, opacity: 0, duration: 0.6, delay: 0.2, ease: 'power2.out' });`
   - Vérifie :
     - à `t = 0.10 s` (hors fenêtre `data-tc-start=0.2`) : `opacity === 0` ou `visibility === 'hidden'`.
     - à `t = 0.25 s` (dans la fenêtre, début d'animation) : `opacity > 0.01 && opacity < 0.75` **et** translation Y calculée (`DOMMatrix.m42`) `> 8 px` (prouve que GSAP n'est ni écrasé en opacité ni effacé en transform).
     - à `t = 1.00 s` (fin d'animation) : `opacity >= 0.98` et `Math.abs(m42) <= 1.5`.
2. **`custom_html_ui_example_preserves_both_fade_and_translate`** :
   - Reproduit le motif `custom_html` de l'inspecteur UI (`gsap.from(...)` avec `y` et `opacity`) et vérifie qu'opacité **et** translation évoluent entre `t = 0.05 s` et `t = 0.90 s`.
3. **`static_title_opacity_override_never_decays_over_time`** :
   - Composant `clean_typo_punch` (ou bloc statique `custom_html`) avec `sceneOverrides: { elements: { ...: { opacity: 0.9 } }, added: [] }`.
   - Exécute **60 appels consécutifs** `window.__tcSeek(f / 30)` (`0 -> 2 s`).
   - Vérifie à la frame 5, à 1 s et à 2 s que `opacity` reste dans `[0.88, 0.92]` (fini `0.48 -> 0.03 -> 0`).
4. **`static_title_fade_enter_preset_becomes_visible`** :
   - Même bloc statique avec `sceneOverrides` contenant `{ enterPreset: 'fade' }` (sans `startSec`).
   - Appelle `window.__tcSeek(0)` (`opacity < 0.05`), puis `window.__tcSeek(0.15)` (`opacity > 0.2`), puis `window.__tcSeek(0.6)` (`opacity >= 0.98`).
5. **`css_centered_block_dx_override_shifts_exactly_without_jump`** :
   - `custom_html` avec `.card { position: absolute; left: 50%; top: 50%; width: 600px; height: 200px; transform: translate(-50%, -50%); }`.
   - Mesure `rect0` sans override, puis applique `dx: 10` (sur 5 `seek` consécutifs).
   - Vérifie `Math.abs((rect1.left - rect0.left) - 10) <= 1.5` et `Math.abs(rect1.top - rect0.top) <= 1.5` (fini le saut `310 × 100 px`).
6. **`malformed_custom_html_script_fails_render_explicitly`** :
   - Lance `node resources/motion-runtimes/studio-motion-craft-render.mjs --job <tmp/job.json>` sur un `custom_html` contenant un script cassé (`SyntaxError` ou `ReferenceError`).
   - Vérifie `exitCode !== 0`, `report.ok === false`, `report.stage === 'custom_html_script_error'`, `report.errors.length >= 1` et absence de MP4 généré.
7. **`dom_collision_blocks_agent_but_warns_after_human_override`** :
   - Deux boîtes `data-mc-box` en collision volontaire (ex. ligne remontée de 70 px) :
     - Appel `studio-motion-craft-render.mjs` avec `allowHumanOverrideWarnings: false` → `exitCode === 2`, `report.ok === false`, `report.stage === 'dom_pre_render_audit'`, issue `BOX_COLLISION`.
     - Appel `studio-motion-craft-render.mjs` avec `allowHumanOverrideWarnings: true` (sur `durationSec: 0.2, fps: 5` = 1 frame pour rester ultra-rapide) → `exitCode === 0`, `report.ok === true`, `report.audit.warnings` contient `BOX_COLLISION` et le fichier MP4 est bien écrit.

---

## 5. Passe Unique de Validation (Séquentielle, Strictement Après Tout le Code)

1. `node --test native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs` → **7/7 PASS**
2. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **code 0 (0 warning)**
3. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop motion_craft -- --test-threads=1` → **PASS (0 failed)**
4. Vérifier `git diff --name-only` pour prouver qu'**aucun fichier protégé** (ni UI v2, ni les 8 fichiers de la session parallèle, ni `medias/00000020/`) n'a été touché par LS4-A.
5. Rédiger **`native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4A-REPORT.md`** contenant :
   - Résumé exact des 4 correctifs appliqués + tailles en octets de chaque fichier touché/créé.
   - Sortie complète de `node --test tests/live-scene-engine-fidelity.test.mjs` (7/7 PASS avec valeurs mesurées).
   - Sorties exactes de `cargo clippy` et `cargo test ... motion_craft`.
   - Liste des fichiers modifiés par LS4-A (confirmation 0 fichier protégé touché, 0 commit Git).
