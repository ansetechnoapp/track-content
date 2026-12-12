# Plan Directeur — Track Content Desktop : Multi-Chaînes (Niches), Références Créateurs, Banc de Test Capacités & Production Autopilote

Date : 2026-12-12
Statut global : **TERMINÉ & VALIDÉ — 4/4 lots clôturés (`workspace_hub` 8/8 · `creators_radar` 11/11 · `capability_lab` 9/9 · `autopilot` 9/9 · `agent_registry` 20/20 · `parity_contract_tests` 3/3 · `schemas` 15/15 · `no_unprotected_commands` 7/7 · `Invoke-MaintenanceGate.ps1` PASS)**
Socle de départ : UI v2 unique (WebView2 + Svelte 5 + hôte `tao`), Agent-First Registry (C1–C4 validés), Stage Director & Mode Plateau (D1–D4 validés), Performance & Bridge v3 (P1–P4 validés, `git HEAD 0222f88f`).

---

## 1. Vision Produit & ADN du Système

Track Content Desktop est un **environnement d'exploitation autonome pour agents réalisateurs**, structuré **par compte utilisateur et par chaîne (niche)**, dans lequel :
1. **L'agent réalise 95 % du travail de bout en bout** (veille, déconstruction technique, script, voix/audio, sourcing visuel, montage, mise en scène 2.5D, auto-audit et packaging).
2. **L'utilisateur agit comme un Directeur Artistique / Assistant réactif :** il se connecte à son compte, gère ses chaînes (niches) et les créateurs de référence qu'il suit, répond à des cartes de décision courtes dans le Copilote (`choice`, `review_segment`, `provide_asset`, `unlock_gate`) et apporte uniquement les éléments humains que l'agent ne peut pas inventer.
3. **Les YouTubeurs suivis servent d'étalon vivant :** ils ne servent pas seulement à trouver des idées, mais surtout à **tester scientifiquement ce dont Track Content est réellement capable**, à **identifier les manques du logiciel (`software_gaps`)**, puis à faire évoluer le logiciel jusqu'à ce que l'agent produise des vidéos **au même niveau ou supérieures** aux meilleurs créateurs de chaque niche.

---

## 2. Hiérarchie Métier Canonique

```text
COMPTE UTILISATEUR (Authentification locale, préférences collaboratives, clés API isolées)
 └── CHAÎNE / NICHE (ex. "Docu Finance", "Tech & IA", "Histoire Mystère")
      ├── ADN de la Chaîne (promesse éditoriale, rythme cible, LUFS, World par défaut, règles)
      ├── Hub Créateurs suivis (chaînes YouTube de référence, lecteur sans algo, outliers, patterns horodatés)
      ├── Banc de Test Capacités & Manques Logiciel (benchmarks A/B vs références + backlog software_gaps)
      └── Projets Vidéo (orchestrateur autopilote 7 étapes + boîte de décisions humaines dans le Copilote)
```

---

## 3. Découpage en 4 Lots Ordonnés et Vérifiés (4/4 Validés)

| Lot | Nom | Objectif & Livrables clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot N1** | **Comptes Utilisateurs & Multi-Chaînes (Niches)** | Tables SQLite auto-initialisées (`workspace_accounts`, `workspace_channels`, `workspace_channel_projects`), authentification locale salée SHA-256 (avec compte/chaîne par défaut auto-amorcés pour zéro rupture), ADN de chaîne (`ChannelDna`), profil de préférences collaboratives, CLI `workspace *`, RPC `workspace.*`, schémas JSON v1, registre `agent_registry`, sélecteur `[Compte · Chaîne]` dans `Titlebar`/`PopoverHost`, modale `WorkspaceHubModal.svelte` (3 onglets), occlusion CEF et filtre par niche dans `Sidebar`. | **Validé** (`LOT-N1-REPORT.md` + `LOT-N1-AUDIT.md`) |
| **Lot N2** | **Hub Créateurs & Lecteur Propre par Niche** | Suivi de chaînes YouTube isolé par niche (`creators_radar`), synchro RSS (sans clé API) + enrichissement API YouTube Data v3 (clé isolée par compte dans Windows Keyring), exclusion automatique des Shorts, détecteur d'Outliers (*Ça cartonne* vs médiane de la chaîne + *Découverte* ratio vues/abonnés), lecteur vidéo épuré sans suggestions ni bruit algorithmique, ajout manuel par URL, détection de sponsors, marquage de **Patterns techniques horodatés** (`hook`, `pacing`, `motion`, `transition`, `audio`, `packaging`, `narrative`) et pont 1-clic vers `Atelier de production`. | **Validé** (`LOT-N2-REPORT.md` + `LOT-N2-AUDIT.md`) |
| **Lot N3** | **Banc de Test Capacités & Registre des Manques Logiciel (`Capability Lab`)** | Déconstruction d'une vidéo de référence en `reference-blueprint.v1`, création et évaluation de **Benchmarks** (reproduction d'un extrait étalon de 10–20 s par commandes CLI/RPC, rattachement au projet benchmark `role = 'benchmark'`), comparaison A/B dans `Comparaison` (`StudioComparisonView`), verdicts `mastered \| fragile \| missing_gap`, table SQLite `capability_software_gaps` avec couche impactée (`rust`, `webgl`, `cli`, `ui`, `audio`, `assets`, `workflow`), preuves A/B et export backlog Markdown/JSON prêt pour les futurs lots (+ 2 micro-finitions validées en Étape 0 de N4). | **Validé** (`LOT-N3-REPORT.md`) |
| **Lot N4** | **Orchestrateur Autopilote & Boîte de Décisions Humaines** | Machine à états persistée par projet (`ideation -> script -> audio -> visuals -> assembly -> benchmark_audit -> delivery`), 10 routes CLI `autopilot *` (incluant `autopilot next-action`) + 10 RPC `autopilot.*`, 3 schémas JSON v1, panneau **Boîte de Décisions** dans le Copilote (`WorkPanelDecisionQueue.svelte`) pour les 4 cartes typées (`choice`, `review_segment`, `provide_asset`, `unlock_gate`) avec saut automatique sur la vue Studio et le timecode, mémorisation des directives dans le profil N1, badge Copilote dans `Titlebar` et clôture Porte Qualité `Invoke-MaintenanceGate.ps1`. | **Validé** (`LOT-N4-REPORT.md`) |

---

## 4. Garde-fous Techniques & Qualité Vérifiés en Clôture

1. **Zéro modification de `Cargo.toml` / `Cargo.lock` :** `rusqlite`, `sha2`, `uuid`, `reqwest`, `keyring`, `serde`, `serde_json`, `url` et `time` réutilisés sans aucune nouvelle dépendance.
2. **Zéro ajout dans `src/storage.rs` :** `src/storage.rs` intact à `203 436 o` ; les 4 nouveaux stores SQLite (`workspace_hub`, `creators_radar`, `capability_lab`, `autopilot`) s'auto-initialisent avec `CREATE TABLE IF NOT EXISTS` et `busy_timeout(2s)`.
3. **100 % API-First / Agent-First :** 50 nouvelles routes CLI + 50 RPC 1:1 enregistrées dans `src/agent_registry/` (`agent_registry` 20/20 PASS, `parity_contract_tests` 3/3 PASS, `schemas` 15/15 PASS, `no_unprotected_commands` 7/7 PASS).
4. **Budget de modularité strict respecté :** 0 fichier Rust > 200 Ko (`204 800 o`), 0 fichier UI v2 > 45 Ko (`46 080 o`), `studio.svelte.ts` (`44 995 o`) et `state.svelte.ts` (`31 917 o`) intacts, occlusion CEF active sur toutes les modales globales.
5. **Zéro code mort & Zéro régression :** 0 `#[allow(dead_code)]` ajouté, 0 warning `cargo clippy --bins --tests -- -D warnings`, 0 erreur `pnpm check`, `dist/index.html` + 91 assets reconstruits, binaire debug `track-content-desktop.exe` recompilé et `Invoke-MaintenanceGate.ps1` **PASS** (0 FAIL, 0 WARN).
