# Plan Directeur — Co-Édition Multi-Agents & Verrouillage de Zones Isolé par Projet (Lots W1 → W2)

Date : 2026-12-14  
Statut global : **CLÔTURÉ À 100 % (Lots W1 & W2 VALIDÉS · 5/5 correctifs post-audit W2 vérifiés · 11/11 portes PASS : `workspace_leases` 24/24, `voice_studio` 26/26, `no_unprotected_commands` 7/7, `parity_contract_tests` 3/3, `agent_registry` 25/25, `schemas` 25/25, 3/3 smoke tests CLI réels, `0` erreur UI v2, `0` warning Clippy, `Invoke-MaintenanceGate.ps1` PASS)**  
Socle consolidé : Voice Studio Pro (Lots V1 & V2 validés à 100 %), Verrouillage de Zones Isolé par Projet & Auto-Baux Multi-Agents (Lots W1 & W2 validés à 100 %), Agent-First Registry (Lots C1–C4 validés), Workspace Hub Multi-Comptes / Multi-Chaînes (Lots N1–N4 validés).

---

## 1. Vision Produit : Co-Édition Pro Humain ↔ Multi-Agents Sans Conflit

Track Content Desktop est conçu comme un studio professionnel où **l'utilisateur humain et plusieurs agents IA (y compris des scripts CLI headless sans fenêtre graphique ouverte) travaillent simultanément sur le logiciel** :

1. **Isolation stricte par projet (`project_id`) :**
   - Si un agent ou un job de fond travaille sur le **Projet 1**, seule la zone impactée du **Projet 1** est protégée.
   - Le **Projet 2** reste **100 % libre et fluide** ; la barre latérale affiche une pastille discrète (`⚡ N`) sur les projets actifs.
2. **Automatisation transparente des baux (`ScopedZoneLease`) :**
   - Aucun agent ni utilisateur n'a besoin de gérer manuellement `acquire`/`release` pour les tâches courantes : l'export vidéo (`RenderController`), les lots multi-voix (`VoiceStudio`), le nettoyage de silences (`SilenceJobManager`) et les commandes CLI d'écriture (`editing-studio timeline`, `text-audio`, `script-visuals`) acquièrent, maintiennent et libèrent automatiquement leur bail en RAII (avec ré-entrance via `TC_AGENT_OWNER_ID`).
3. **Visibilité transversale (Jobs Tray) & Annulation 1-clic d'un lot agent :**
   - Une pilule compacte dans `Titlebar.svelte` ouvre le **Centre de tâches global** (`JobsTrayPopover.svelte`, 100 % `tokens.css` + occlusion CEF) listant tous les agents, rendus et files vocales actifs à travers tous les projets, avec navigation 1-clic vers le projet, *Reprendre la main*, *Annuler* et *Forcer le déverrouillage*.
   - Chaque lot d'édition agent enregistre automatiquement un point de restauration (`lease_rollback_checkpoints`), permettant à l'humain d'annuler proprement tout un passage d'agent en 1 clic.
4. **Anti-deadlock garanti & double sécurité backend :**
   - SQLite WAL (`workspace_leases.db`), TTL court (`20 s`), heartbeat (`5 s`), détection PID Windows native sans sous-processus shell, priorité `human_ui` (`LOCK_HELD_BY_USER`) et garde d'écriture centralisé dans `studio_dispatch.rs`.

---

## 2. Découpage en 2 Lots Ordonnés

| Lot | Nom | Périmètre & Livrables clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot W1** | **Moteur de Baux SQLite WAL (`workspace_leases`), Parité CLI/RPC/SSOT, Garde Backend & Voile Transparent UI v2 (`ZoneLockShield`)** | Module Rust `src/workspace_leases/{mod,store,guard,tests}.rs`, 7 RPC `workspace.lease.*` + 7 CLI `workspace lease ...` + 7 entrées SSOT + 2 schémas JSON v1, diffusion temps réel `cli_notify` + WebSocket, garde backend `studio_dispatch.rs`, store Svelte 5 `workspaceLeases.svelte.ts`, composant `ZoneLockShield.svelte` câblé sur les 6 vues Studio et pastilles `Sidebar.svelte`. | **Validé — 100 % clôturé (`LOT-W1-REPORT.md` + `LOT-W1-AUDIT.md`)** |
| **Lot W2** | **Auto-Baux RAII sur Commandes Longues, Centre de Tâches Global (`JobsTrayPopover`) & Annulation Groupée par Lot Agent (`Rollback`)** | Garde RAII `src/workspace_leases/scoped.rs` (ré-entrance `TC_AGENT_OWNER_ID` + alignement multi-compte), auto-baux sur `render_controller.rs` (bail avant démarrage + libération après poll + annulation sur `cancel_requested`), `voice_studio/queue.rs`, `studio_silence.rs` (bail déplacé dans le worker `ui-v2-silence-apply`) et CLI `timeline`/`text_audio`/`script_visuals` ; checkpoints de rollback dans `src/workspace_leases/snapshots.rs` (+2 RPC/CLI/SSOT + 1 schéma JSON v1, total 9 routes `workspace.lease.*`) ; centre de tâches global `JobsTrayPopover.svelte` (100 % `tokens.css` + ticker 1 s conditionnel + occlusion CEF `NavigatorWorkspace` & `HyperframesStudioWorkspace`) déclenché depuis `Titlebar.svelte`. | **Validé — 100 % clôturé (`LOT-W2-REPORT.md` + `LOT-W2-AUDIT.md`)** |

---

## 3. Frontières d'Autorité Humaine Préservées

- **Priorité à l'humain en train d'agir :** pendant un glisser-déposer ou une saisie active dans UI v2, le micro-bail `human_ui` (TTL 5 s) empêche un agent d'arracher le contrôle (`LOCK_HELD_BY_USER`).
- **Reprise de main non destructive :** *Reprendre la main* signale `cancel_requested = 1` aux jobs longs (export vidéo, file vocale, scripts agents) pour interrompre proprement sans corruption.
- **Droit à l'erreur zéro-stress :** chaque lot agent timeline est réversible en 1 clic via un checkpoint explicite avec confirmation humaine.
