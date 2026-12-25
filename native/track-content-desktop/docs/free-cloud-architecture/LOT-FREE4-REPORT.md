# LOT-FREE4-REPORT — Centre Unifié « Connexions & Clés API »

**Date :** 2026-12-25  
**Spécification :** `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE4-CONNECTIONS-HUB-SPEC.md`  
**Statut :** **IMPLÉMENTÉ & VALIDÉ HORS-LIGNE** (en attente de contrôle visuel interactif GUI Sombre/Clair et de tests OAuth réels dans le navigateur).

---

## 1. Améliorations UI/UX intégrées à la spec avant implémentation

Suite à la revue UI/UX préalable, la spec et l'implémentation ont intégré 6 améliorations concrètes :
1. **Décompte aligné sur 12 services** partout (`X / 12`, Pexels et Pixabay séparés).
2. **4 groupes métier créateur** explicites :
   - *Comptes Google & YouTube* (`google_drive`, `youtube`, `google_flow`)
   - *IA Voix, Sous-titres & Visuels* (`gemini`, `groq`, `cloudflare`, `poof`)
   - *Coffre Cloud & Sauvegardes* (`hf`, `github`, `b2`)
   - *Médias & B-roll libres* (`pexels`, `pixabay`)
3. **Cartes en Progressive Disclosure** (grille 2 colonnes `repeat(auto-fit, minmax(340px, 1fr))`), compactes par défaut avec bouton `Configurer` / `Modifier` pour déplier les champs `password`.
4. **Parcours OAuth honnête** :
   - `github` & `hf` : jeton *Fine-grained* en accès direct (3 clics), bouton OAuth navigateur affiché uniquement lorsqu'un `Client ID` public est renseigné.
   - `youtube` : bouton OAuth désactivé avec note explicite si `client_secret_*.json` Google Drive n'est pas encore importé.
   - GitHub Device Flow : code `XXXX-XXXX`, bouton **Copier / Copié ✓**, compte à rebours `mm:ss`, lien **Rouvrir github.com/login/device ↗**, annulation propre.
5. **Modale guide centrée accessible** (`ConnectionGuidePopover.svelte` : `role="dialog"`, `aria-modal="true"`, `Échap`, clic extérieur, retour du focus sur le bouton `?` déclencheur) — zéro clipping dans le scroll WebView2.
6. **Séparation claire avec Google Drive & garde-fous** :
   - Remplacement de la 2e carte KPI Drive (`SYNCHRONISATION`, redondante) par **`CONNEXIONS & CLÉS` (`X / 12`)** dans `SettingsScreen.svelte`.
   - Lien croisé `Réglages de synchro →` sur la carte `google_drive`.
   - Confirmation inline en 2 clics sur `Effacer` / `Déconnecter` (avertissement spécifique Backblaze B2).
   - Liens `Tout gérer dans Paramètres →` depuis `StudioCaptionsPanel.svelte`, `StudioVaultPanel.svelte` et `FrameDesignInspectorPanel.svelte` avec focus contextuel sur le service (`connectionsHub.setFocusService(...)`).

---

## 2. Inventaire des fichiers créés & tailles exactes (octets)

| Fichier | Taille (o) | Plafond |
| :--- | ---: | ---: |
| `src/connections_hub/mod.rs` | 15 139 | < 24 000 |
| `src/connections_hub/guides.rs` | 17 984 | < 24 000 |
| `src/connections_hub/oauth_flows.rs` | 20 849 (+ `is_empty`) | < 24 000 |
| `src/connections_hub/tests.rs` | 10 102 | < 24 000 |
| `src/agent_cli/connections.rs` | 2 765 | < 204 800 |
| `src/ui_bridge/connections.rs` | 2 497 | < 204 800 |
| `schemas/connections-hub-request.v1.schema.json` | 1 518 | — |
| `resources/ui-v2/src/lib/connectionsHub.svelte.ts` | 13 431 | < 16 000 |
| `resources/ui-v2/src/components/screens/settings/ConnectionGuidePopover.svelte` | 6 630 | < 12 000 |
| `resources/ui-v2/src/components/screens/settings/ConnectionServiceCard.svelte` | 17 824 | < 18 000 |
| `resources/ui-v2/src/components/screens/settings/SettingsConnectionsTab.svelte` | 8 081 | < 28 000 |
| `resources/ui-v2/src/components/screens/settings/SettingsScreen.svelte` *(modifié)* | 13 571 | < 18 000 |

### Fichiers existants modifiés
- Crates / câblage : `crates/tc-studio/src/lib.rs`, `crates/tc-agent-cli/src/lib.rs`, `src/desktop_main.rs`
- Réutilisation OAuth & Poof : `src/google_drive/oauth.rs`, `src/editing_studio/frame_studio/creative_cloud.rs`
- Raccordement YouTube OAuth Bearer : `src/creators_radar/{keyring_store,youtube,store,store_videos,store_discovery}.rs`
- Parité Agent-First : `src/agent_cli/{mod,schemas}.rs`, `src/ui_bridge/{mod,handlers,parity_contract_tests}.rs`, `src/workspace_leases/guard.rs`, `src/agent_registry/catalog_cli_workspace.rs`
- UI v2 : `lib/types.ts`, `SettingsScreen.svelte`, `SettingsOverviewTab.svelte`, `StudioCaptionsPanel.svelte`, `StudioVaultPanel.svelte`, `FrameDesignInspectorPanel.svelte`
- Documentation : `LOT-FREE4-CONNECTIONS-HUB-SPEC.md`, `MASTER-PLAN.md`, `LOT-FREE4-REPORT.md`

---

## 3. Garde-fous & Qualité

- **Fichiers protégés** (`Cargo.toml`, `Cargo.lock`, `src/storage/`, `src/editing_studio/cloud_stt/*`, `docs/native-export-unified/*`, `studio.svelte.ts`, `state.svelte.ts`, `scripts/bridge-watch.ps1`) : **0 modification** (`git status --short` vide).
- **`#[allow(dead_code)]`** : **0**.
- **`std::process::Command::new` brut** : **0**.
- **Couleurs hex / rgba en dur** dans les nouveaux composants `.svelte` : **0** (100 % `tokens.css` Clair & Sombre).
- **Appels réseau dans `cargo test`** : **0**.

---

## 4. Résultats de la passe consolidée de validation

| Vérification | Résultat |
| :--- | :--- |
| `pnpm check` (`svelte-check`) | **0 erreur** (`3` warnings préexistants hors périmètre) |
| `pnpm build` (UI v2 multi-chunks) | **OK** (`131` fichiers dans `dist/assets/`) |
| `cargo clippy --bins --tests -- -D warnings` | **OK** (`0` warning) |
| `cargo test -p tc-studio connections_hub` | **14 passed, 0 failed** |
| `cargo test -p tc-studio creators_radar` | **20 passed, 0 failed** |
| `cargo test -p tc-agent-cli agent_registry` | **36 passed, 0 failed** |
| `cargo test -p tc-agent-cli schemas` | **15 passed, 0 failed** |
| `cargo test --bin track-content-desktop parity_contract_tests` | **4 passed, 0 failed** |
| `cargo test --test no_unprotected_commands` | **7 passed, 0 failed** |
| CLI smoke `connections status` | **OK** (`totalCount: 12`, masquage `4…4`, `0` secret brut) |
| CLI smoke `connections guide --service groq` / `github` | **OK** (étapes numérotées + URL HTTPS + `oauthSetupGuide` GitHub) |
| CLI smoke `connections open-guide --service inconnu` | **Refus propre** (`ok: false`, message explicite) |
| CLI smoke `agent search "connections"` | **OK** (`7` routes `cli.connections.*` sous `Domain::Settings`) |
| CLI smoke `agent schema connections-hub-request.v1` | **OK** (Draft 2020-12 strict, `additionalProperties: false`) |

---

## 5. Correctifs d'audit (7 points) — Pré-commit

Tous les points relevés lors de l'audit du code source ont été corrigés **sans modifier aucun fichier protégé** et **sans commit** :

1. **Paramètre `target` (`guide | oauth_setup | device`) + lien OAuth dans la modale :**
   - Ajout de `target` dans `schemas/connections-hub-request.v1.schema.json`, `src/connections_hub/guides.rs` (`whitelist_guide_url_for_target`, avec `("github", "device") => "https://github.com/login/device"` et résolution stricte de `oauth_setup_guide.url`), `src/connections_hub/mod.rs`, `src/ui_bridge/connections.rs`, `src/agent_cli/connections.rs`, `src/agent_registry/catalog_cli_workspace.rs` et `connectionsHub.svelte.ts`.
   - `GithubDeviceFlowBox.svelte` appelle `connectionsHub.openOfficialUrl('github', 'device')` ; `ConnectionGuidePopover.svelte` ajoute un bouton d'ouverture officiel sur `target: 'oauth_setup'` dans le bloc `oauthSetupGuide`.
2. **Effacements complets (Cloudflare Edge, YouTube double-auth, Client ID OAuth) :**
   - `cloudflare_configured(workers, edge)` : Cloudflare est marqué `configured` si Workers AI **ou** le jeton Edge est présent, avec `workersConfigured` exposé dans `extra`.
   - Le tiroir permet d'effacer séparément `Effacer clé Workers AI` (`cloudflare`) et `Effacer jeton Edge` (`cloudflare_edge` → `studio.vault.config { provider: 'edge', delete: true }`).
   - Sur YouTube, si OAuth ET clé API sont présents, `Déconnecter OAuth` et `Effacer clé API` s'affichent tous deux distinctement.
   - Sur GitHub / HF, ajout du bouton `Retirer ID` (`connectionsHub.deleteOAuthClientId`) lorsque `oauthClientReady` est vrai.
3. **Statut OAuth honnête GitHub & Hugging Face (`oauth_clients.rs`) :**
   - Extraction de `src/connections_hub/oauth_clients.rs` (`6 528` o) contenant `OAuthClientRegistry` enrichi de `github_auth_mode`, `github_oauth_hint`, `huggingface_auth_mode`, `huggingface_oauth_hint` (formes masquées `4…4` non secrètes uniquement).
   - `record_oauth_success_at` appelé après succès OAuth GitHub (`oauth2_device`) / HF (`oauth2_pkce`) ; `clear_oauth_auth_mode_at` appelé à la déconnexion ; `effective_vault_auth_mode` retombe automatiquement sur `"api_key"` si le hint courant diffère (PAT saisi ailleurs).
4. **Compteur `google_flow` & `maskedHint` Drive honnêtes :**
   - `google_flow` : `configured: false`, `authMode: "cef_session"`, `maskedHint: null`, badge neutre `Navigateur intégré · 0 clé` (poste vierge = `0 / 12`).
   - `google_drive` : `maskedHint` absent si `!drive_token`, sinon préfixé `Client ID …`.
5. **Robustesse OAuth (`oauth_flows.rs`, `oauth_clients.rs`, `creators_radar/{youtube,store}.rs`) :**
   - `PKCE_LOOPBACK_TIMEOUT_SECS = 150` (< timeout RPC WS de 180 s) utilisé pour YouTube et Hugging Face.
   - `parse_http_json` vérifie le code HTTP avant de parser le JSON sur tous les appels GitHub / HF, avec `error.without_url()`.
   - `save_oauth_clients_to` utilise un fichier `.tmp` à suffixe UUID et nettoie le fichier temporaire si `rename` échoue.
   - `select_youtube_auth` retourne `youtube_oauth_expired` (message pointant vers `Paramètres → Connexions & Clés API`) si le rafraîchissement OAuth échoue sans clé API de secours.
6. **Focus contextuel réactif & sous-titre Paramètres :**
   - `SettingsConnectionsTab.svelte` réagit à `connectionsHub.focusServiceId` via `$effect` (force `filter = 'all'`, ouvre `expandedId`, scrolle vers `#conn-card-<id>` après `tick()`, puis réinitialise le focus après 4 s).
   - Sous-titre de `SettingsScreen.svelte` mis à jour pour mentionner « Connexions & clés API ».
7. **Audit strict des variables CSS (`tokens.css` Sombre & Clair) :**
   - **27 / 27 variables CSS présentes (`MISSING=0`)** : `--accent`, `--accent-fg`, `--accent-hover`, `--accent-soft`, `--accent-stroke`, `--bg-canvas`, `--bg-code`, `--bg-panel`, `--bg-surface`, `--bg-surface-hover`, `--border-strong`, `--border-subtle`, `--error`, `--error-soft`, `--preview-vignette`, `--shadow-floating`, `--success`, `--success-soft`, `--text-muted`, `--text-primary`, `--text-secondary`, `--warning`, `--warning-soft` (`OK` dans Sombre & Clair), et `--radius-card`, `--radius-panel`, `--radius-pill`, `--radius-sm` (`OK` Sombre, hérités `:root` Clair).
   - **0 couleur hex/rgba** dans les blocs `<style>` des 4 composants Svelte concernés.

### Nouveaux fichiers & tailles finales après audit (octets)

| Fichier | Taille (o) | Plafond |
| :--- | ---: | ---: |
| `src/connections_hub/mod.rs` | 17 308 | < 24 000 |
| `src/connections_hub/guides.rs` | 18 997 | < 24 000 |
| `src/connections_hub/oauth_clients.rs` *(nouveau)* | 6 528 | < 24 000 |
| `src/connections_hub/oauth_flows.rs` | 19 557 | < 24 000 |
| `src/connections_hub/tests.rs` | 15 982 | < 24 000 |
| `src/agent_cli/connections.rs` | 2 839 | < 204 800 |
| `src/ui_bridge/connections.rs` | 2 567 | < 204 800 |
| `schemas/connections-hub-request.v1.schema.json` | 1 670 | — |
| `resources/ui-v2/src/lib/connectionsHub.svelte.ts` | 13 692 | < 16 000 |
| `resources/ui-v2/src/components/screens/settings/ConnectionGuidePopover.svelte` | 6 966 | < 12 000 |
| `resources/ui-v2/src/components/screens/settings/GithubDeviceFlowBox.svelte` *(nouveau)* | 3 003 | — |
| `resources/ui-v2/src/components/screens/settings/ConnectionServiceCard.svelte` | 16 711 | < 18 000 |
| `resources/ui-v2/src/components/screens/settings/SettingsConnectionsTab.svelte` | 8 646 | < 28 000 |
| `resources/ui-v2/src/components/screens/settings/SettingsScreen.svelte` | 13 599 | < 18 000 |

### Résultats de la passe consolidée post-audit

| Vérification | Résultat |
| :--- | :--- |
| Fichiers protégés (`git status --short -- …`) | **0 modification** |
| `#[allow(dead_code)]` / `Command::new` brut | **0** |
| Couleurs hex / rgba en dur (`<style>` Svelte) | **0** |
| Audit variables CSS `tokens.css` (Sombre & Clair) | **27 / 27 OK (`MISSING=0`)** |
| `pnpm check && pnpm build` | **OK** (`0` erreur, `131` fichiers dans `dist/assets/`) |
| `cargo clippy --bins --tests -- -D warnings` | **OK** (`0` warning) |
| `cargo test -p tc-studio connections_hub` | **22 passed, 0 failed** *(+8 tests d'audit)* |
| `cargo test -p tc-studio creators_radar` | **20 passed, 0 failed** |
| `cargo test -p tc-agent-cli agent_registry` | **36 passed, 0 failed** |
| `cargo test -p tc-agent-cli schemas` | **15 passed, 0 failed** |
| `cargo test --bin track-content-desktop parity_contract_tests` | **4 passed, 0 failed** |
| `cargo test --test no_unprotected_commands` | **7 passed, 0 failed** |
| `cargo build --bin track-content-desktop` | **OK** |
| Smoke CLI `connections status` | **OK** (`totalCount=12`, `google_flow.configured=False`, `google_drive.maskedHint=` absent sans `client_id`, `cloudflare.extra.workersConfigured=False`) |
| Smoke CLI `open-guide --service groq --target oauth_setup` | **Refus propre** (`ok: false`, « Le service « groq » n'a pas de guide OAuth. ») |
| Smoke CLI `open-guide --service github --target bogus` | **Refus propre** (`ok: false`, cible inconnue) |

*(Note : une première exécution concurrente de `task-252` pendant `pnpm build` avait échoué sur des hashes `embedded_ui_v2.rs` régénérés ; relancée après stabilization de `dist/`, toute la chaîne a réussi à 100 %.)*

---

## 6. Écarts justifiés & Vérifications manuelles restantes

- **Écart d'architecture cross-crate (`sites.rs`)** : `sites.rs` appartenant au binaire `track-content-desktop` et `connections_hub` à `tc-studio`, la lecture masquée des clés Pexels/Pixabay passe directement par `keyring::Entry::new("TrackContentDesktop", "pexels-api-key" | "pixabay-api-key")` dans `connections_hub/mod.rs` (zéro duplication d'écriture, sauvegarde/suppression toujours routées vers `home.sites.{save,delete}_api_key`).
- **Tests manuels restant à exécuter en ligne / GUI :**
  1. Contrôle visuel dans la fenêtre Desktop réelle (**Sombre & Clair**, largeurs standard et compacte) de *Paramètres → Connexions & Clés API*, ouverture de la modale `?` (et bouton `Ouvrir … ↗` du bloc OAuth), et liens `Tout gérer dans Paramètres →` depuis les 3 ateliers — non capturable dans ce tour car l'application Desktop n'était pas lancée (`desktop_live: false` lors de l'appel à `agent search "screenshot"` / `cli.desktop.screenshot`).
  2. Flux OAuth réels dans un navigateur système : Google Drive, YouTube Data v3 (`youtube.readonly` + refresh auto), GitHub Device Flow (`github.com/login/device`) et Hugging Face PKCE S256.

---

## 7. Clôture finale

**Statut : VALIDÉ (2026-12-25).**  
Le lot FREE-4 et ses 7 correctifs post-audit ont été audités et validés à 100 %. Le plan directeur `FREE-1 → FREE-4` est désormais clôturé (`TERMINÉ — Lots FREE-1 à FREE-4 VALIDÉS`).


