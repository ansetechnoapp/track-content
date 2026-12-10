# LOT-U1-AUDIT — Audit Architecte Cloud & 4 Correctifs Chirurgicaux Post-U1

Date : 2026-12-09  
Périmètre audité : **17 fichiers** (`LOT-U1-REPORT.md`, `maintenance-gate-report.md`, `maintenance-roadmap.md`, `parity_contract_tests.rs`, et 13 fichiers UI v2)  
Verdict : **PORTE QUALITÉ 6/6 AU VERT (`FAIL: 0, WARN: 0`, 1 282 tests PASS, 0 fichier hors budget, 100 % `tokens.css` propre sur `Settings*` et `HyperframesStudioWorkspace`), MAIS 4 CORRECTIFS CHIRURGICAUX UI v2 REQUIS AVANT CLÔTURE DÉFINITIVE** (1 bug critique d'occlusion CEF `Ctrl+K` sur `NavigatorWorkspace.svelte`, 1 bug de bascule thème non réactive dans `CommandPaletteModal.svelte`, 1 défaut de mise en page de `.empty-action-box` compressée sur 146 px dans `StudioFrameReviewView.svelte`, et 1 alignement de champs `desktop.inspect` dans `SettingsAgentHealthCard.svelte`).

---

## Correctif 1 (CRITIQUE — Occlusion CEF manquante sur `Ctrl+K`) — `NavigatorWorkspace.svelte`

**Problème détecté dans `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` :**
`app.commandPaletteOpen` a bien été ajouté à `externalOverlayActive`, mais **omis dans le `$effect` qui appelle `requestAnimationFrame(syncViewport)`**. Conséquence : sur l'écran `Navigateur`, ouvrir la palette `Ctrl+K` ne déclenche pas `browser.syncViewport(...)` et la fenêtre enfant CEF reste peinte par-dessus la modale `CommandPaletteModal`.

**Correction exacte :**
Dans le `$effect` de `NavigatorWorkspace.svelte` (juste après `app.createModalOpen;`), ajouter :
```ts
app.commandPaletteOpen;
```

---

## Correctif 2 (HAUT — Bascule thème Clair/Sombre figée) — `CommandPaletteModal.svelte`

**Problème détecté dans `native/track-content-desktop/resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` :**
Dans `allItems = $derived.by(...)`, `currentTheme` lit l'attribut DOM non réactif `document.documentElement.dataset.theme`. Svelte 5 ne suit pas les mutations DOM : après une première bascule de thème via `Ctrl+K`, `currentTheme` reste figé sur sa valeur initiale et les appels suivants renvoient toujours le même thème.

**Correction exacte :**
Remplacer le calcul de `currentTheme` dans `allItems` par une lecture réactive de `app.data?.settings.appearance` :
```ts
const pref = app.data?.settings.appearance ?? 'dark';
const currentTheme =
  pref === 'auto'
    ? typeof window !== 'undefined' && window.matchMedia('(prefers-color-scheme: dark)').matches
      ? 'dark'
      : 'light'
    : pref;
```

---

## Correctif 3 (MOYEN — État vide compressé dans une colonne de 146 px) — `StudioFrameReviewView.svelte`

**Problème détecté dans `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte` :**
`.empty-action-box` est rendu à l'intérieur des grilles CSS multi-colonnes `.timeline-grid` et `.capture-grid` (`grid-template-columns: repeat(auto-fill, minmax(calc(146px * var(--grid-scale, 1)), 1fr))`) sans `grid-column: 1 / -1;`, ce qui écrase la carte d'état vide sur 146 px de large.

**Correction exacte :**
Dans le `<style>` de `StudioFrameReviewView.svelte`, ajouter `grid-column: 1 / -1;` à `.empty-action-box`.

---

## Correctif 4 (MOYEN — Alignement des champs réels `desktop.inspect`) — `SettingsAgentHealthCard.svelte`

**Problème détecté dans `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/SettingsAgentHealthCard.svelte` :**
1. `handle_desktop_inspect` (`shell_handlers.rs`) renvoie `schema_version: 1` (`number`) et `active_composition.composition_id` (et non `id`).
2. `cefSummary` teste `br.page_count` et `br.connected`, alors que le snapshot `browser` réel expose `pages: Array<...>` et `flow?: { presentationPhase?: string }`. `cefSummary` tombe donc toujours sur le libellé fixe `'prêt'` sans jamais compter les onglets ni signaler un état `error`.

**Correction exacte :**
Dans `SettingsAgentHealthCard.svelte` :
1. Typer `schema_version?: number | string;` et `composition_id?: string;` sur `DesktopInspectPayload`.
2. Mettre à jour `cefSummary` pour lire `Array.isArray(br?.pages)` et `flow?.presentationPhase` :
```ts
const cefSummary = $derived.by(() => {
  if (!snapshot) return '—';
  const br = snapshot.browser as { pages?: unknown[]; flow?: { presentationPhase?: string } } | null | undefined;
  const hf = snapshot.hyperframes as { connected?: boolean; statusBadge?: string } | null | undefined;
  const brPages = Array.isArray(br?.pages)
    ? `${br.pages.length} onglet(s)`
    : br?.flow?.presentationPhase === 'error'
      ? 'erreur'
      : 'prêt';
  const hfState =
    hf && typeof hf.connected === 'boolean'
      ? hf.connected
        ? 'connecté'
        : 'hors ligne'
      : 'en attente';
  return `Navigateur : ${brPages} · HyperFrames : ${hfState}`;
});
```

---

## Portes de revalidation obligatoires (séquentielles — TOUTES à code retour 0)

Appliquer les 4 correctifs ci-dessus (0 modification Rust, `Cargo.toml` / `studio.svelte.ts` / `StudioPreviewStage.svelte` intouchés), puis exécuter séquentiellement et consigner dans `## 4. Revalidation post-audit U1` de `native/track-content-desktop/docs/agent-first-evolution/LOT-U1-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` -> **code 0 (0 erreur)**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` -> **code 0 (`dist/index.html` régénéré)**
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **code 0 (0 warning)**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` -> **code 0 (3 passed, 0 failed)**
5. Contrôle modularité : **0 fichier UI v2 > 46 080 octets** (`state.svelte.ts` ≤ 32 500 o), **0 fichier `.rs` > 204 800 octets**.
