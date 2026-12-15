# Plan Directeur — Évolution Références Tri-Pôles, Cadence & Croissance (Lots RT1 → RT3)

Date : 2026-12-15  
Statut global : **CLÔTURÉ — 3/3 LOTS VALIDÉS (RT1 · RT2 · RT3) · Jalon Git `51e00e27` · 3/3 Niches calibrées en Tri-Pôles (`0` chaîne dormante)**  
Socle consolidé : Portefeuille 3 chaînes faceless étanches (*Business & Tech*, *Cyber-Enquêtes*, *Ingénierie & Mégaprojets*), `creators_radar` (`telemetry.rs` + migration SQLite 9 colonnes + `update`/`health`/filtres), `niche_forge` (`study-pack --window-days 180`), UI v2 Tri-Pôles (`PlannerReferenceTriTierBoard.svelte` pleine largeur + `CreatorsRadarView.svelte` avec `visibleCreators`), `channel_plan`, `active_planner`, `workspace_leases`.

---

## 1. Objectif Produit & Preuve d'Impact en Conditions Réelles

L'évolution visait à éliminer deux biais majeurs (obsolescence et biais du survivant) en remplaçant la liste plate par **3 pôles complémentaires pilotés par la fraîcheur réelle de publication**.

Dès le premier passage réel sur nos 3 niches (Lot RT3), la télémétrie Rust a **automatiquement détecté et éliminé 10 chaînes dormantes ou cassées** qui auraient faussé nos styles (ex. *MagnatesMedia* inactive depuis `459 j`, *L'Économie Expliquée* `233 j`, *PolyMatter* `144 j`, *Barely Sociable* `179 j`, *Mustard* `53 j`, *Mega Builds* `1 483 j`, *Tomorrow Build* `4 376 j`) et calibré **38 chaînes actives (`0` dormante)** à travers les 3 niches.

---

## 2. Bilan Final des 3 Niches Calibrées (Lot RT3)

| Niche | `defaultWorldId` | `local_leaders` (FR) | `us_vanguard` (EN, cible ≤ 7 j) | `rising_challengers` | `fresh` / `slow` / `stale` | `readyForTriTierSynthesis` | Style | Projet Pilote |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **#1 Business & Tech** | `noir_investigation` | `3` (2 fresh, 1 slow) | `6` (3 fresh, 3 slow) | `4` (3 fresh, 1 slow) | `8` / `5` / **`0`** | **`true`** | `v3` (6 sources / 3 pôles) | EP01 ASML (`00000017`, `15/18` `waiting_human`) |
| **#2 Cyber-Enquêtes** | `tech_neon` | `3` (1 fresh, 2 slow) | `7` (6 fresh, 1 slow) | `3` (2 fresh, 1 slow) | `9` / `4` / **`0`** | **`true`** | `v2` (6 sources / 3 pôles) | EP01 Stuxnet (`00000018`, `0/18`) |
| **#3 Ingénierie & Mégaprojets** | `doc_old_paper` | `5` (2 fresh, 3 slow) | `4` (2 fresh, 2 slow)* | `3` (1 fresh, 2 slow) | `5` / `7` / **`0`** | **`true`** | `v2` (6 sources / 3 pôles) | EP01 Câbles sous-marins (`00000019`, `0/18`) |

*\*Note mineure non bloquante (Niche #3) : `us_vanguard` compte `4` chaînes actives (dont `2` en `fresh <= 7 j`) ; 1 chaîne US hebdomadaire supplémentaire peut être ajoutée à tout moment en 1 clic dans la Zone express de `Forge & Skills` pour passer la pastille `4/5` à `5/5`.*

---

## 3. Clôture des 3 Lots (RT1 → RT3)

| Lot | Périmètre & Livrables clés | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot RT1** | **Backend Rust (`creators_radar/telemetry.rs`, migration idempotente 9 colonnes, `update`, `health`, filtres `list_videos`/`discover`, `study-pack --window-days 180`), Parité CLI/RPC/SSOT/Schémas, Protocole Agent (`REFERENCE-TIERS-PROTOCOL.md`) & 7 Tests Hors-Ligne** | `LOT-RT1-SPEC.md` | `LOT-RT1-REPORT.md` | **Validé (10/10 portes PASS · 3 correctifs d'audit clôturés en RT2)** |
| **Lot RT2** | **Étape 0 (3 correctifs RT1) + Expérience Visuelle UI v2 (`referenceTiers.ts`, `PlannerReferenceTriTierBoard.svelte` pleine largeur + `Non synchro`, `PlannerNicheForgeView.svelte`, `CreatorsRadarView.svelte` avec `visibleCreators`, 0 `<form>` sous `planner/`, 0 hex, 0 warning `svelte-check`) & Gate PASS** | `LOT-RT2-SPEC.md` | `LOT-RT2-REPORT.md` | **Validé à 100 % (commit `51e00e27`, 0 fichier protégé touché)** |
| **Lot RT3** | **Jalon Git `51e00e27` + Re-calibration Tri-Pôles CLI des 3 Niches** (38 chaînes actives, `0` dormante, `readyForTriTierSynthesis: true` sur 3/3, Styles Tri-Pôles `v3`/`v2`/`v2` synchronisés, 3 projets pilotes intacts, retour actif sur Niche #1) | `LOT-RT3-SPEC.md` | `LOT-RT3-REPORT.md` | **Validé à 100 % (0 fichier source modifié)** |

---

## 4. Garde-fous Respectés de Bout en Bout

- **0 fichier protégé modifié** (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`).
- **Modularité & qualité :** 0 Rust `> 200 Ko`, 0 UI v2 `> 45 Ko`, `0 #[allow(dead_code)]`, `0` warning Clippy, `0` erreur / `0` warning `svelte-check`, `Invoke-MaintenanceGate.ps1` **PASS (`FAIL: 0, WARN: 0`)**.
- **Budget petits agents préservé (`<= 6 000` octets)** sur `active-planner next`.
