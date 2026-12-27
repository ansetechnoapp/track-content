# Rapport LOT-N1 — Comptes locaux et chaînes avec ADN

Date : 2026-12-11  
Spécification : `LOT-N1-SPEC.md`  
Résultat : **implémentation terminée; toutes les portes bloquantes passent.**

## Résumé de l’implémentation

- Ajout du workspace SQLite non destructif, du compte et de la chaîne par défaut, des comptes locaux, de l’authentification PIN (SHA-256 salé, 100 000 itérations), des préférences collaboratives, de l’ADN éditorial, des affectations de projets et de la projection rétrocompatible des projets existants.
- Ajout de validations strictes à partir des deux schémas v1, avec rejet des propriétés inconnues, des paramètres invalides et des mutations effectuées pendant une session protégée verrouillée. Aucun manifeste de dépendances n’a été modifié.
- Ajout des commandes CLI, des routes JSON-RPC `workspace.*`, des notifications `workspace.changed`, de l’enregistrement SSOT et des liaisons automatiques de projets créés vers la chaîne active.
- Ajout du store Svelte et de la modale comptes/connexion, chaînes/ADN et projets; intégration au bootstrap, aux notifications, à la titlebar, au popover et au filtre de projets de la Sidebar.
- Les couleurs et surfaces de la modale utilisent les variables de `tokens.css` pour les thèmes clair/sombre; seule la couleur d’accent du compte ou de la chaîne est injectée comme variable CSS dynamique.
- Les fichiers protégés sont restés inchangés. Aucun `#[allow(dead_code)]` n’a été ajouté.

## Fichiers source créés — tailles exactes

| Fichier (relatif à `native/track-content-desktop`) | Octets |
|---|---:|
| `src/workspace_hub/mod.rs` | 5 420 |
| `src/workspace_hub/auth.rs` | 1 879 |
| `src/workspace_hub/store.rs` | 33 982 |
| `src/workspace_hub/store_accounts.rs` | 8 042 |
| `src/workspace_hub/store_channels.rs` | 10 831 |
| `src/workspace_hub/validation.rs` | 13 914 |
| `src/agent_cli/workspace.rs` | 7 879 |
| `src/ui_bridge/workspace_hub.rs` | 7 358 |
| `src/agent_registry/catalog_cli_workspace.rs` | 6 076 |
| `schemas/workspace-account-request.v1.schema.json` | 2 676 |
| `schemas/workspace-channel-request.v1.schema.json` | 2 705 |
| `resources/ui-v2/src/lib/workspaceHub.svelte.ts` | 4 869 |
| `resources/ui-v2/src/components/modals/WorkspaceHubModal.svelte` | 27 892 |

## Fichiers source modifiés — tailles exactes

| Fichier (relatif à `native/track-content-desktop`) | Octets |
|---|---:|
| `src/desktop_main.rs` | 9 711 |
| `src/agent_cli.rs` | 66 837 |
| `src/agent_cli/schemas.rs` | 36 836 |
| `src/agent_registry/mod.rs` | 17 792 |
| `src/ui_bridge/mod.rs` | 45 316 |
| `src/ui_bridge/handlers.rs` | 21 405 |
| `src/ui_bridge/handlers/shell_handlers.rs` | 27 094 |
| `src/ui_bridge/handlers/projects_handlers.rs` | 12 957 |
| `src/ui_bridge/parity_contract_tests.rs` | 9 689 |
| `src/ui_bridge/cli_notify.rs` | 4 886 |
| `resources/ui-v2/src/App.svelte` | 10 621 |
| `resources/ui-v2/src/lib/types.ts` | 32 596 |
| `resources/ui-v2/src/lib/state/shellPushHandlers.ts` | 6 140 |
| `resources/ui-v2/src/components/Titlebar.svelte` | 19 310 |
| `resources/ui-v2/src/components/PopoverHost.svelte` | 28 063 |
| `resources/ui-v2/src/components/Sidebar.svelte` | 23 182 |

Le rapport `docs/maintenance-gate-report.md` a également été régénéré par la porte unifiée (1 813 octets). `resources/ui-v2/dist/` a été reconstruit par Vite : `dist/index.html` fait 534 octets; les 81 fichiers de `dist/assets/` totalisent 1 806 775 octets. Les nouveaux bundles WorkspaceHub sont `WorkspaceHubModal-BSG9Q7QL.js` (19 146 octets) et `WorkspaceHubModal-Cba_m4ye.css` (6 777 octets). Les anciens noms hashés ont été remplacés par la sortie de build courante.

### Assets présents après le build UI v2

| Asset | Octets |
|---|---:|
| `AgentScriptsScreen-CkqgoIHr.css` | 12 270 |
| `AgentScriptsScreen-D9q2rPRh.js` | 40 965 |
| `codeArtefactsStore.svelte-BKVdExIu.js` | 13 395 |
| `CommandPaletteModal-BQ_Fvf-N.css` | 3 152 |
| `CommandPaletteModal-CYL_-h1D.js` | 9 447 |
| `ExpandedPreviewModal-OoYgvjwC.js` | 1 055 |
| `ExpandedPreviewScrubber-Djp2STNl.js` | 3 877 |
| `HomeScreen-CU6-UHnf.css` | 5 785 |
| `HomeScreen-qHZuxBt0.js` | 30 600 |
| `HyperframesStudioWorkspace-D6SSR_nd.js` | 6 944 |
| `HyperframesStudioWorkspace-DnjJwQw6.css` | 2 912 |
| `index-DLbbKYmt.css` | 78 617 |
| `index-ZsUUSi5Q.js` | 240 844 |
| `LibraryDrawer-C6nPnZTZ.css` | 2 328 |
| `LibraryDrawer-DlU3xxVY.js` | 9 216 |
| `MotionMaskOverlay-CGsbQ6n3.js` | 10 135 |
| `MotionPathOverlay-CCqRLBft.js` | 5 854 |
| `MotionScreen-B81laYxv.js` | 58 253 |
| `MotionScreen-wkkgoTDC.css` | 23 762 |
| `motionStageWorldsHelpers-BaK20gMb.js` | 11 366 |
| `MotionVectorCanvasOverlay-DFkMetlY.js` | 11 198 |
| `motionVectorHelpers-DuLGxC1o.js` | 7 735 |
| `motionWorkspace.svelte-D7Rrbr6k.js` | 28 512 |
| `NavigatorWorkspace-BMtVeLcY.css` | 7 964 |
| `NavigatorWorkspace-D1uGN46i.js` | 16 596 |
| `ProductionScreen-8WjbIvRC.css` | 10 135 |
| `ProductionScreen-O0puGc0g.js` | 25 871 |
| `ProjectCreateModal-CQ_Br7lB.js` | 3 853 |
| `ProjectsScreen-B0e-N8Yd.css` | 191 |
| `ProjectsScreen-CSO7rkIR.js` | 10 742 |
| `RhythmGeneratorPanel-cAhFFD5u.js` | 4 231 |
| `RhythmGeneratorPanel-CB_J_F2X.css` | 1 107 |
| `scripts.svelte-CA2Jk-SZ.js` | 12 568 |
| `settings.svelte-DEQBlOAa.js` | 8 804 |
| `SettingsScreen-BjVUfAer.css` | 15 385 |
| `SettingsScreen-TGOFMcS8.js` | 38 088 |
| `StudioAudioView-BeQgO7IK.js` | 94 539 |
| `StudioAudioView-DzMahrNq.css` | 24 341 |
| `StudioCodeArtefactsView-Bz_9pJ6Y.js` | 25 665 |
| `StudioCodeArtefactsView-CFoY-wmp.css` | 11 531 |
| `StudioComparisonView-BfuUweyU.js` | 18 082 |
| `StudioComparisonView-BsxUdrTz.css` | 8 716 |
| `StudioFrameReviewView-DDo4mlMM.css` | 13 067 |
| `StudioFrameReviewView-vreD4OfP.js` | 51 023 |
| `StudioInspector-DO6qiuGa.js` | 62 419 |
| `StudioInspector-DXaBrlz2.css` | 6 919 |
| `StudioMontageView-C8GO_DR0.css` | 195 |
| `StudioMontageView-COtNBGtQ.js` | 11 884 |
| `StudioMotionWorkspace-B3gdxOly.css` | 21 533 |
| `StudioMotionWorkspace-n8wHWgR9.js` | 95 990 |
| `StudioPreviewStage-Cfykc032.js` | 87 840 |
| `StudioTextAudioView-BlWZwflo.js` | 72 593 |
| `StudioTextAudioView-CnZYPv95.css` | 10 541 |
| `StudioTimelineStrip-Dg1qXsJi.css` | 1 911 |
| `StudioTimelineStrip-DXFKgUdQ.js` | 86 785 |
| `StudioVideoReviewView-DTDAYXBu.js` | 50 362 |
| `StudioVideoReviewView-DZP-CVZO.css` | 18 595 |
| `StudioVisualsView-D0-u1sEb.js` | 47 641 |
| `StudioVisualsView-eYU495mn.css` | 9 781 |
| `TabEffects-DI1oAmBC.css` | 3 438 |
| `TabEffects-JqGhFWIw.js` | 6 528 |
| `TabSequences-CexJBMHo.css` | 1 989 |
| `TabSequences-Dn6SRCT2.js` | 9 536 |
| `TabSkills-BodGo5dS.js` | 9 771 |
| `TabSkills-C06cyLFT.css` | 4 992 |
| `TabTemplate-C2fHM5GO.js` | 14 685 |
| `TabTemplate-dSAmlmjq.css` | 4 093 |
| `TabText-B03ngod7.css` | 1 273 |
| `TabText-D8Dknmls.js` | 4 423 |
| `timelineMediaVisuals-CGut6DIE.js` | 3 032 |
| `timelineWheel-DmBAZ5gY.js` | 14 509 |
| `UnifiedTimelineRuler-DXWt3TAM.js` | 5 689 |
| `vendor-svelte-UMJmG5aM.js` | 50 849 |
| `videoReviewStore.svelte-Ccd3s9nf.js` | 26 488 |
| `WorkPanelDossier-D4_B3RdG.js` | 6 587 |
| `WorkPanelDossier-DQq55s0M.css` | 880 |
| `WorkPanelMediaViewer-CiEb77u-.css` | 1 447 |
| `WorkPanelMediaViewer-xhyUguWw.js` | 3 032 |
| `WorkspaceHubModal-BSG9Q7QL.js` | 19 146 |
| `WorkspaceHubModal-Cba_m4ye.css` | 6 777 |
| `WorkspaceScreens-ApIhwFQi.js` | 1 901 |

## Résultats des portes de validation

Les étapes ont été exécutées dans l’ordre prescrit, puis rejouées après les dernières corrections :

| Porte | Résultat |
|---|---|
| Garde-fous et tailles | **PASS** — fichiers protégés intacts; 0 fichier Rust >204 800 octets; 0 fichier source UI v2 >46 080 octets; `store.rs` 33 982 (<34 000); modale 27 892 (<28 000); 0 `#[allow(dead_code)]` ajouté. |
| `pnpm --dir native\track-content-desktop\resources\ui-v2 check` | **PASS** — 0 erreur; 75 avertissements Svelte dans 34 fichiers. |
| `pnpm --dir native\track-content-desktop\resources\ui-v2 build` | **PASS** — build Vite terminé; 81 assets produits. |
| `cargo clippy --manifest-path native\track-content-desktop\Cargo.toml --bins --tests --jobs 2 -- -D warnings` | **PASS** — 0 avertissement et 0 erreur. |
| Test `workspace_hub` | **PASS** — 7 réussis, 0 échec. |
| Test `agent_registry` | **PASS** — 19 réussis, 0 échec. |
| Test `parity_contract_tests` | **PASS** — 3 réussis, 0 échec. |
| Test `schemas` | **PASS** — 12 réussis, 0 échec. |
| `cargo run ... -- workspace status` | **PASS**, code 0; JSON valide, compte et chaîne par défaut présents, session non verrouillée, 16 projets associés. |
| `cargo run ... -- agent search "niche compte chaine"` | **PASS**, code 0; JSON valide, 18 résultats; les 12 commandes `cli.workspace.*` sont les 12 premiers résultats. |
| `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS** — hygiène, budget de modularité, Clippy, build/check UI; les tests complets sont sautés par l’option demandée et ont été exécutés séparément ci-dessus. |

Le contrôle Svelte indique des avertissements mais aucune erreur; l’avertissement d’accessibilité de la nouvelle modale a été corrigé. Les avertissements ne bloquent pas `svelte-check`.

## Sorties JSON des smoke tests

Les extraits ci-dessous reprennent les champs observés dans les sorties complètes. Les identifiants de projets locaux sont omis du rapport.

`workspace status` :

```json
{
  "accountCount": 1,
  "activeAccount": {
    "accountId": "acc_default",
    "handle": "principal",
    "hasPin": false
  },
  "activeChannel": {
    "channelId": "ch_default",
    "name": "Chaîne Principale",
    "projectCount": 16
  },
  "channelCount": 1,
  "locked": false,
  "projectCount": 16
}
```

`agent search "niche compte chaine"` — projection vérifiée des 12 premiers résultats du JSON :

```json
{
  "protocol": "track-content-agent-search-response.v1",
  "query": "niche compte chaine",
  "resultCount": 18,
  "workspaceResults": [
    { "id": "cli.workspace.channel.list", "ui_rpc_equivalents": ["workspace.channel.list"] },
    { "id": "cli.workspace.channel.create", "ui_rpc_equivalents": ["workspace.channel.create"] },
    { "id": "cli.workspace.channel.activate", "ui_rpc_equivalents": ["workspace.channel.activate"] },
    { "id": "cli.workspace.channel.assign_project", "ui_rpc_equivalents": ["workspace.channel.assign_project"] },
    { "id": "cli.workspace.channel.update", "ui_rpc_equivalents": ["workspace.channel.update"] },
    { "id": "cli.workspace.status", "ui_rpc_equivalents": ["workspace.status"] },
    { "id": "cli.workspace.account.list", "ui_rpc_equivalents": ["workspace.account.list"] },
    { "id": "cli.workspace.account.login", "ui_rpc_equivalents": ["workspace.account.login"] },
    { "id": "cli.workspace.account.unlock", "ui_rpc_equivalents": ["workspace.account.unlock"] },
    { "id": "cli.workspace.account.create", "ui_rpc_equivalents": ["workspace.account.create"] },
    { "id": "cli.workspace.account.lock", "ui_rpc_equivalents": ["workspace.account.lock"] },
    { "id": "cli.workspace.account.update", "ui_rpc_equivalents": ["workspace.account.update"] }
  ]
}
```

## Fichiers protégés et état initial

Vérification finale : aucun changement dans `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts` ou `scripts/bridge-watch.ps1`. Aucun nouvel `#[allow(dead_code)]` n’a été ajouté; les occurrences préexistantes dans d’autres modules n’ont pas été modifiées.

Les changements préexistants dans `docs/INDEX.md` et les documents non suivis déjà présents dans `docs/channel-autopilot-evolution/` ont été préservés. La porte de maintenance a écrit `docs/maintenance-gate-report.md` et en a également produit la copie configurée dans le dossier Drive de rapports.

## Revalidation post-audit N1

Date : 2026-12-11. Les 4 correctifs de `LOT-N1-AUDIT.md` ont été appliqués sans toucher aux fichiers protégés et sans ajouter de `#[allow(dead_code)]`.

### Correctifs appliqués

| # | Correctif | Fichiers |
|---:|---|---|
| 1 | Occlusion CEF : `workspaceHub.modalOpen` et `workspaceHub.locked` masquent/reculent `sites_slot` et `hyperframes_slot` | `NavigatorWorkspace.svelte`, `HyperframesStudioWorkspace.svelte` |
| 2 | `current_pin` exigé uniquement lors d’un changement ou d’une suppression de PIN; `"pin": null` efface le PIN et déverrouille la session; un seul appel `ensure_account_channel` | `store_accounts.rs`, `WorkspaceHubModal.svelte` (bouton `Retirer le PIN`), `store.rs` (nouveau test) |
| 3 | Session verrouillée : raccourcis globaux ignorés (`Ctrl+K`, `Ctrl+J`, `Ctrl+Shift+1..5`, `Ctrl+Shift+B`) et `Escape` ferme `WorkspaceHubModal` | `App.svelte` |
| 4 | Finitions modale (`+ Nouvelle niche`, `Activer cette chaîne`, réalignement après archivage, option vide désactivée) et fallback RPC aplati nettoyé des clés d’enveloppe | `WorkspaceHubModal.svelte`, `ui_bridge/workspace_hub.rs` |

### Résultats des portes

Les étapes ont été exécutées séquentiellement; toutes retournent le code 0.

| Porte | Résultat |
|---|---|
| Fichiers protégés et tailles | **PASS** — aucun diff dans `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts`, `scripts/bridge-watch.ps1`; 0 fichier Rust >204 800 o; 0 fichier source UI v2 >46 080 o; `store.rs` 35 852 (<36 000); `WorkspaceHubModal.svelte` 29 151 (<30 000); 0 `#[allow(dead_code)]` ajouté (27 occurrences préexistantes inchangées). |
| `pnpm --dir native\track-content-desktop\resources\ui-v2 check` | **PASS** — 0 erreur; 75 avertissements Svelte dans 34 fichiers (inchangé). |
| `pnpm --dir native\track-content-desktop\resources\ui-v2 build` | **PASS** — build Vite terminé; 81 assets produits. |
| `cargo clippy --manifest-path native\track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | **PASS** — 0 avertissement et 0 erreur. |
| Test `workspace_hub` | **PASS** — 8 réussis, 0 échec; `pin_update_and_clear_enforces_current_pin_only_for_pin_changes` inclus. |
| Test `agent_registry` | **PASS** — 19 réussis, 0 échec. |
| Test `parity_contract_tests` | **PASS** — 3 réussis, 0 échec. |
| `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS** — hygiène, budget de modularité, Cargo Check/Clippy, build/check UI; tests complets sautés par l’option et exécutés séparément ci-dessus. Rapport : 2026-12-11 15:08:42, 162,3 s. |

### Assets UI v2 après reconstruction

`dist/index.html` fait 534 octets; les 81 fichiers de `dist/assets/` totalisent 1 807 748 octets. Le bundle de la modale est `WorkspaceHubModal-DjMamMMg.js` (19 961 octets) et sa feuille `WorkspaceHubModal-Cba_m4ye.css` (6 777 octets); l’entrée principale est `index-wclCnSGM.js` (240 889 octets). Les anciens noms hashés ont été remplacés par la sortie du build courant.
