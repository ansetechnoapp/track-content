# Plan Directeur — Visionnage Vidéo Cloud, Inspiration Multi-Références & File Automatisée (`V0 → V5`)

- **Date :** 2026-12-29
- **Socle vérifié :** `main @ 1c95a941` (Workspace multi-crates `tc-core` / `tc-studio` / `tc-agent-cli`, Rust edition 2024, Svelte 5 UI v2, SQLite SSOT, 0 €)
- **Références d'architecture :**
  - `docs/architecture-review/CLOUD-VISION-INSPIRATION-CLOUD-BRIEF.md`
  - `docs/architecture-review/CLOUD-VISION-INSPIRATION-LOCAL-OPINION.md`
  - `docs/architecture-review/CLOUD-VISION-INSPIRATION-ROUND2-CLOUD-BRIEF.md`
  - `docs/architecture-review/CLOUD-VISION-INSPIRATION-ROUND2-LOCAL-OPINION.md`
- **Protocole d'exécution :** 100 % Code-Only livré en 3 vagues (`tc_v1.238.0`, `tc_v1.238.1`, `tc_v1.238.2`), prêt pour la passe unique finale de compilation, Clippy, tests, Gate 6/6 et vérification terrain.

---

## Feuille de route consolidée (`V0 → V5`)

| Lot | Périmètre livré sur disque | Statut |
| :--- | :--- | :--- |
| **V0 — Vérité & isolation** | Isolation porte humaine aux 2 endroits (`verifier.rs` + `store_ops.rs`), `prefer_faceless` unifié (4 appels), `PopoverHost` (`autoSyncEnabled`), libellés Drive & Hook honnêtes, `19 étapes prévues`, `Banc d'essai`, filtrage YouTube dans `Capturer A/B`. | **Codé (Vague 1)** |
| **V1 — Contrat, contrôle & automate** | Module `src/vision_missions/{mod,contract,facts,rubric,validate,store,tests}.rs`, 2 schémas JSON v1 indexés dans `agent_cli/schemas.rs`, validateur anti-rapport creux, bande 24 px, tables SQLite & réservations atomiques anti-course. | **Codé (Vagues 1 + 3)** |
| **V2 — Moteur API Gemini gratuite** | `engine_gemini.rs` (YouTube, inline MP4 < 14 Mo, File API <= 2 Go), `quota.rs` (0 € + reset Pacifique), `policy.rs` (consentement opt-in), `preview.rs` (`NativeUnified` 360p 15 ips QSV24 + bande 24 px + découpage < 5 min), `runner.rs`. | **Codé (Vague 2)** |
| **V3a — File Cloud multi-projets** | `batch_queue.rs`, RPC `ui_bridge/vision.rs`, CLI `agent_cli/vision.rs`, SSOT `catalog_cli_vision.rs`, `visionMissions.svelte.ts`, `VisionMissionQueuePanel.svelte` (Gouvernance · Comparaison · Forge de Niche), copie par petits lots, dossier `a_joindre/`, badge TikTok + *Associer un MP4*, dépôt de secours uniquement si Drive coupé. | **Codé (Vagues 2 + 3)** |
| **V3b — Retour auto Drive `_vision_inbox`** | `list_inbox`/`read_inbox` sur `DriveSyncBackend` (`desktop_folder.rs`), `inbox_zip.rs` (`zip 9.0` borné), `inbox_watcher.rs` (repli auto OAuth expiré → Drive Desktop), fil léger `vision-inbox-watcher` dans `ui_bridge/mod.rs` (actif hors tests éphémères). | **Codé (Vagues 2 + 3)** |
| **V4 — « Continuer auto » & interface** | `vision_policy_v1` (interrupteur général + interrupteur séparé Étape 16 sur `Non`), application différée hors niche active, `✦ Audit vidéo complet` & `Verdict` dans *Comparaison*, mode Hook réel (`off | auto | require`) dans `PlannerReviewPolicyBar.svelte`, P0/P1 groupés en 1 étape. | **Codé (Vagues 2 + 3)** |
| **V5 — Skill unique & cache niche** | Skill global unique `cloud_vision_inspiration_audit` (41e skill, routeur `tc-domain-pipeline-and-audit`), mise à jour des 4 skills existants (retrait `fast-preview`), `niche_cache.rs` (3 créateurs distincts + `needs_refresh`), commandes `vision` sur étapes 01 / 12 / 15 dans `compiler.rs`. | **Codé (Vagues 2 + 3)** |
