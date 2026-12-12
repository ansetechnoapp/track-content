# LOT-N1-AUDIT — Audit Architecte Cloud & 4 Correctifs Chirurgicaux Post-N1

Date : 2026-12-11  
Périmètre audité : **22 fichiers** (`LOT-N1-REPORT.md`, 11 fichiers Rust, 2 schémas JSON v1, 8 fichiers UI v2 + `tokens.css`)  
Verdict : **NON VALIDÉ — 4 correctifs chirurgicaux obligatoires (2 critiques, 1 haut, 1 moyen) avant validation définitive du Lot N1 et lancement du Lot N2.**

---

## Garde-fous absolus pendant les corrections
- **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `scripts/bridge-watch.ps1`.
- **Plafonds stricts :** 0 fichier Rust > `204 800` o, 0 fichier UI v2 > `46 080` o, `WorkspaceHubModal.svelte` < `30 000` o, `src/workspace_hub/store.rs` < `36 000` o.
- **Zéro code mort :** `0 #[allow(dead_code)]` ajouté, `0 warning` Clippy (`--bins --tests -- -D warnings`), `0 erreur` `svelte-check`, `dist/` reconstruit via `pnpm build`.

---

## Correctif 1 (CRITIQUE — Occlusion CEF manquante sur `WorkspaceHubModal` & Session verrouillée) — `NavigatorWorkspace.svelte` & `HyperframesStudioWorkspace.svelte`

### Problème constaté
Dans `native/track-content-desktop/resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` (lignes 49–56 et 144–158) et `native/track-content-desktop/resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte` (lignes 30–35 et 59–70), les modales `app.createModalOpen` et `app.commandPaletteOpen` déclenchent bien le masquage/recul du viewport CEF natif Win32 (`sites_slot` / `hyperframes_slot`), **mais `workspaceHub.modalOpen` et `workspaceHub.locked` sont totalement absents**.

**Conséquence :** sur les écrans **Navigateur**, **HyperFrames Studio** ou lorsque le navigateur est docké dans `WorkPanel`, ouvrir `WorkspaceHubModal` ou verrouiller le compte laisse la fenêtre native CEF peinte **par-dessus la modale et l'écran de verrouillage**, bloquant physiquement la saisie du PIN et toute configuration.

### Correction exacte
1. Dans `NavigatorWorkspace.svelte` :
   - Importer `import { workspaceHub } from '../../lib/workspaceHub.svelte';`.
   - Dans `externalOverlayActive = $derived(...)`, ajouter :
     ```ts
     workspaceHub.modalOpen ||
     workspaceHub.locked ||
     ```
   - Dans le `$effect(() => { ... requestAnimationFrame(syncViewport); })`, lire explicitement :
     ```ts
     workspaceHub.modalOpen;
     workspaceHub.locked;
     ```
2. Dans `HyperframesStudioWorkspace.svelte` :
   - Importer `import { workspaceHub } from '../../lib/workspaceHub.svelte';`.
   - Dans `syncViewport()` -> `const overlayOccluding = ...`, ajouter :
     ```ts
     workspaceHub.modalOpen ||
     workspaceHub.locked ||
     ```
   - Dans le `$effect(() => { ... requestAnimationFrame(syncViewport); })`, lire explicitement :
     ```ts
     workspaceHub.modalOpen;
     workspaceHub.locked;
     ```

---

## Correctif 2 (CRITIQUE — Édition du profil bloquée par `current_pin` & suppression de PIN impossible) — `store_accounts.rs`, `store.rs` & `WorkspaceHubModal.svelte`

### Problèmes constatés
1. Dans `native/track-content-desktop/src/workspace_hub/store_accounts.rs::update_account` (lignes 107–112), `current_pin` est exigé dès que `current.summary.has_pin == true`, **même lorsque la session est déjà déverrouillée et que la requête ne modifie pas le PIN** (simple édition de `displayName`, `email`, `autonomyMode` ou `agentDirectives`). Dans l'UI, enregistrer une préférence collaborative sur un compte protégé par PIN échoue donc systématiquement.
2. Dans `native/track-content-desktop/src/workspace_hub/store.rs`, `AccountUpdateRequest.pin` est typé `Option<String>`. Or en JSON, `"pin": null` (autorisé par `workspace-account-request.v1.schema.json`) désérialise vers `None` (indistinguable d'un champ omis) tandis que `"pin": ""` est rejeté par `minLength: 4`. **Une fois un PIN défini, il est impossible de le supprimer.**
3. Dans `store_accounts.rs::create_account` (ligne 48), `self.ensure_account_channel(&account_id)?` est appelé deux fois quand `activate == true`.

### Correction exacte
1. Dans `src/workspace_hub/store_accounts.rs` :
   - Dans `create_account`, ne conserver qu'un seul appel `let channel_id = self.ensure_account_channel(&account_id)?;` réutilisé dans `if activate`.
   - Dans `update_account(account_id, payload)` :
     - Détecter explicitement sur `payload` :
       ```rust
       let pin_field_present = payload.get("pin").is_some();
       let clearing_pin = payload.get("pin") == Some(&Value::Null);
       ```
     - Vérifier `current_pin` **uniquement si `current.summary.has_pin && pin_field_present`** (changement ou suppression du PIN).
     - Si `clearing_pin`, mettre `pin_salt = None; pin_hash = None;` puis après l'UPDATE SQL remettre `self.write_setting(LOCKED_KEY, "false")?;`.
     - Si `pin_field_present && !clearing_pin`, hacher le nouveau PIN comme aujourd'hui.
2. Dans `WorkspaceHubModal.svelte` (onglet `Compte & Collaboration`) :
   - Ajouter un bouton secondaire **`Retirer le PIN`** (visible quand `workspaceHub.activeAccount?.hasPin` est vrai, désactivé si `!currentPin || workspaceHub.loading`) qui appelle `workspaceHub.updateAccount(accountId, { currentPin, pin: null })` puis vide `currentPin` et `nextPin`.
3. Dans `src/workspace_hub/store.rs` (`#[cfg(test)] mod tests`) :
   - Ajouter le test **`pin_update_and_clear_enforces_current_pin_only_for_pin_changes`** vérifiant :
     1. mise à jour de `display_name` et `collab_preferences` sur un compte protégé par PIN (session déverrouillée) **sans** `current_pin` -> **Ok** ;
     2. modification (`"pin": "5678"`) ou suppression (`"pin": null`) **sans** `current_pin` -> **Err(`invalid_pin`)** ;
     3. suppression (`"pin": null`, `"current_pin": "2468"`) -> **Ok** et `updated.has_pin == false`.

---

## Correctif 3 (HAUT — Raccourcis globaux actifs sur session verrouillée & touche `Escape` muette sur la modale) — `App.svelte`

### Problèmes constatés
Dans `native/track-content-desktop/resources/ui-v2/src/App.svelte::onKeydown` :
1. Lorsque `workspaceHub.locked === true`, `Ctrl+K` continue d'ouvrir `CommandPaletteModal` **par-dessus l'écran de verrouillage**, `Ctrl+J` bascule `WorkPanel`, et `Ctrl+Shift+1..5` / `Ctrl+Shift+B` pilotent la Sidebar.
2. Lorsque `workspaceHub.modalOpen === true` (et `!workspaceHub.locked`), la touche `Escape` ne ferme pas `WorkspaceHubModal`.

### Correction exacte
Dans `App.svelte::onKeydown` :
1. Juste après le garde-fou zoom `Ctrl+/-`, ajouter :
   ```ts
   if (workspaceHub.locked) return;
   ```
2. Dans la chaîne `if (event.key === 'Escape')`, ajouter juste après `if (app.commandPaletteOpen)` :
   ```ts
   } else if (workspaceHub.modalOpen) {
     workspaceHub.closeModal();
   ```

---

## Correctif 4 (MOYEN — 3 finitions UX `WorkspaceHubModal.svelte` + enveloppe RPC `workspace_hub.rs`)

### Corrections exactes
1. **`WorkspaceHubModal.svelte` — création `+ Nouvelle niche` :**
   - Dans le `$effect` d'initialisation de `selectedChannelId`, remplacer `if (!selectedChannelId && workspaceHub.activeChannel)` par `if (!isNewChannel && !selectedChannelId && workspaceHub.activeChannel)` pour ne plus resélectionner visuellement l'ancienne chaîne quand on clique `+ Nouvelle niche`.
2. **`WorkspaceHubModal.svelte` — activation directe & post-archivage dans `Chaînes & ADN` :**
   - Dans `.editor-actions`, quand `selectedChannel && !isNewChannel && selectedChannel.channelId !== workspaceHub.activeChannel?.channelId`, afficher un bouton secondaire **`Activer cette chaîne`** appelant `workspaceHub.activateChannel(selectedChannel.channelId)`.
   - Après archivage (`updateChannel(selectedChannel.channelId, { archived: true })`), réaligner `selectedChannelId = workspaceHub.activeChannel?.channelId ?? ''`.
3. **`WorkspaceHubModal.svelte` — onglet `Projets de la niche` :**
   - Passer `<option value="" disabled>Choisir une niche…</option>` pour éviter qu'un utilisateur sélectionne une option vide qui est silencieusement ignorée par `assignProject`.
4. **`src/ui_bridge/workspace_hub.rs` — fallback `request_payload` :**
   - Dans le fallback (lorsque l'appelant JSON-RPC n'enveloppe pas dans `request`/`payload`), cloner l'objet et retirer les clés d'enveloppe RPC (`accountId`/`account_id` hors `channel.create`, `channelId`/`channel_id`, `activate`) afin que les appels RPC plats valident proprement contre les schémas `additionalProperties: false`.

---

## Revalidation obligatoire après les 4 correctifs

Exécuter séquentiellement (toutes code retour 0) et ajouter la section **`## Revalidation post-audit N1`** dans `native/track-content-desktop/docs/channel-autopilot-evolution/LOT-N1-REPORT.md` :

1. Vérification fichiers protégés intacts (`Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts`, `scripts/bridge-watch.ps1`), tailles en octets, `0 #[allow(dead_code)]`.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_hub --jobs 2 -- --test-threads=1` *(8 passed, 0 failed)*
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2 -- --test-threads=1`
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2 -- --test-threads=1`
7. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests`
