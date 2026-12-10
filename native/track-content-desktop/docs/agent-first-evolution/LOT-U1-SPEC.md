# LOT-U1-SPEC — Finition Transversale, Palette `Ctrl+K`, Santé Agent-First, Audit `tokens.css` & Porte Qualité 6/6

Date : 2026-12-09  
Dépendances : **Lot S2 validé** (5/5 correctifs post-audit vérifiés, `state.svelte.ts` = 31 573 o, 1 282 tests PASS, 0 warning Clippy `--all-targets`)  
Statut dans le Plan Directeur : **6e et dernier lot (clôture complète de la refonte Agent-First & UI v2)**

Objectif du Lot U1 :
1. **Palette de commandes globale (`Ctrl+K` / `Cmd+K`)** (`CommandPaletteModal.svelte`) avec recherche instantanée (9 écrans, 10 vues Studio par phase, projets actifs, actions rapides) + **occlusion CEF propre** dans `NavigatorWorkspace.svelte` et `HyperframesStudioWorkspace.svelte`.
2. **Panneau « Santé Agent-First & Diagnostics Live »** (`SettingsAgentHealthCard.svelte`) monté dans `SettingsSystemTab.svelte`, consommant directement le RPC `desktop.inspect` (introduit en Lot A1) avec copie 1-clic du JSON et de la commande CLI.
3. **Audit 100 % `tokens.css` clair/sombre** sur les 4 fichiers `Settings*.svelte` + `HyperframesStudioWorkspace.svelte` (suppression de tous les replis sombres codés en dur et couleurs hex hors thème) + carte de diagnostic HyperFrames actionnable + correction du bouton `Choisir un projet` dans `NavigatorWorkspace.svelte`.
4. **États vides actionnables** dans `StudioFrameReviewView.svelte` (3 onglets) et `VideoReviewStage.svelte` (aucun rendu).
5. **Clôture qualité 6/6 :** mise à jour de `parity_contract_tests.rs`, actualisation de `docs/maintenance-roadmap.md`, et validation finale complète via `Invoke-MaintenanceGate.ps1` à **6/6 PASS (FAIL: 0, WARN: 0)**.

---

## 0. Inventaire exact des fichiers

### Nouveaux fichiers UI v2 à créer (tous ≤ 12 Ko)
1. `native/track-content-desktop/resources/ui-v2/src/components/modals/CommandPaletteModal.svelte` *(palette `Ctrl+K` clavier + souris, 100 % `tokens.css`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/SettingsAgentHealthCard.svelte` *(carte live branchée sur RPC `desktop.inspect`, 100 % `tokens.css`)*

### Fichier Rust existant à modifier (1 seul fichier)
1. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les 2 nouveaux composants U1 dans `expected_paths` de `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Fichiers UI v2 existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` *(ajouter `commandPaletteOpen`, `openCommandPalette()`, `closeCommandPalette()`, `toggleCommandPalette()` ; **rester strictement ≤ 32 500 octets**)*
2. `native/track-content-desktop/resources/ui-v2/src/App.svelte` *(monter `<CommandPaletteModal />`, ajouter raccourci `Ctrl+K` / `Cmd+K` et priorité `Escape`)*
3. `native/track-content-desktop/resources/ui-v2/src/components/Titlebar.svelte` *(ajouter un bouton icône `search` compact « Palette de commandes (Ctrl+K) » dans `.tb-left` juste après `Menu`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` *(ajouter `app.commandPaletteOpen` dans `externalOverlayActive` + `$effect`, et remplacer le `CustomEvent('track-content-open-project-selector')` mort par `app.openProjectsSidebar()`)*
5. `native/track-content-desktop/resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte` *(ajouter `app.commandPaletteOpen` dans `overlayOccluding` + `$effect`, migrer 100 % des couleurs sur `tokens.css`, et rendre `.hf-card` actionnable)*
6. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/SettingsSystemTab.svelte` *(monter `<SettingsAgentHealthCard />` et nettoyer les variables CSS hors `tokens.css`)*
7. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/SettingsScreen.svelte` *(migrer 100 % des styles vers `tokens.css` sans couleurs en dur)*
8. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/SettingsOverviewTab.svelte` *(migrer 100 % des styles vers `tokens.css` sans couleurs en dur)*
9. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/SettingsDriveTab.svelte` *(migrer 100 % des styles vers `tokens.css` sans couleurs en dur)*
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/frame-review/StudioFrameReviewView.svelte` *(enrichir les 3 états vides avec des boutons d'action directs ; **rester ≤ 35 Ko**)*
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/VideoReviewStage.svelte` *(ajouter un bandeau/état vide actionnable quand `videoReview.renders.length === 0` ; **rester ≤ 22 Ko**)*

### Documentation à mettre à jour
1. `native/track-content-desktop/docs/maintenance-roadmap.md` *(ajouter une section de clôture datée 2026-12-09 résumant l'éradication `egui` E1/E2 et la refonte Agent-First UI v2 A1/S1/S2/U1)*

### Garde-fous stricts
* **Ne PAS modifier `Cargo.toml`** (0 nouvelle dépendance).
* **Ne PAS modifier `resources/ui-v2/src/lib/studio.svelte.ts`** (44 995 o) ni **`StudioPreviewStage.svelte`** (43 394 o).
* **Zéro `#[allow(dead_code)]` ajouté.**
* **0 fichier UI v2 > 45 Ko (`46 080` octets)** et **0 fichier `.rs` > 200 Ko (`204 800` octets)**.
* **Respecter les frontières d'approbation humaine :** la palette `Ctrl+K` ne déclenche **aucune** écriture destructive ni exécution automatique de script ; elle navigue, change de projet actif (non archivé) ou ouvre les écrans/modales/panneaux existants.
* **Noms d'icônes vérifiés dans `Icon.svelte` :** utiliser uniquement `search`, `close`, `play`, `home`, `scripts`, `production`, `settings`, `browser`, `timeline`, `folder`, `sparkles`, `cloud`, `plus`, `layers`, `text`, `mic`, `media`, `terminal`, `frame`, `layout`, `refresh`, `copy`.

---

## Étape 1 — Palette de commandes globale (`Ctrl+K`) + Occlusion CEF

### 1.1 `src/lib/state.svelte.ts`
- Ajouter l'état :
  ```ts
  commandPaletteOpen = $state(false);
  ```
- Ajouter 3 méthodes compactes (à côté de `openCreateModal` / `closeCreateModal`) :
  ```ts
  openCommandPalette(): void {
    this.closePopover();
    this.commandPaletteOpen = true;
  }

  closeCommandPalette(): void {
    this.commandPaletteOpen = false;
  }

  toggleCommandPalette(): void {
    if (this.commandPaletteOpen) this.closeCommandPalette();
    else this.openCommandPalette();
  }
  ```

### 1.2 Créer `src/components/modals/CommandPaletteModal.svelte` (≤ 12 Ko)
- Affichée uniquement quand `app.commandPaletteOpen` est `true`.
- Structure modale accessible (`role="dialog"`, `aria-modal="true"`, `aria-label="Palette de commandes"`, scrim cliquable fermant via `app.closeCommandPalette()`, `z-index: 1200`).
- Champ de recherche auto-focusé à l'ouverture (`$effect` sur `app.commandPaletteOpen` qui remet `query = ''`, `selectedIndex = 0` et appelle `inputEl.focus()`).
- Catalogue réactif (`$derived.by`) de commandes typées `{ id, category, label, detail, icon, shortcut?, keywords, run }` regroupant :
  1. **Vues du Studio** (les 10 vues issues de `STUDIO_VIEWS` + `STUDIO_VIEW_PHASES`, indiquant le nom de la phase dans `detail`) → `app.openStudioView(view.id)`.
  2. **Écrans principaux** (`editing_studio`, `home`, `projects`, `agent_scripts`, `production`, `motion`, `browser`, `hyperframes_studio`, `settings` via `SCREEN_META`) → `app.openScreen(id)`.
  3. **Projets actifs** (`app.activeProjects`, en excluant les archivés) → `void app.activateProject(proj.project_id)`.
  4. **Actions globales** :
     - *Nouveau projet complet…* → `app.openCreateModal()`
     - *Afficher / Masquer le panneau partagé* (`Ctrl+J`) → `app.toggleWorkPanel()`
     - *Ouvrir la visionneuse média (choisir un fichier…)* → `void app.pickAndOpenMediaInWorkPanel()`
     - *Synchroniser Google Drive maintenant* → `void app.driveSync()`
     - *Basculer thème Clair / Sombre* → `void app.setAppearance(current === 'light' ? 'dark' : 'light')`
     - *Ouvrir Santé Agent-First (Paramètres)* → `settingsStore.setTab('system'); app.openScreen('settings');`
- Filtrage insensible à la casse/accents (normalisation `NFD` + retrait diacritiques) sur `label`, `category`, `detail`, `keywords`.
- Navigation clavier complète dans l'input : `ArrowDown` / `ArrowUp` (avec boucle et `scrollIntoView({ block: 'nearest' })`), `Enter` (exécute l'élément sélectionné puis appelle `app.closeCommandPalette()`), `Escape` (`app.closeCommandPalette()`).
- Styles 100 % `tokens.css` (`--bg-panel`, `--bg-surface`, `--bg-surface-hover`, `--bg-selection`, `--separator`, `--text-primary`, `--text-secondary`, `--text-muted`, `--accent`, `--shadow-floating`), lisibles en thème clair ET sombre.

### 1.3 `src/App.svelte` & `src/components/Titlebar.svelte`
1. **Dans `App.svelte` :**
   - Importer et monter `<CommandPaletteModal />` à côté de `<ProjectCreateModal />`.
   - Dans `onKeydown` (juste après le bloc `Ctrl+J`) :
     ```ts
     if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === 'k') {
       event.preventDefault();
       app.toggleCommandPalette();
       return;
     }
     ```
   - Dans le bloc `if (event.key === 'Escape')` : tester `if (app.commandPaletteOpen) { app.closeCommandPalette(); }` **en tout premier** (avant `browser.mediaGalleryModal` et `app.popover`).
2. **Dans `Titlebar.svelte` :**
   - Dans `.tb-left`, juste après le bouton `Menu`, ajouter un bouton icône discret :
     ```svelte
     <button
       type="button"
       class="icon-btn"
       class:active={app.commandPaletteOpen}
       aria-label="Palette de commandes"
       use:tooltip={{ label: 'Palette de commandes', shortcut: 'Ctrl+K', detail: 'Rechercher un écran, une vue Studio, un projet ou une action' }}
       onclick={() => app.toggleCommandPalette()}
     >
       <Icon name="search" size={14} />
     </button>
     ```

### 1.4 Occlusion CEF + fix bouton projet (`NavigatorWorkspace.svelte` & `HyperframesStudioWorkspace.svelte`)
1. **Dans `NavigatorWorkspace.svelte` :**
   - Ajouter `app.commandPaletteOpen` dans `externalOverlayActive` **et** dans le `$effect` de suivi des dépendances de `syncViewport`.
   - Sur le bouton `Médias / Choisir un projet` de `.navigator-toolbar` : remplacer `window.dispatchEvent(new CustomEvent('track-content-open-project-selector'));` par `app.openProjectsSidebar();`.
2. **Dans `HyperframesStudioWorkspace.svelte` :**
   - Ajouter `app.commandPaletteOpen` dans `overlayOccluding` **et** dans le `$effect` de suivi des dépendances de `syncViewport`.

---

## Étape 2 — Panneau « Santé Agent-First & Diagnostics Live » (`SettingsAgentHealthCard.svelte`)

1. **Créer `src/components/screens/settings/SettingsAgentHealthCard.svelte` (≤ 10 Ko) :**
   - Interroge `bridge.call<DesktopInspectPayload>('desktop.inspect')` au montage (`onMount`) et sur clic « Actualiser ».
   - Typer proprement `DesktopInspectPayload` (correspondant à `handle_desktop_inspect` dans `shell_handlers.rs` : `schema_version`, `ui_host`, `pid`, `bridge_port`, `active_screen`, `active_studio_view`, `active_project`, `active_composition`, `agent_runtime`, `native_audio`, `browser`, `hyperframes`).
   - Afficher dans une carte `.panel-card` claire et structurée :
     - En-tête : eyebrow `Agent-First`, titre `Santé Agent-First & Diagnostics Live`, pastille de connexion WebSocket (`app.connection === 'online'` → `Connecté` en `--success`, sinon `Hors ligne / Reconnexion` en `--warning`/`--error`).
     - Grille de 4 indicateurs clés :
       1. **Hôte natif :** `ui_host` (`ui_v2_tao`), `PID`, port pont local (`bridge_port`).
       2. **Composition active :** nom + `rev.` + pistes/clips (ou `Aucune composition`).
       3. **Runtime Agents & Audio natif :** état résumé issu de `agent_runtime` et `native_audio` (sans planter si champs optionnels absents).
       4. **Surfaces CEF :** état synthétique `browser` et `hyperframes`.
     - Barre d'actions 1-clic :
       - **Actualiser** (`void refreshInspect()`)
       - **Copier JSON `desktop.inspect`** (`app.copyText(JSON.stringify(snapshot, null, 2), 'Diagnostic desktop.inspect copié.')`)
       - **Copier commande CLI** (`app.copyText('cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- agent desktop inspect --json', 'Commande CLI copiée.')`)
       - **Ouvrir Ports & Diagnostics** (`app.openWorkPanelTab('ports')`)
   - Styles 100 % `tokens.css` (zéro couleur codée en dur).
2. **Monter `<SettingsAgentHealthCard />` en tête de `src/components/screens/settings/SettingsSystemTab.svelte`.**

---

## Étape 3 — Audit 100 % `tokens.css` clair/sombre (`Settings*` & `HyperframesStudioWorkspace`)

Remplacer toutes les couleurs hexadécimales ou `rgba(15, 23, 42, ...)` codées en dur (illisibles en thème clair) par les jetons officiels de `src/styles/tokens.css` :

1. **`SettingsScreen.svelte` :**
   - `.eyebrow`, `.kpi-card:hover`, `.kpi-card.active`, `.rail-item.active .rail-bar`, `.seg-btn.active` → `var(--accent)`, `var(--accent-fg)`, `var(--accent-soft)`.
   - `.subtitle`, `.kpi-label`, `.kpi-sub`, `.rail-eyebrow`, `.rail-sub`, `.activity-line` → `var(--text-muted)`.
   - `.version-pill`, `.kpi-card`, `.activity-box`, `.seg-btn` → `var(--bg-surface)` / `var(--bg-panel)` et `1px solid var(--separator)`.
   - `.rail-item:hover` → `var(--bg-surface-hover)` ; `.rail-item.active` → `var(--bg-selection)` + `border-color: var(--accent-stroke)`.
   - `.dot` → `var(--text-muted)`, `.dot.ok` → `var(--success)`, `.dot.warn` → `var(--warning)`.
2. **`SettingsOverviewTab.svelte` :**
   - `.badge` → `background: var(--bg-surface); color: var(--text-secondary);`
   - `.badge.ok` → `background: var(--success-soft); color: var(--success);`
   - `.badge.warn` → `background: var(--warning-soft); color: var(--warning);`
   - `.k`, `.setting-label` → `var(--text-muted)` ; bordures → `var(--separator)` ; `.pill` → `background: var(--bg-surface); border: 1px solid var(--separator);` ; `.seg-item.active` → `background: var(--accent); color: var(--accent-fg);`.
3. **`SettingsDriveTab.svelte` :**
   - `.job-banner` → `background: var(--accent-soft); border: 1px solid var(--accent-stroke);`
   - `.feedback-banner.ok` → `background: var(--success-soft); border: 1px solid color-mix(in srgb, var(--success) 40%, transparent); color: var(--success);`
   - `.feedback-banner.err` → `background: var(--error-soft); border: 1px solid color-mix(in srgb, var(--error) 40%, transparent); color: var(--error);`
   - `.badge`, `.badge.ok`, `.badge.warn` → `var(--bg-surface)` / `var(--success-soft)` + `var(--success)` / `var(--warning-soft)` + `var(--warning)`.
   - `.scope-tile` → `background: var(--bg-surface); border: 1px solid var(--separator);` ; `.scope-tile.active` → `border-color: var(--accent); background: var(--accent-soft);`.
   - `.save-bar` → `background: color-mix(in srgb, var(--bg-panel) 94%, transparent); border: 1px solid var(--separator);` ; `.save-bar.dirty` → `border-color: var(--warning);`.
   - `.muted`, `.scope-desc`, `.proposal-sub`, `.proposal-desc`, `.proposal-target` → `var(--text-muted)`.
4. **`SettingsSystemTab.svelte` :**
   - `.id-row` → `border-top: 1px solid var(--separator);` ; `.k` → `var(--text-muted);`.
5. **`HyperframesStudioWorkspace.svelte` :**
   - Dans `badge` (`$derived.by`) : remplacer les hex `#2563EB`, `#227848`, `#C2410C`, `#64748B` par `'var(--accent)'`, `'var(--success)'`, `'var(--warning)'`, `'var(--error)'`, `'var(--text-muted)'`.
   - Dans `<style>` : remplacer `--border-subtle` (utiliser `--separator`), `.hf-symbol.blue` (`background: var(--accent-soft); color: var(--accent);`), `.hf-symbol.orange` (`background: var(--warning-soft); color: var(--warning);`).
   - **Carte de diagnostic actionnable (`.hf-card`) :** ajouter une barre `.hf-card-actions` en bas de `.hf-card` (lorsque `!hfState?.checking && !hfState?.starting`) :
     - Si `!app.activeProject.projectId` : bouton `class="btn sm primary"` **« Choisir un projet… »** (`app.openProjectsSidebar()`).
     - Sinon : bouton `class="btn sm primary"` **« Relancer HyperFrames »** (`hyperframes.startOrRetry(app.activeProject.projectId)`) + bouton `class="btn sm"` **« Ouvrir Ports & Diagnostics »** (`app.openWorkPanelTab('ports')`).

---

## Étape 4 — États vides actionnables (`StudioFrameReviewView.svelte` & `VideoReviewStage.svelte`)

1. **Dans `StudioFrameReviewView.svelte` :**
   - Remplacer les 3 textes secs `.empty-preview` des colonnes droites par des états vides actionnables (classe `.empty-action-box` centrée, compacte, 100 % `tokens.css`) :
     - **Onglet `timeline_images` (`Aucune image sur la timeline`) :** texte explicatif + boutons `Ouvrir Montage vidéo` (`app.openStudioView('montage_video')`) et `Ouvrir Visuels` (`app.openStudioView('script_visuals')`).
     - **Onglet `design_board` (`Aucune planche de conception`) :** texte explicatif + boutons `Actualiser la planche` (`void frameReview.refreshBoard()`) et `Ouvrir Scripts agents` (`app.openScreen('agent_scripts')`).
     - **Onglet `video_captures` (`Aucune capture extraite`) :** texte explicatif + bouton `Extraire les frames` (`disabled={!frameReview.selectedVideoPath || frameReview.extracting}`, `void frameReview.extractCaptures()`) et `Ouvrir Montage vidéo` (`app.openStudioView('montage_video')`).
   - Harmoniser `border-color` sur `var(--separator)` dans le nouveau bloc CSS ajouté.
2. **Dans `VideoReviewStage.svelte` :**
   - Importer `app` depuis `../../../lib/state.svelte`.
   - Lorsque `!hasVersion && videoReview.renders.length === 0`, afficher une barre/carte d'action claire `.vr-empty-cta` juste au-dessus des contrôles :
     - Message : *« Aucun rendu vidéo disponible pour ce projet. Lancez un export depuis le Studio pour réviser et annoter vos versions ici. »*
     - Boutons : `Ouvrir Montage vidéo` (`class="btn sm primary"`, `app.openStudioView('montage_video')`) et `Ouvrir Bibliothèque › Rendus` (`class="btn sm"`, `studio.libraryTab = 'renders'; studio.libraryDrawerOpen = true;`).

---

## Étape 5 — Contrat de modularité, Roadmap & Porte Qualité Finale 6/6

1. **Contrat de modularité (`native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`) :**
   - Ajouter les 2 nouveaux composants dans `expected_paths` de `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
     - `"resources/ui-v2/src/components/modals/CommandPaletteModal.svelte"`
     - `"resources/ui-v2/src/components/screens/settings/SettingsAgentHealthCard.svelte"`
2. **Documentation (`native/track-content-desktop/docs/maintenance-roadmap.md`) :**
   - Ajouter en fin de document une section `## Clôture du Plan Directeur Agent-First (2026-12-09)` synthétisant la suppression définitive d'`egui`/`eframe` (Lots E1/E2), l'architecture Agent-First live + audio natif UI v2 (Lot A1), l'assainissement Shell/Timelines/Workflows (Lots S1/S2) et la finition transversale U1.
3. **Validations séquentielles obligatoires (TOUTES à code retour 0) :**
   1. Fermer toute instance éventuelle de `track-content-desktop.exe` avant de lancer les tests (`Get-Process track-content-desktop -ErrorAction SilentlyContinue | Stop-Process -Force`).
   2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (`0 errors`)**
   3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0 (`dist/index.html` régénéré)**
   4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]` ajouté)**
   5. Exécuter la porte unifiée complète :
      ```powershell
      powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2
      ```
      → **BLOQUANT : `Overall Status : PASS (FAIL: 0, WARN: 0)` — 6/6 PASS** (et vérifier que `native/track-content-desktop/docs/maintenance-gate-report.md` est bien régénéré et reflète la date du jour).
   6. **Contrôle modularité strict :**
      - `state.svelte.ts` ≤ 32 500 octets
      - **0 fichier UI v2 > 46 080 octets**
      - **0 fichier `.rs` > 204 800 octets**
4. **Rapport final obligatoire :** créer `native/track-content-desktop/docs/agent-first-evolution/LOT-U1-REPORT.md` listant tous les fichiers créés/modifiés avec leurs tailles exactes en octets, les résultats exacts des 5 commandes de validation ci-dessus et le tableau récapitulatif des 6 portes de `Invoke-MaintenanceGate.ps1`.
