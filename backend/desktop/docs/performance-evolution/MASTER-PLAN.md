# Plan Directeur — Performance & Optimisation (Track Content Desktop)

- **Date :** 2026-12-11
- **Statut global :** **P1, P2, P3 & P4 VALIDÉS (SQLite 7,97 Mo, UI v2 228,2 Ko, spin-loop CEF 89,8 % → <= 1,5 %) — Hotfix P5 prêt (`LOT-P5-SPEC.md`) suite au test vidéo live CEF**
- **Socle instrumenté :** Auto-Bridge v3.0.2 (`Capture-PerfBaseline.ps1`, `04_reports/perf-baseline.json`, `05_context/repo-pulse.json`, `04_reports/live/`).
- **Objectif :** Clôturer la stabilité et la fluidité des surfaces CEF (HyperFrames Studio + Navigateur intégré) sans aucune régression de performance.

---

## 1. Bilan chiffré mesuré (2026-12-10 → 2026-12-11)

| Indicateur mesuré | Baseline initiale (2026-12-10) | Mesure vérifiée après P1–P4 (2026-12-11) | Cible finale après Hotfix P5 |
| :--- | ---: | ---: | :--- |
| Taille de `track-content.db` | **1 096 288 Ko (~1,07 Go)** | **8 372 Ko (~8,17 Mo)** (**-99,24 %**, plafond auto `<= 2 000` événements) | **ATTEINT** |
| Chunk JS d'entrée UI v2 | **1 444 597 o** (`1 708,8 Ko` inline) | **233 688 o (`228,21 Ko`)** (**-83,82 %**, 79 assets embarqués) | **ATTEINT** |
| CPU thread `flow-cef-transport` | **89,8 % d'un cœur** | **<= 1,5 % d'un cœur** (`rustHost`: `14,58 % → 4,83 %` en `debug`) | **ATTEINT** |
| HyperFrames Studio (`CONNECTÉ`) | Rendu OK avant P3 | Écran blanc (régression P3 sur création paresseuse `HostCefSlot`) | **Rendu immédiat, 0 écran blanc** |
| Bascule Navigateur ↔ HyperFrames | Fuite Google 3–5 s | Fuite Google 3–5 s (`ShowWindowAsync` cross-process) | **Masquage synchrone < 0,1 ms (`sites_slot`)** |
| Menu `SESSION` / bascule session | Gel noir 8–10 s (`Preparing`) | Gel noir 8–10 s (`PREPARING_REASSERT_INTERVAL = 2,5 s`) | **0 ms sur menus · < 1 s sur bascule de session** |

---

## 2. État des Lots (P1 → P5)

| Lot | Nom | Livrables & Preuves | Statut |
| :--- | :--- | :--- | :--- |
| **Lot P1** | **SQLite : Pragmas, Diagnostic & Compactage sûr** | `src/storage/maintenance.rs`, `src/agent_cli/storage.rs`, CLI `storage stats`/`compact`, base réduite `1,07 Go → 7,97 Mo` (`integrity_ok: true`). | **Validé (`LOT-P1-REPORT.md`)** |
| **Lot P2** | **UI v2 : Lazy-Loading, Chunks autonomes & Build** | `build.rs` + `embedded_ui.rs`, `AsyncView.svelte`, entrée JS `228,21 Ko`, `Cache-Control: immutable`. | **Validé (`LOT-P2-REPORT.md`)** |
| **Lot P3** | **Boucle hôte Rust événementielle (`HostWakeup`)** | `HostWakeup` sur 7 points `ui_bridge`, cadence `16/32/250/500 ms`, snapshot `agent_live` paresseux. | **Validé (`LOT-P3-REPORT.md`)** |
| **Hotfix P4** | **Spin-loop CEF IPC, Throttle Snapshots & Plafond Events** | `embed.rs` (`set_nonblocking(false)`), throttle 250 ms snapshots `main`, plafond auto `desktop_agent_events`, polish `Capture-PerfBaseline.ps1`. | **Validé (`LOT-P4-REPORT.md`)** |
| **Hotfix P5** | **Stabilité visuelle & transitions instantanées CEF (HyperFrames + Navigateur)** | Création inconditionnelle de `hyperframes_slot`, encapsulation de `Surface::Sites` dans un second `HostCefSlot` (`sites_slot`) avec `mask_behind_webview_sync()` (région vide 0×0 + `WS_VISIBLE` conservé pour menus/Preparing) et `hide_sync()` (< 0,1 ms au changement d'écran), conservation de `PresentationPhase::Visible` sous `overlay_occluding`, push WebSocket immédiat sur changement de phase, et accélération `presentation.rs` (`600 ms` / `300 ms`). | **Prêt (`LOT-P5-SPEC.md`)** |

---

## 3. Règles d'ingénierie & garde-fous non négociables

1. **Zéro modification de `Cargo.toml`, `Cargo.lock` ni `browser-runtime/`** : tout le Hotfix P5 vit dans le binaire hôte Rust et `NavigatorWorkspace.svelte` (sans rebuild CEF C++).
2. **Modularité stricte :** **0 fichier `.rs` > 204 800 o**, **0 fichier UI v2 > 46 080 o**, **0 `#[allow(dead_code)]` ajouté**, **0 warning `cargo clippy --bins --tests -- -D warnings`**.
3. **Préservation des acquis P1–P4 :** conserver le chunk d'entrée UI v2 `< 250 Ko`, `flow-cef-transport` bloquant (zéro spin-loop) et la veille hôte à 4 Hz / 2 Hz.
