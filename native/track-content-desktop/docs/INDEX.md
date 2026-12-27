# Index documentaire — Track Content Desktop

Point d'entrée unique de la documentation technique dans `native/track-content-desktop/`.

---

## 1. Référence architecture & maintenance (prioritaire)
| Document | Rôle |
| :--- | :--- |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Cartographie complète des couches Rust (`src/services/` inclus), UI v2, CEF, Agent-First, Drive et Packaging. |
| [free-cloud-architecture/MASTER-PLAN.md](free-cloud-architecture/MASTER-PLAN.md) | Plan directeur « Architecture Cloud Gratuite 0 € & Sans Carte Bancaire » (Cascade STT Gemini/Groq/Cloudflare, Coffre d'Actifs 116 Go+ HF/GitHub/B2 + Cache LRU, Index Edge D1 & garde-fou `BILLING_REQUIRED_BLOCKED` — Lots FREE-1 → FREE-3). |
| [native-export-unified/MASTER-PLAN.md](native-export-unified/MASTER-PLAN.md) | Plan directeur « Export final unique `NativeUnified` » (FFmpeg + page de scène partagée avec l'aperçu, cache par segments — Lots EXP-1 → EXP-4). Résultats : [ALL-LOTS-FINAL-REPORT.md](native-export-unified/ALL-LOTS-FINAL-REPORT.md). |
| [core-architecture-evolution/MASTER-PLAN.md](core-architecture-evolution/MASTER-PLAN.md) | Plan directeur « Core Architecture & Performance » (Option A : retrait Studio/CEF HyperFrames, CEF sobre façon Sidekick/Zen, Veille Tech Capability Lab, Cargo Workspace, Timeline `<canvas>` unifiée, Compositeur WebGL 2 & fin de PixiJS — Lots PERF-1A → PERF-4B). |
| [niche-planner-evolution/MASTER-PLAN.md](niche-planner-evolution/MASTER-PLAN.md) | Plan directeur Forge de Niche Multi-Créateurs, Niche Skill Packs & Planificateur Actif sur Toile Futuriste (Lots F1–F4). |
| [channel-autopilot-evolution/MASTER-PLAN.md](channel-autopilot-evolution/MASTER-PLAN.md) | Plan directeur Multi-Chaînes (Niches), Hub Créateurs, Banc de Test Capacités (`Capability Lab`) & Production Autopilote (Lots N1–N4). |
| [stage-director-evolution/MASTER-PLAN.md](stage-director-evolution/MASTER-PLAN.md) | Plan directeur Stage Director & Mode Plateau 2.5D Agent-First (Lots D1–D4). |
| [agent-control-evolution/MASTER-PLAN.md](agent-control-evolution/MASTER-PLAN.md) | Plan directeur Registre SSOT, Observabilité & Pilotage Agent 100 % Scriptable (Lots C1–C4). |
| [agent-first-evolution/MASTER-PLAN.md](agent-first-evolution/MASTER-PLAN.md) | Plan directeur Agent-First & évolution post-`egui` (lots E1, E2, A1…). |
| [bridge-v3/BRIDGE-V3-SPEC.md](bridge-v3/BRIDGE-V3-SPEC.md) | Spécification Auto-Bridge v3 : purge ZIP `keep 3`, `repo-pulse.json`, `query-request.txt`, logs bornés `live/`, fast-path non bloquant et `perf-baseline.json`. |
| [performance-evolution/MASTER-PLAN.md](performance-evolution/MASTER-PLAN.md) | Plan directeur Performance & Optimisation (Lots P1 SQLite, P2 UI v2 lazy-loading, P3 boucle hôte événementielle, P4–P5). |
| [maintenance-roadmap.md](maintenance-roadmap.md) | Plan de maintenance autonome : nettoyage intelligent, pipeline Clippy vert, découpage des monolithes. |
| [../README.md](../README.md) | Présentation générale, démarrage local et commandes principales du dépôt desktop. |
| [ui-v2-migration.md](ui-v2-migration.md) | Journal historique clôturé de la migration `egui` -> UI v2 (remplacé par `MASTER-PLAN.md`). |
| [rust-quality-reform.md](rust-quality-reform.md) | Réforme qualité Rust, conventions de modularité et réduction de dette technique. |

---

## 2. Interface, UX & Produit
| Document | Rôle |
| :--- | :--- |
| [interface-ui-ux-reference.md](interface-ui-ux-reference.md) | Spécification exhaustive de l'interface UI/UX (attention : 794 Ko — candidat au découpage par écran). |
| [desktop-panel-layout-plan.md](desktop-panel-layout-plan.md) | Architecture des panneaux redimensionnables et du panneau partagé. |
| [native-project-creation-ux-plan.md](native-project-creation-ux-plan.md) | Flux natif de création de dossier et projet vidéo. |
| [product-simplification.md](product-simplification.md) | Simplification des parcours produit et hiérarchie fonctionnelle. |
| [project-registry-sync-plan.md](project-registry-sync-plan.md) | Synchronisation du registre canonique des projets. |
| [tool-parity.md](tool-parity.md) | Matrice de parité fonctionnelle des outils. |

---

## 3. Navigateur intégré, Runtimes & Packaging
| Document | Rôle |
| :--- | :--- |
| [browser-lazy-startup/MASTER-PLAN.md](browser-lazy-startup/MASTER-PLAN.md) | Plan directeur consolidé Cloud + Local « Démarrage sur Dernière Session & Chargement Paresseux des Onglets en Veille » (Lot P0 fiabilisation veille native CEF, Lot P1 session par défaut + `browser-tabs.json` v3 + UX rail, Lot P2 démarrage paresseux protocole CEF `14`). |
| [architecture-review/EXTENSIONS-ET-ACCES-AGENTS-RAPPORT.md](architecture-review/EXTENSIONS-ET-ACCES-AGENTS-RAPPORT.md) | Rapport du 27 décembre 2026 : extensions partagées, pilotage par script, préoccupations et décisions à prendre. |
| [browser-profile-sessions/MASTER-PLAN.md](browser-profile-sessions/MASTER-PLAN.md) | Plan directeur « Profil Navigateur Partagé, Extensions Multi-Sessions & UX Sessions Sidekick » (Lots S1 → S2, protocole CEF v13, automatisation des extensions). |
| [browser-ux-evolution/MASTER-PLAN.md](browser-ux-evolution/MASTER-PLAN.md) | Plan directeur consolidé Cloud + Local « Refonte Navigateur Intégré » (Option 1 : B0 maquettes, B1 rebranchement capture/import/médias, B2 refonte Titlebar + rail 224/48 px, B3 protocole CEF v11 favicons + raccourcis, B4 occlusion partielle optionnelle). |
| [sites-integration.md](sites-integration.md) | Intégration navigateur CEF, onglets, sessions et capture média. |
| [../browser-runtime/README.md](../browser-runtime/README.md) | Architecture du binaire isolé `track-content-browser.exe` (CEF, IPC, garde-fous Win32). |
| [broll-browser-workflow.md](broll-browser-workflow.md) | Workflow de recherche et d'import B-roll via navigateur intégré. |
| [google-flow-images.md](google-flow-images.md) | Workflow de génération et collecte d'images Google Flow. |
| [motion-sequence-render-handoff.md](motion-sequence-render-handoff.md) | Contrat de handoff et rendu des séquences motion. |
| [desktop-hybrid-plan.md](desktop-hybrid-plan.md) | Plan d'architecture hybride desktop. |
| [desktop-hybrid-validation.md](desktop-hybrid-validation.md) | Cahier de validation hybride desktop. |
| [../packaging/README.md](../packaging/README.md) | Packaging Windows, installateurs, runtime et scripts de maintenance (`Invoke-WorkspaceCleanup.ps1`). |
| [packaging-validation.md](packaging-validation.md) | Procédure et résultats de validation du packaging. |

---

## 4. Couche Agent-First & Scripts
| Document | Rôle |
| :--- | :--- |
| [agent-first/INDEX.md](agent-first/INDEX.md) | Index dédié aux commandes et workflows Agent-First. |
| [agent-first/coverage-matrix.md](agent-first/coverage-matrix.md) | Matrice de couverture des capacités exposées aux agents. |
| [agent-first/acces-complet.md](agent-first/acces-complet.md) | Appeler toute action de l'interface, gérer extensions et sessions, cliquer les boîtes Windows, essayer dans une copie jetable. |
| [agent-first/live-control.md](agent-first/live-control.md) | Contrôle temps réel de l'application par agents. |
| [agent-first/quiz-studio-commands.md](agent-first/quiz-studio-commands.md) | Commandes dédiées au Quiz Studio. |
| [agent-first/timeline-cutting-workflow.md](agent-first/timeline-cutting-workflow.md) | Workflow de découpe timeline piloté par agent. |
| [agent-first-cli.md](agent-first-cli.md) | Spécification de la CLI Agent-First. |
| [../AGENT-SCRIPTS.md](../AGENT-SCRIPTS.md) | Guide complet des scripts d'automatisation agents. |

---

## 5. Audits historiques (figés — à archiver dans `docs/archive/`)
Ces rapports ponctuels datés sont conservés pour traçabilité historique et ne doivent plus être confondus avec les spécifications vivantes :
- [agent-first-cli-audit-2026-10-03.md](agent-first-cli-audit-2026-10-03.md) (audit CLI du 2026-10-03)
- [import-audit-2026-10-03.md](import-audit-2026-10-03.md) (audit import du 2026-10-03)
- [tool-parity-audit-2026-10-03.md](tool-parity-audit-2026-10-03.md) (audit parité outils du 2026-10-03)
