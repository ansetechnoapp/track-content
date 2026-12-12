# Rapport LOT-F4 — Forge visuelle, benchmark Petit Agent et clôture qualité

Date : 2026-12-12
Spécification : `LOT-F4-SPEC.md`

## Résultat

Les étapes 0 à 3 sont implémentées : HUD sans collision, recentrage déterministe
et inspecteur initialement fermé; mode visuel Forge de Niche; import express,
constellation, style multi-créateurs, Skills et gabarit; trois tests intégrés
hors ligne; contrats de modularité et occlusion CEF.

Le résultat d'import présente les totaux et le détail par chaîne. L'état sans
gabarit indique les 18 étapes attendues. Un toast `warning` est maintenant un
type visuel pris en charge (`ToastKind` et `shell.css`), sans toucher au fichier
protégé `state.svelte.ts`.

## Fichiers de l'implémentation et tailles exactes

Octets sur disque après les validations. Les fichiers F3 utilisés par le test
statique et le contrat de présence, mais non modifiés par F4, ne sont pas
présentés comme des changements F4.

| État | Fichier | Octets |
|---|---|---:|
| Modifié | `resources/ui-v2/src/lib/activePlanner.svelte.ts` | 17 955 |
| Modifié | `resources/ui-v2/src/components/planner/PlannerCanvasScreen.svelte` | 8 669 |
| Modifié | `resources/ui-v2/src/components/planner/PlannerCanvasStage.svelte` | 11 278 |
| Modifié | `resources/ui-v2/src/components/planner/PlannerNodeInspector.svelte` | 14 158 |
| Modifié | `resources/ui-v2/src/styles/planner-canvas.css` | 13 127 |
| Modifié | `src/active_planner/mod.rs` | 11 200 |
| Modifié | `src/ui_bridge/parity_contract_tests.rs` | 14 147 |
| Modifié | `src/ui_v2/mod.rs` | 29 558 |
| Modifié — support du toast warning | `resources/ui-v2/src/lib/types.ts` | 32 629 |
| Modifié — style tokenisé du toast warning | `resources/ui-v2/src/styles/shell.css` | 37 442 |
| Créé | `resources/ui-v2/src/components/planner/PlannerNicheForgeView.svelte` | 12 272 |
| Créé | `resources/ui-v2/src/styles/planner-niche-forge.css` | 7 279 |
| Créé | `src/active_planner/benchmark_e2e_tests.rs` | 18 554 |
| Créé | `docs/niche-planner-evolution/LOT-F4-REPORT.md` | 12536 |

Le build UI a régénéré `dist/index.html` et ses 93 assets. Le manifeste complet
des fichiers générés, avec leurs tailles exactes, figure en fin de rapport.
Total mesuré : 94 fichiers, 1 994 268 octets.

## Contrôles statiques et plafonds

- `<form` : **0** occurrence dans `SidebarActivePlanTracker.svelte` et
  `components/planner/*`.
- Couleur hexadécimale codée en dur : **0** dans `planner-canvas.css`,
  `planner-niche-forge.css` et `components/planner/*`. Les deux feuilles F4
  utilisent les tokens partagés Clair/Sombre.
- `#[allow(dead_code)]` ajouté : **0**.
- Mojibake dans les nouveaux fichiers et composants F4 : **0**.
- `resources/ui-v2/src/` : **0** fichier de 46 080 octets ou plus.
- `src/` Rust : **0** fichier de 204 800 octets ou plus.
- Le test `planner_canvas_and_niche_forge_ui_enforce_zero_form_tokens_css_and_size_budgets`
  contrôle également les chemins, formulaires, hexadécimaux et tailles des
  fichiers d'interface attendus.

Le plafond UI est vérifié sur les sources `resources/ui-v2/src/`, comme le fait
la porte de modularité du script de maintenance. Les bundles compilés de `dist/`
ne sont pas des fichiers source et certains dépassent 45 Ko (notamment le
bundle d'entrée); ils sont néanmoins listés avec leur taille exacte ci-dessous.

## Portes de validation

Les huit portes ciblées et la porte complète ont été exécutées dans l'ordre.

| # | Porte | Résultat exact |
|---:|---|---|
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS** — `svelte-check found 0 errors and 75 warnings in 34 files`. Aucun diagnostic dans les fichiers F4. |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS** — 424 modules transformés; build en 27,62 s; `dist/index.html` et 93 assets reconstruits. Bundle d'entrée : 278 175 octets. |
| 3 | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | **PASS** — exit 0, zéro avertissement Clippy. |
| 4 | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop active_planner --jobs 2` | **PASS** — 20 réussis, 0 échec, 0 ignoré. Les trois tests `benchmark_e2e_tests` passent. |
| 5 | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge --jobs 2` | **PASS** — 13 réussis, 0 échec, 0 ignoré. |
| 6 | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` | **PASS** — 3 réussis, 0 échec, 0 ignoré. |
| 7 | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2` | **PASS** — 23 réussis, 0 échec, 0 ignoré. |
| 8 | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop ui_v2 --jobs 2` | **PASS** — 33 réussis, 0 échec, 0 ignoré. |
| 9 | `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2` — sans `-SkipTests` | **PASS — 6/6** — `FAIL: 0, WARN: 0`. Hygiène, modularité, compilation, Clippy, tests complets et UI v2 passent. |

Détail de la suite Cargo complète de la porte 9 :

- Binaire 1 : 1 442 réussis, 0 échec, 3 ignorés, en 199,28 s.
- Binaire 2 : 1 442 réussis, 0 échec, 3 ignorés, en 193,06 s.
- Tests d'intégration : 7 réussis, 0 échec, 0 ignoré, en 16,10 s.
- Porte UI de la maintenance : 0 erreur `svelte-check`; 93 assets; entrée
  271,7 Ko, plus grand chunk 271,7 Ko, total dist 1 947,5 Ko.

Après renforcement des assertions E2E (4 résolutions humaines, sources issues
des créateurs réellement importés et nettoyage des bases temporaires), les neuf
portes ont été réexécutées séquentiellement; les résultats ci-dessus sont ceux
de cette exécution finale.

Le premier passage de la porte complète a révélé une liste de ressources UI
embarquées qui ne correspondait pas aux assets alors présents dans `dist/` :
Cargo ne trouvait pas 94 chemins compilés. La porte UI a reconstruit le
répertoire. La porte complète a ensuite été rejouée sans `-SkipTests` et a
terminé **6/6 PASS**; après ce passage, les 94 références embarquées existent
bien dans `dist/` (0 manquante). Ce premier échec est conservé ici pour rendre
la validation entièrement traçable.

## Fichiers protégés

Les SHA-256 relevés au début et à la fin de la tâche sont identiques pour tous
les fichiers protégés; aucun octet n'a été changé par F4.

| Fichier protégé | Octets |
|---|---:|
| `Cargo.toml` | 3 346 |
| `Cargo.lock` | 116 939 |
| `resources/ui-v2/package.json` | 466 |
| `resources/ui-v2/pnpm-lock.yaml` | 29 399 |
| `src/storage.rs` | 203 436 |
| `resources/ui-v2/src/lib/studio.svelte.ts` | 44 995 |
| `resources/ui-v2/src/lib/state.svelte.ts` | 31 917 |
| `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | 44 176 |
| `scripts/bridge-watch.ps1` | 105 801 |
| `src/active_planner/tests.rs` | 30 874 |

`src/active_planner/tests.rs` avait déjà un état Git `AM` au début de la tâche;
son empreinte SHA-256 n'a pas changé. Les tests F4 sont isolés dans
`benchmark_e2e_tests.rs`.

## Tailles exactes des assets `dist/`

| Fichier | Octets |
|---|---:|
| `assets/AgentScriptsScreen-5NorqA8u.js` | 40 965 |
| `assets/AgentScriptsScreen-CkqgoIHr.css` | 12 270 |
| `assets/CapabilityGapDrawer-DgMOCdzS.js` | 7 737 |
| `assets/CapabilityGapDrawer-geuPUlrn.css` | 2 329 |
| `assets/codeArtefactsStore.svelte-TieZa4g3.js` | 13 395 |
| `assets/CommandPaletteModal-B70tc8pd.js` | 9 464 |
| `assets/CommandPaletteModal-BQ_Fvf-N.css` | 3 152 |
| `assets/CreatorsRadarView-Culr9nPM.js` | 13 277 |
| `assets/CreatorsRadarView-Dm3g5l09.css` | 8 843 |
| `assets/CreatorsVideoPlayerModal-lrAFNymM.js` | 10 691 |
| `assets/CreatorsVideoPlayerModal-SQU8NUYv.css` | 5 774 |
| `assets/ExpandedPreviewModal-y5Mabojh.js` | 1 050 |
| `assets/ExpandedPreviewScrubber-BdyKRNNK.js` | 3 872 |
| `assets/HomeCapabilityLabPanel-C7yOc0En.js` | 9 305 |
| `assets/HomeCapabilityLabPanel-Cl3DroGR.css` | 4 144 |
| `assets/HomeScreen-CU6-UHnf.css` | 5 785 |
| `assets/HomeScreen-Dz3grDGm.js` | 30 996 |
| `assets/HyperframesStudioWorkspace-DnjJwQw6.css` | 2 912 |
| `assets/HyperframesStudioWorkspace-DO4CNz7W.js` | 7 055 |
| `assets/index-B2r_K-lV.js` | 278 175 |
| `assets/index-DRa1v6EK.css` | 82 213 |
| `assets/LibraryDrawer-C6nPnZTZ.css` | 2 328 |
| `assets/LibraryDrawer-v-YzbAhb.js` | 9 216 |
| `assets/MotionMaskOverlay-Be0F02bk.js` | 10 135 |
| `assets/MotionPathOverlay-BSALLazv.js` | 5 854 |
| `assets/MotionScreen-DBzahcGm.js` | 58 253 |
| `assets/MotionScreen-wkkgoTDC.css` | 23 762 |
| `assets/motionStageWorldsHelpers-BaK20gMb.js` | 11 366 |
| `assets/MotionVectorCanvasOverlay-CUlmnK0s.js` | 11 198 |
| `assets/motionVectorHelpers-DuLGxC1o.js` | 7 735 |
| `assets/motionWorkspace.svelte-B-GHaEbB.js` | 28 512 |
| `assets/NavigatorWorkspace-BMtVeLcY.css` | 7 964 |
| `assets/NavigatorWorkspace-Czfh7sM-.js` | 16 710 |
| `assets/PlannerCanvasScreen-Cc3D3_qz.css` | 25 970 |
| `assets/PlannerCanvasScreen-DpCw0QzZ.js` | 41 469 |
| `assets/ProductionScreen-BAUP-6XQ.css` | 10 666 |
| `assets/ProductionScreen-Be0Bac0p.js` | 21 586 |
| `assets/ProjectCreateModal-d1Owo1Cu.js` | 3 853 |
| `assets/ProjectsScreen--P4EoX6F.js` | 10 747 |
| `assets/ProjectsScreen-B0e-N8Yd.css` | 191 |
| `assets/RhythmGeneratorPanel-Bp2bsUyj.js` | 4 231 |
| `assets/RhythmGeneratorPanel-CB_J_F2X.css` | 1 107 |
| `assets/scripts.svelte-CwQ7hREn.js` | 12 568 |
| `assets/settings.svelte-D_BfQk1K.js` | 8 804 |
| `assets/SettingsScreen-BjVUfAer.css` | 15 385 |
| `assets/SettingsScreen-BoJBIPZU.js` | 38 084 |
| `assets/StudioAudioView-B6HJzMiL.js` | 94 539 |
| `assets/StudioAudioView-DzMahrNq.css` | 24 341 |
| `assets/StudioCodeArtefactsView-CFoY-wmp.css` | 11 531 |
| `assets/StudioCodeArtefactsView-DVMtg_s_.js` | 25 665 |
| `assets/StudioComparisonView-CtFy58ru.css` | 9 327 |
| `assets/StudioComparisonView-DH_tp1H6.js` | 18 944 |
| `assets/StudioFrameReviewView-BDVuwTsS.js` | 51 023 |
| `assets/StudioFrameReviewView-DDo4mlMM.css` | 13 067 |
| `assets/StudioInspector-aWZUfq5Y.js` | 62 414 |
| `assets/StudioInspector-DXaBrlz2.css` | 6 919 |
| `assets/StudioMontageView-BqEaGhlB.js` | 11 889 |
| `assets/StudioMontageView-C8GO_DR0.css` | 195 |
| `assets/StudioMotionWorkspace-B3gdxOly.css` | 21 533 |
| `assets/StudioMotionWorkspace-DeprXZQu.js` | 95 990 |
| `assets/StudioPreviewStage-rQMHCISO.js` | 87 840 |
| `assets/StudioTextAudioView-BRP083bw.js` | 72 593 |
| `assets/StudioTextAudioView-CnZYPv95.css` | 10 541 |
| `assets/StudioTimelineStrip-BIEhM4J8.js` | 86 780 |
| `assets/StudioTimelineStrip-Dg1qXsJi.css` | 1 911 |
| `assets/StudioVideoReviewView-DyRSholS.js` | 50 372 |
| `assets/StudioVideoReviewView-DZP-CVZO.css` | 18 595 |
| `assets/StudioVisualsView-BQOQd6ZG.js` | 47 641 |
| `assets/StudioVisualsView-eYU495mn.css` | 9 781 |
| `assets/TabEffects-DI1oAmBC.css` | 3 438 |
| `assets/TabEffects-DS8Pv6gv.js` | 6 528 |
| `assets/TabSequences-CexJBMHo.css` | 1 989 |
| `assets/TabSequences-DVed1yL1.js` | 9 536 |
| `assets/TabSkills-C06cyLFT.css` | 4 992 |
| `assets/TabSkills-KDRTGirA.js` | 9 771 |
| `assets/TabTemplate-dSAmlmjq.css` | 4 093 |
| `assets/TabTemplate-DwWT8UEg.js` | 14 690 |
| `assets/TabText-B03ngod7.css` | 1 273 |
| `assets/TabText-DkVTtOjD.js` | 4 423 |
| `assets/timelineMediaVisuals-CGut6DIE.js` | 3 032 |
| `assets/timelineWheel-BTIck3cl.js` | 14 509 |
| `assets/UnifiedTimelineRuler-DRlInXtR.js` | 5 684 |
| `assets/vendor-svelte-8kr981JK.js` | 50 867 |
| `assets/videoReviewStore.svelte-DBGyr2Q0.js` | 26 488 |
| `assets/WorkPanelDecisionQueue-C5lCU23c.js` | 10 980 |
| `assets/WorkPanelDecisionQueue-CBUrF3MM.css` | 6 327 |
| `assets/WorkPanelDossier-Bcj9D2uJ.js` | 6 587 |
| `assets/WorkPanelDossier-DQq55s0M.css` | 880 |
| `assets/WorkPanelMediaViewer-CiEb77u-.css` | 1 447 |
| `assets/WorkPanelMediaViewer-CyPRvJOL.js` | 3 032 |
| `assets/WorkspaceHubModal-Cba_m4ye.css` | 6 777 |
| `assets/WorkspaceHubModal-ljmGkvqT.js` | 19 961 |
| `assets/WorkspaceScreens-CkeJk8HM.js` | 1 901 |
| `index.html` | 534 |

Taille de ce rapport, ligne incluse : 12536 octets.
