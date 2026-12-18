# Plan Directeur — Qualité Anti-Slop, Rétention, Monétisation & Skills Auto-Améliorants (Lots QRM1 → QRM4)

Date : 2026-12-18  
Statut global : **QRM1–QRM4 VALIDÉS (6/6 PASS) · Mini-lot de durcissement prêt (`LOT-QRM-HARDENING-SPEC.md`)**  
Base de départ : `git HEAD da012a42` (`1 633 × 2 + 7` tests PASS) → Clôture QRM1–QRM4 (`1 641 × 2 + 7` tests PASS, `active-planner next = 4 706` o).

---

## 0. Règle Permanente d'Exécution Locale (« Code-Only par Vagues → 1 Seule Passe Cargo/Gate »)

Pour éliminer les heures d'attente Cargo/tests entre lots successifs, tout programme multi-lots suit impérativement ce protocole :
1. **Zéro `cargo` et zéro `pnpm` pendant l'écriture du code** de chaque bloc/vague.
2. **Une seule passe de vérification à la fin de tous les blocs :**
   - Diagnostic rapide : `pnpm check` + `cargo check --bins --tests` → correction groupée.
   - **1 seule exécution** de `Invoke-MaintenanceGate.ps1` complet **6/6** (Hygiène, Modularité, Check, Clippy `-D warnings`, tous les tests Rust et `pnpm check/build`).
   - **1 seule exécution** de `cargo build --bin track-content-desktop` + smoke tests CLI finaux (Desktop fermé).

---

## 1. Bilan Consolidé des Lots (QRM1 → QRM4 + Mini-Lot Durcissement)

| Lot | Périmètre livré & preuves vérifiées | Spécification | Rapport | Statut |
| :--- | :--- | :--- | :--- | :--- |
| **QRM1** | **Verrouillage Anti-Slop & Monétisation YPP :** `verifier/quality.rs`, `retention_audit.rs` dynamique (seuil niche + anti-split + Hook `0–30 s`), détection voix IA (`copyright_audit.rs`), `AUTO_CHECK_KINDS` 17 → **21** synchronisé sur les **6 schémas JSON v1**, injection étapes 15 & 18 dans `compiler.rs`, fixture `asset-mus-cc0`. | `LOT-QRM1-SPEC.md` | `LOT-QRM1-REPORT.md` | **Validé & Clôturé** |
| **QRM2** | **Cadence de Revue Configurable & Lot de Retours Fin de Vidéo :** `ReviewPolicy` 3 niveaux (`every_5min` défaut `300 s` / `custom_interval` / `full_auto_end_review` + Option 1/Option 2), `review_policy.rs`, `review_batch.rs`, 2 schémas v1, parité CLI/RPC/SSOT, `PlannerReviewPolicyBar.svelte` et routage 1-clic dans `VideoReviewCommentsPanel.svelte`. | `LOT-QRM234-COMBINED-SPEC.md` *(Bloc A)* | `LOT-QRM234-REPORT.md` | **Validé & Clôturé** |
| **QRM3** | **Option Affiliation & Sponsoring Zéro-Bruit :** `MonetizationPlan` optionnel (`adsense_only` par défaut, `targetSlotSec >= 45 s`, divulgation obligatoire), injection `topic-seed` au `launch`, agrégateur `creators sponsors summary` (`76` vidéos / `20` sponsors), panneau repliable unique dans `PlannerChannelPlanView.svelte`. | `LOT-QRM234-COMBINED-SPEC.md` *(Bloc B)* | `LOT-QRM234-REPORT.md` | **Validé & Clôturé** |
| **QRM4** | **Protocole Agent, 3 Nouveaux Skills Globaux & Post-Mortem :** `ypp_retention_anti_slop_audit`, `skill_postmortem_evolution`, `organic_affiliate_sponsor_slot` (`video_montage_skills` = **9**), `STUDIO-FIRST-SKILL-PROTOCOL.md` §3, étape 17/19 `episode_postmortem_skill_upgrade`. | `LOT-QRM234-COMBINED-SPEC.md` *(Bloc C)* | `LOT-QRM234-REPORT.md` | **Validé & Clôturé** |
| **QRM-H1** | **Mini-Lot Durcissement & 2 Correctifs Runtime `review_batch.rs` :** `default_commands(key, phase)` dans `compiler.rs`, verrou PIN + isolation `(account_id, channel_id)` + `plan_in_scope` dans `review_policy.rs`, retrait doublon `.vr-route-chips` dans `VideoReviewCommentsPanel.svelte`, correction payload `scopeValue`/origin + schéma `capability-gap-request.v1` + isolation `CapabilityLabStore::build` dans `review_batch.rs`, et 4 nouveaux tests C.4. | `LOT-QRM-HARDENING-SPEC.md` | `LOT-QRM-HARDENING-REPORT.md` | **Prêt pour implémentation** |

---

## 2. Garde-Fous Non Négociables (Inchangés)

- **11 fichiers strictement protégés (0 modification) :**
  `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `resources/ui-v2/pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Hygiène & modularité :** `0 #[allow(dead_code)]`, `0 std::process::Command::new`, aucun fichier Rust `> 200 Ko`, aucun fichier UI v2 `> 45 Ko`, `100 % tokens.css`, `0 <form>` sous `components/planner/`, `active-planner next <= 6 000` o, `Invoke-MaintenanceGate.ps1` **6/6 PASS** (`FAIL: 0`, `WARN: 0`).
