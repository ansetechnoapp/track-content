# Plan Directeur — Programme « Core Architecture & Performance » (Option A · Runbook Autonome de Clôture)

Date : 2026-12-20  
Statut global : **CLÔTURE AUTONOME EN COURS — Voir [`AUTONOMOUS-CLOSURE-RUNBOOK.md`](AUTONOMOUS-CLOSURE-RUNBOOK.md)**  
Socle validé sur disque :
- **UI v2 (`pnpm build`) :** PASS — chunk d'entrée ramené de `334,6 KB` à **`78,08 KB`** (`23,93 KB` gzip, garde-fou bloquant `205 KB` actif).
- **Runtime CEF (`PERF-1B`) :** PASS — publié le `2026-12-20 06:48` en **`protocol_version: 10`** (`DiscardPage`, `DetachPage`, `ReattachPage`, `tab_suspender.rs`).
- **Retrait Legacy (`PERF-1A` & `PERF-4`) :** PASS — 0 `HyperframesStudio`, 0 `pixi-studio.bundle.js`, 0 `composition-renderer.js`, 0 `renderer-runtime/`, 0 `packaging/hyperframes-runtime/`.
- **Workspace 4 Crates (`PERF-2`) :** en place (`tc-core`, `tc-studio`, `tc-agent-cli`, racine + `src/storage/mod.rs` & `src/agent_cli/mod.rs`).

---

## Point d'Entrée Unique pour Finir Sans Aller-Retour

| Phase | Document | Objectif |
| :---: | :--- | :--- |
| **Clôture Phase 1** | [`AUTONOMOUS-CLOSURE-RUNBOOK.md`](AUTONOMOUS-CLOSURE-RUNBOOK.md) (§1 & §3) | Auto-correction et validation au premier plan de tout le socle (`cargo clippy --workspace`, `cargo test --workspace`, `Invoke-MaintenanceGate.ps1` **6/6 PASS**, builds `debug`/`release`, 4 smoke tests CLI, `Capture-PerfBaseline.ps1`) + rapport structuré verrouillé `CORE-ARCHITECTURE-FINAL-REPORT.md` (`VERDICT: CLOS_VERTE` ou `BLOQUE_SUR_ERREUR` avec stderr brut). |
| **Vague PERF-3 (Phase 2)** | [`AUTONOMOUS-CLOSURE-RUNBOOK.md`](AUTONOMOUS-CLOSURE-RUNBOOK.md) (§2) & [`LOT-PERF3-SPEC.md`](LOT-PERF3-SPEC.md) | Délestage final `videoReviewStore.svelte.ts` (< 28 Ko) + migration HTML des 4 timelines (`StudioTimelineStrip`, `AudioTimeline`, `VisualsTimeline`, `TextAudioTimeline`) sur `TimelineCanvasSurface.svelte` déjà prêt sur disque. |

---

## Spécifications de Référence Conservées
- [`LOT-PERF1A-SPEC.md`](LOT-PERF1A-SPEC.md) — Retrait Studio/CEF HyperFrames, `webview_memory_guard.rs`, Veille Tech Capability Lab.
- [`LOT-PERF1B-SPEC.md`](LOT-PERF1B-SPEC.md) — CEF `PROTOCOL_VERSION = 10` (`DiscardPage`, `DetachPage`, `ReattachPage`, `tab_suspender.rs`).
- [`LOT-PERF2-SPEC.md`](LOT-PERF2-SPEC.md) — Cargo Workspace 4 crates, `videoReviewStore`, garde-fou UI v2 `< 205 KB`.
- [`LOT-PERF3-SPEC.md`](LOT-PERF3-SPEC.md) — Moteur Timeline Hybride `<canvas>` 2D/HiDPI unifié.
- [`LOT-PERF4-SPEC.md`](LOT-PERF4-SPEC.md) — Proxies auto, WebGL 2 1-pass, HTML/GSAP natif & suppression PixiJS / HyperFrames Runtime.
- [`FINAL-VERIFICATION-CHECKLIST.md`](FINAL-VERIFICATION-CHECKLIST.md) — Checklist initiale (supplantée par `AUTONOMOUS-CLOSURE-RUNBOOK.md`).
