# Plan Directeur — Chat Multi-Abonnements Intégré (Claude Code / Codex / Antigravity), Drag-and-Drop Universel, Synchro SSOT & Nettoyage Visuel

- **Date :** 2026-12-28
- **Base dépôt :** `main` @ `147dfa3f`
- **Références validées :** `INTEGRATED-CHAT-AND-STUDIO-SYNC-CLOUD-BRIEF.md` & `INTEGRATED-CHAT-AND-STUDIO-SYNC-LOCAL-OPINION.md`
- **Statut :** Implémentation complète Lots 1 → 4 livrée via Auto-Bridge v3 (`code-only`) pour revue critique, tests et porte de maintenance locale.

---

## Principes non négociables verrouillés (accord Cloud + Local)

1. **0 € d'API au token, zéro harnais maison :** piloter les abonnements CLI locaux existants (**Claude Code** `claude.exe`, **Codex** `vendor/.../codex.exe`, **Antigravity** `agy.exe` hors-`PATH` `~/.gemini/bin/agy.exe`), en ignorant le shim cassé `gemini.exe` et sans jamais passer `--bare` à Claude Code.
2. **Sélecteur unifié de modèles + mémoire locale SQLite (`local_chat.db` WAL) :** tous les modèles réunis au même endroit avec section **★ Favoris** et effort de raisonnement intégré ; changement de modèle/fournisseur en pleine conversation sans perte de fil (reprise native si même CLI, résumé compact < 6 Ko lors d'un switch de fournisseur).
3. **Libre choix total conservé :** les harnais externes (Codex CLI, Claude Code, Antigravity CLI) restent 100 % fonctionnels sur la même vérité SQLite (`workspace_leases`, `active_planner`, `StudioAgentDiffBar`).
4. **Sécurité & cycle de vie Windows strict :** `system_command::background_command` (`CREATE_NO_WINDOW`) + Windows Job Object (`KILL_ON_JOB_CLOSE`) pour 0 processus zombie ; double verrou mode `Conseil` (sandbox RO + env `TC_CHAT_ACCESS_MODE=readonly` vérifié en fail-closed dans `track-content-desktop`) vs mode `Studio`.
5. **Ergonomie NLE calme & Drag-and-Drop universel :** retrait du voile `.wp-overlay-scrim` bloquant sous `1500 px` (bascule `Inspecteur ⇄ Copilote` entre `1080` et `1499 px`), `<textarea>` natif à jetons `[@...]` + bandeau de puces synchronisé (pas de `contenteditable` fragile), pont pointeur sortant `<canvas>` à `0 octet` dans `StudioTimelineStrip.svelte`.

---

## Découpage des 4 Lots livrés

| Lot | Périmètre | Bundle |
| :--- | :--- | :--- |
| **Lot 1** | 9 ruptures SSOT (dont fuite `users.md`, Plan unique `active_plans`, `Texte -> Audio Voix`, `Playhead -> Frame & Design`, caches hors-vue `Storyboard`/`TextAudio`) + 10 correctifs visuels P0/P1 + cohabitation `Inspecteur ⇄ Copilote` sans `.wp-overlay-scrim`. | `tc_v1.217.0_lot1_ssot_visuals_and_copilot_cohabitation.zip` |
| **Lot 2** | Backend Rust `local_chat/` (`providers.rs`, `store.rs`, `runner.rs`, `context.rs`) dans `tc-studio` + réexport `tc-agent-cli`, `ProcessGroup` partagé dans `tc-core`, garde `TC_CHAT_ACCESS_MODE=readonly`, `ui_bridge/chat.rs`, `connections_hub`, 4 commandes CLI `chat`, `ui-rpc-methods.v1.json` & tests unitaires. | `tc_v1.218.0_lot2_local_chat_rust_backend.zip` |
| **Lot 3** | Bus Drag-and-Drop Universel (`frontend/desktop-ui/src/lib/dragEntity.ts`) en surcouche des MIME `x-tc-*`, pont pointeur sortant `<canvas>` (`timelineDrag.ts` — 0 octet dans `StudioTimelineStrip.svelte`), raccourci `Ctrl+Maj+J` & 5 flux inter-blocs à fort ROI. | `tc_v1.219.0_lot3_universal_drag_drop_bus.zip` |
| **Lot 4** | Porte maquette (`design/native-desktop-mockups/local-chat-v1-mockup.html`) + Store `localChat.svelte.ts` + UI Chat V1 (`WorkPanelChatView.svelte`, `ChatModelPicker.svelte`, `styles/local-chat.css`) + pont `PreviewRetouchAsk` + liens timecode/clip cliquables + raccord `SettingsConnectionsTab`. | `tc_v1.220.0_lot4_integrated_chat_ui_v1.zip` |
