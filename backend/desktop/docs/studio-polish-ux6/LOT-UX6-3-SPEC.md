# LOT-UX6-3-SPEC — Zéro Faux État Vide, Cache `AsyncView` & Cohérence `Agents & Production`

- **Plan parent :** `native/track-content-desktop/docs/studio-polish-ux6/MASTER-PLAN.md`
- **Mode d'exécution :** **100 % CODE-ONLY — NE LANCE NI `cargo`, NI `pnpm`, NI `Invoke-MaintenanceGate.ps1` à la fin de ce lot.** Enchaîne directement sur `LOT-UX6-4-SPEC.md`.

---

## 0. Problèmes constatés sur la vidéo & causes racines vérifiées

1. **Flashs blancs `Chargement…` à chaque changement d'onglet :** `AsyncView.svelte` initialise `let Resolved = $state<AnyComponent | undefined>()` à `undefined` avant l'exécution du `$effect`, provoquant au moins une frame blanche `Chargement…` à chaque remontage de vue.
2. **3 faux états vides avant la fin du premier chargement RPC :**
   - `Visuels → Skills` affiche `Catégorie : Toutes (0)` + `Aucun Skill dans cette catégorie` ~3 s avant de passer à `Toutes (10)`.
   - `Texte` affiche `0 élément(s)` + éditeur vide ~2 s avant l'apparition du script.
   - `Veille & Radar` affiche `0 vidéos · Aucune vidéo pour ces critères` alors que la grille est en cours de chargement.
3. **Incohérence Chaîne / Projet & `Accueil agents` à 4 zéros :** `BenchLab` est sélectionnée dans la barre haute pendant que `EP01 — ASML` (Business & Tech) est ouvert, et `Accueil agents` n'affiche que `0 plan · 0 historique · 0 actives · 0 à reprendre` sans montrer les 250 éléments timeline / 57 visuels déjà montés dans le projet.

---

## 1. Inventaire exact des fichiers

1. `native/track-content-desktop/resources/ui-v2/src/components/AsyncView.svelte` *(résolution synchrone depuis `moduleCache` + clé stable optionnelle)*
2. `native/track-content-desktop/resources/ui-v2/src/App.svelte` *(préchargement silencieux `requestIdleCallback` / `setTimeout` des 4 vues Studio clés après le premier montage)*
3. `native/track-content-desktop/resources/ui-v2/src/lib/creatorsRadar.svelte.ts` & `src/components/production/CreatorsRadarView.svelte` *(drapeau `initialized` + grille squelette 6 cartes tant que `!initialized`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/TabSkills.svelte` *(état squelette 4 cartes tant que le catalogue skills n'a pas fini son premier chargement)*
5. `native/track-content-desktop/resources/ui-v2/src/lib/textAudio.svelte.ts` & `src/components/studio/text/TextScriptTab.svelte` *(drapeau `initialized` + squelette script calme tant que `!initialized && loading`)*
6. `native/track-content-desktop/src/ui_bridge/home.rs` *(ajouter un objet lecture-seule `studioSnapshot` léger dans `home.summary` : `compositionCount`, `timelineClipCount`, `visualClipCount`, `audioClipCount`, `textClipCount`, `owningChannelId`, `owningChannelName`)*
7. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` *(typer `studioSnapshot` optionnel sur `HomeSummary`)*
8. `native/track-content-desktop/resources/ui-v2/src/components/screens/home/HomeScreen.svelte` & `home.css` *(bandeau d'alignement Chaîne ↔ Projet 1-clic + synthèse réelle du montage actif dans le ruban `PROJET ACTIF`)*

---

## 2. Spécification Détaillée

### 2.1 Zéro flash blanc sur changement de vue (`AsyncView.svelte` & `App.svelte`)
- Dans `AsyncView.svelte` :
  - Ajouter un `const keyCache = new Map<string, AnyComponent>();` en complément de `moduleCache`.
  - Ajouter prop optionnel `cacheKey?: string`.
  - Résoudre **synchronement** à l'initialisation :
    ```ts
    const initialCached = (cacheKey ? keyCache.get(cacheKey) : undefined) ?? moduleCache.get(loader);
    let Resolved = $state<AnyComponent | undefined>(initialCached);
    ```
  - Dans le `$effect`, vérifier `keyCache` + `moduleCache` avant toute remise à `undefined` (et ne JAMAIS remettre `Resolved = undefined` si le composant est déjà en cache pour le même `loader` / `cacheKey`).
  - Remplacer le texte sec `Chargement…` par un indicateur subtil `async-view-skeleton` (100 % `tokens.css`) uniquement en cas de vrai premier chargement réseau/disque.
- Dans `App.svelte` (`onMount`) :
  - Après `1500 ms` (une fois l'écran initial peint), préchauffer silencieusement `loadStudioAudio`, `loadStudioTextAudio`, `loadStudioVisuals` et `loadProductionScreen` (chacun en `.catch(() => undefined)`) pour que le premier clic sur ces vues soit instantané.

### 2.2 Règle absolue « Squelette > Faux Vide » (3 écrans)
1. **`Veille & Radar` (`creatorsRadar.svelte.ts` + `CreatorsRadarView.svelte`) :**
   - Ajouter `initialized = $state(false);` et `private initializedChannelId = '';` dans `CreatorsRadarStore`.
   - Lors d'un changement de `channelId` dans `loadAll()`, si `channelId !== this.initializedChannelId`, passer `this.initialized = false` avant le fetch, puis `this.initialized = true; this.initializedChannelId = channelId;` dans `finally`.
   - Dans `CreatorsRadarView.svelte` : tant que `!creatorsRadar.initialized || (creatorsRadar.loading && creatorsRadar.videos.length === 0)`, afficher une grille squelette calme de 6 cartes (`.cr-skeleton-grid` / `.cr-skeleton-card` animée doucement en `var(--bg-surface)` / `var(--bg-elevated)` — zéro hex) au lieu de `0 vidéos` et `Aucune vidéo pour ces critères`.
2. **`Visuels → Skills` (`TabSkills.svelte`) :**
   - Tant que le premier chargement de la liste des skills est en cours (`loading && skills.length === 0` ou `!loadedOnce`), afficher 4 cartes squelettes calmes (`.skill-skeleton-card`) et masquer le libellé trompeur `Toutes (0)` / `Aucun Skill dans cette catégorie`.
3. **`Texte` (`textAudio.svelte.ts` + `TextScriptTab.svelte`) :**
   - Ajouter `initialized = $state(false)` par clé `(projectId, compositionId)` dans `TextAudioStore` (vrai immédiatement si le cache possède déjà la clé, sinon mis à `true` en `finally` de `ensureLoaded`).
   - Dans `TextScriptTab.svelte` : tant que `!textAudio.initialized && textAudio.loading`, afficher un bloc squelette de script + 3 lignes squelettes de passages au lieu de `0 élément(s)` et d'un `<textarea>` vide.

### 2.3 Cohérence Chaîne ↔ Projet & Synthèse réelle dans `Accueil agents` (`home.rs` + `HomeScreen.svelte`)
- **Backend `src/ui_bridge/home.rs` :**
  - Si un projet actif est sélectionné, lire en lecture seule (O(1) / SQLite sans effet de bord) sa composition principale via `StudioStore::open()` et le canal propriétaire via `workspace_hub` :
    ```json
    "studioSnapshot": {
      "compositionCount": 1,
      "timelineClipCount": 250,
      "visualClipCount": 57,
      "audioClipCount": 2,
      "textClipCount": 191,
      "owningChannelId": "ch_...",
      "owningChannelName": "Business & Tech"
    }
    ```
    *(Si aucun projet actif ou erreur non bloquante, retourner `null`.)*
- **Frontend `HomeScreen.svelte` :**
  1. **Ruban `PROJET ACTIF` enrichi :** afficher les compteurs réels issus de `summary?.studioSnapshot` sous forme de pilules propres (`250 éléments timeline · 57 visuels · 2 pistes audio`) avec un bouton direct `Ouvrir dans le Studio` (`app.openStudioView('montage_video')`).
  2. **Alerte d'alignement Chaîne ↔ Projet :** si `summary?.studioSnapshot?.owningChannelId` existe ET diffère de `workspaceHub.activeChannel?.channelId`, afficher un bandeau discret d'avertissement (100 % `tokens.css`, `var(--warning-soft)`) :
     - *« Ce projet appartient à la chaîne « {owningChannelName} » (chaîne active : « {activeChannel.name} »). »*
     - Bouton 1-clic **`Basculer sur {owningChannelName}`** appelant `workspaceHub.selectChannel(owningChannelId)`.
  3. **KPI `PLANS RÉCENTS = 0` honnête :** quand `recentPlansCount === 0 && (studioSnapshot?.timelineClipCount ?? 0) > 0`, afficher sous la métrique le sous-libellé clair `Montage déjà actif · aucun plan agent rattaché` au lieu de laisser croire que le projet est vide.

---

## 3. Clôture Code-Only du Lot 3
Ne lance aucune commande `cargo` ou `pnpm`. Passe immédiatement à `LOT-UX6-4-SPEC.md`.
