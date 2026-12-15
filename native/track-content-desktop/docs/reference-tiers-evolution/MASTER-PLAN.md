# Plan Directeur — Évolution Références Tri-Pôles, Cadence & Croissance (Lots RT1 → RT3)

Date : 2026-12-15  
Statut global : **EN COURS — Lots RT1 & RT2 VALIDÉS À 100 % · Lot RT3 prêt pour exécution (`LOT-RT3-SPEC.md`)**  
Socle consolidé : Portefeuille 3 chaînes faceless étanches (*Business & Tech*, *Cyber-Enquêtes*, *Ingénierie & Mégaprojets*), `creators_radar` (avec `telemetry.rs`), `niche_forge` (Tri-Pôles `--window-days 180`), UI v2 Tri-Pôles (`PlannerReferenceTriTierBoard.svelte` pleine largeur + filtres `CreatorsRadarView.svelte`), `channel_plan`, `active_planner`, `workspace_leases`.

---

## 1. Objectif Produit & Stratégique

Passer d'une liste plate de chaînes de référence à une **architecture de veille et de forge en 3 pôles complémentaires**, pilotée par la **fraîcheur réelle de publication** et la **vélocité de croissance**, afin d'éliminer deux angles morts majeurs :

1. **Le biais d'obsolescence :** ne plus jamais calibrer un style ou un sujet sur une chaîne ancienne ou dormante dont les codes ne performent plus aujourd'hui.
2. **Le biais du survivant :** ne plus confondre les vues d'un géant établi (qui performe grâce à sa notoriété) avec un angle réellement gagnant aujourd'hui pour une nouvelle chaîne faceless.

---

## 2. Les 3 Pôles Canoniques (Modèle Universel FR aujourd'hui / EN demain)

Les pôles sont nommés par leur **rôle stratégique** (et non par une langue codée en dur), accompagnés d'un champ `marketLang` (`fr`, `en`, etc.). Sur une chaîne francophone, l'interface affiche *Marché Cible (FR)*.

| `referenceTier` | Libellé UI (chaîne FR) | Cible / niche | Règles automatiques Rust (calculées au `sync`) | Rôle exact dans l'agent |
| :--- | :--- | :-: | :--- | :--- |
| **`local_leaders`** | **1. Marché Cible (FR)** | **3 à 5** | `marketLang == langue chaîne` · `<= 21 j` (`fresh`) · `22–45 j` (`slow`) · `> 45 j` (`stale`) | Calibre la langue, le niveau de vulgarisation, le ton vocal et les tournures de titres/miniatures locales. |
| **`us_vanguard`** | **2. Avant-Garde US** | **5** | `marketLang == "en"` · **cible par défaut `<= 7 j`** (personnalisable via `cadenceTargetDays`) · `fresh` (`<= 7 j` / actif `<= 14 j`) · `slow` (`8–21 j` / docu long) · `stale` (`> 35 j`) | Calibre la barre technique : hooks, rythme de coupe, motion 2.5D, standards de rétention en avance sur le marché FR. |
| **`rising_challengers`** | **3. En Croissance** | **3 à 5** | Actif `<= 30 j` (médiane `<= 14 j`) · **`growthVelocityScore` = médiane(5 dernières vues) / abonnés `>= 1,5×`** · `stale` (`> 45 j`) | **Moteur d'idéation `Plan Chaîne`** : prouve ce qui perce aujourd'hui sans notoriété. |

---

## 3. Découpage en 3 Lots Ordonnés

| Lot | Périmètre & Livrables clés | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **Lot RT1** | **Backend Rust (`creators_radar/telemetry.rs`, migration idempotente SQLite, `update`, `health`, filtres `list_videos`/`discover`, `study-pack` Tri-Pôles `--window-days 180`), Parité CLI/RPC/SSOT/Schémas, Protocole Agent (`REFERENCE-TIERS-PROTOCOL.md`) & Tests Hors-Ligne** | `LOT-RT1-SPEC.md` | `LOT-RT1-REPORT.md` | **Validé (10/10 portes PASS · 3 correctifs d'audit clôturés en RT2)** |
| **Lot RT2** | **Étape 0 (3 correctifs RT1) + Expérience Visuelle UI v2 (`referenceTiers.ts`, `PlannerReferenceTriTierBoard.svelte` pleine largeur + `Non synchro`, `PlannerNicheForgeView.svelte`, `CreatorsRadarView.svelte` avec `visibleCreators`, 0 `<form>` sous `planner/`, 0 hex, 0 warning `svelte-check`) & Gate PASS** | `LOT-RT2-SPEC.md` | `LOT-RT2-REPORT.md` | **Validé à 100 % (finitions post-audit vérifiées, 0 fichier protégé touché)** |
| **Lot RT3** | **Jalon Git RT1+RT2 + Migration & Re-calibration Tri-Pôles CLI des 3 Niches existantes** (reclassement FR/US, ajout de chaînes FR actives + US `<= 7 j` + En Croissance, remplacement des chaînes 404/`stale`, re-synthèse des styles Tri-Pôles & contrôle `creators health` 3/3) | `LOT-RT3-SPEC.md` | `LOT-RT3-REPORT.md` | **Prêt pour exécution** |

---

## 4. Contraintes Architecturales Non Négociables

- **Zéro modification des fichiers protégés :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`.
- **Budget petits agents préservé (`<= 6 000` octets) :** la richesse Tri-Pôles vit dans `creators_radar` et `niche-forge study-pack` (phases stratégiques) ; le Colis `active-planner next` reste inchangé et strictement `<= 6 000` octets.
- **Modularité & qualité :** 0 fichier Rust `> 200 Ko`, 0 fichier UI v2 `> 45 Ko`, `0 #[allow(dead_code)]`, `0 std::process::Command::new`, `0` couleur hex codée en dur (100 % `tokens.css`), `0` `<form>` sous `components/planner/`, `svelte-check` à **`0 errors and 0 warnings`**, `Invoke-MaintenanceGate.ps1` **PASS (`FAIL: 0, WARN: 0`)**.
