# Index documentaire — Track Content Desktop

Point d'entrée unique de la documentation technique dans `backend/desktop/` (interface dans `frontend/desktop-ui/`).

---

## 1. Référence architecture, stabilisation & maintenance (prioritaire)
| Document | Rôle |
| :--- | :--- |
| [stabilization-pro/MASTER-PLAN.md](stabilization-pro/MASTER-PLAN.md) | **Plan directeur actif — Stabilisation Professionnelle Niveau Tier-1 (Feature Freeze · Lots `STAB-1` → `STAB-4`, consensus Cloud + Local `66 → 90+ / 100`).** |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Cartographie à jour des couches Rust (`crates/tc-*`, `61` modules `ui_bridge`, `62` `agent_cli`, `134` schémas v1), UI v2, CEF, Drive et Packaging. |
| [autonomous-factory/MASTER-PLAN.md](autonomous-factory/MASTER-PLAN.md) | Plan directeur « Usine Autonome Multi-Chaînes & Mémoire Hybride » (`dispatch_supervisor`, `factory_orchestrator`, `memory_index`). |
| [free-cloud-architecture/MASTER-PLAN.md](free-cloud-architecture/MASTER-PLAN.md) | Plan directeur « Architecture Cloud Gratuite 0 € & Sans Carte Bancaire » (Cascade STT Gemini/Groq/Cloudflare, Coffre d'Actifs HF/GitHub/B2 + Cache LRU, Index Edge D1 — Lots FREE-1 → FREE-5). |
| [native-export-unified/MASTER-PLAN.md](native-export-unified/MASTER-PLAN.md) | Plan directeur « Export final unique `NativeUnified` » (FFmpeg + `tc-scene-engine.js` partagé avec l'aperçu, cache par segments — Lots EXP-1 → EXP-4.1). |
| [core-architecture-evolution/MASTER-PLAN.md](core-architecture-evolution/MASTER-PLAN.md) | Plan directeur « Core Architecture & Performance » (retrait HyperFrames, CEF sobre, Cargo Workspace, Timeline `<canvas>`, WebGL 2 — Lots PERF-1A → PERF-4). |
| [niche-planner-evolution/MASTER-PLAN.md](niche-planner-evolution/MASTER-PLAN.md) | Plan directeur Forge de Niche Multi-Créateurs, Niche Skill Packs & Planificateur Actif (Lots F1–F4). |
| [channel-autopilot-evolution/MASTER-PLAN.md](channel-autopilot-evolution/MASTER-PLAN.md) | Plan directeur Multi-Chaînes (Niches), Hub Créateurs, Capability Lab & Production Autopilote (Lots N1–N4). |
| [stage-director-evolution/MASTER-PLAN.md](stage-director-evolution/MASTER-PLAN.md) | Plan directeur Stage Director & Mode Plateau 2.5D Agent-First (Lots D1–D4). |
| [agent-control-evolution/MASTER-PLAN.md](agent-control-evolution/MASTER-PLAN.md) | Plan directeur Registre SSOT, Observabilité & Pilotage Agent 100 % Scriptable (Lots C1–C4). |
| [agent-first-evolution/MASTER-PLAN.md](agent-first-evolution/MASTER-PLAN.md) | Plan directeur Agent-First & évolution post-`egui` (clôturé). |
| [bridge-v3/BRIDGE-V3-SPEC.md](bridge-v3/BRIDGE-V3-SPEC.md) | Spécification Auto-Bridge v3 : purge ZIP `keep 3`, `repo-pulse.json`, `query-request.txt`, logs bornés `live/`, fast-path non bloquant et `perf-baseline.json`. |
| [performance-evolution/MASTER-PLAN.md](performance-evolution/MASTER-PLAN.md) | Plan directeur Performance & Optimisation (SQLite WAL, UI v2 lazy-loading, boucle hôte événementielle). |
| [maintenance-roadmap.md](maintenance-roadmap.md) | Plan de maintenance autonome : nettoyage intelligent, pipeline Clippy vert, découpage des monolithes. |
| [../README.md](../README.md) | Présentation générale, démarrage local et commandes principales du dépôt desktop. |
| [rust-quality-reform.md](rust-quality-reform.md) | Réforme qualité Rust, conventions de modularité et réduction de dette technique. |

---

## 2. Interface, UX & Produit
| Document | Rôle |
| :--- | :--- |
| [interface-ui-ux-reference.md](interface-ui-ux-reference.md) | Spécification exhaustive de l'interface UI/UX (référence historique complète). |
| [desktop-panel-layout-plan.md](desktop-panel-layout-plan.md) | Architecture des panneaux redimensionnables et du panneau partagé. |
| [native-project-creation-ux-plan.md](native-project-creation-ux-plan.md) | Flux natif de création de dossier et projet vidéo. |
| [product-simplification.md](product-simplification.md) | Simplification des parcours produit et hiérarchie fonctionnelle. |
| [project-registry-sync-plan.md](project-registry-sync-plan.md) | Synchronisation du registre canonique des projets. |
| [tool-parity.md](tool-parity.md) | Matrice de parité fonctionnelle des outils. |

---

## 3. Navigateur intégré, Runtimes & Packaging
| Document | Rôle |
| :--- | :--- |
| [cef-browser-ideal/EXECUTION-REPORT.md](cef-browser-ideal/EXECUTION-REPORT.md) | Idéalisation navigateur CEF 154 (vagues P0-P2, transport événementiel, modularisation < 95 KiB et façades agent). |
| [browser-lazy-startup/MASTER-PLAN.md](browser-lazy-startup/MASTER-PLAN.md) | Démarrage sur dernière session & chargement paresseux des onglets en veille. |
| [browser-profile-sessions/MASTER-PLAN.md](browser-profile-sessions/MASTER-PLAN.md) | Profil navigateur partagé, extensions multi-sessions & UX sessions. |
| [browser-ux-evolution/MASTER-PLAN.md](browser-ux-evolution/MASTER-PLAN.md) | Refonte navigateur intégré (rail, capture/import média, favicons, occlusion). |
| [sites-integration.md](sites-integration.md) | Intégration navigateur CEF, onglets, sessions et capture média. |
| [../browser-runtime/README.md](../browser-runtime/README.md) | Architecture du binaire isolé `track-content-browser.exe` (CEF, IPC, garde-fous Win32). |
| [broll-browser-workflow.md](broll-browser-workflow.md) | Workflow de recherche et d'import B-roll via navigateur intégré. |
| [google-flow-images.md](google-flow-images.md) | Workflow de génération et collecte d'images Google Flow. |
| [motion-sequence-render-handoff.md](motion-sequence-render-handoff.md) | Contrat de handoff et rendu des séquences motion. |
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

## 5. Audits historiques (figés — conservés pour traçabilité)
- [architecture-review/PRO-STABILIZATION-CLOUD-BRIEF.md](architecture-review/PRO-STABILIZATION-CLOUD-BRIEF.md) & [PRO-STABILIZATION-LOCAL-OPINION.md](architecture-review/PRO-STABILIZATION-LOCAL-OPINION.md) (audit Tier-1 du 2026-12-30)
- [agent-first-cli-audit-2026-10-03.md](agent-first-cli-audit-2026-10-03.md) · [import-audit-2026-10-03.md](import-audit-2026-10-03.md) · [tool-parity-audit-2026-10-03.md](tool-parity-audit-2026-10-03.md)
