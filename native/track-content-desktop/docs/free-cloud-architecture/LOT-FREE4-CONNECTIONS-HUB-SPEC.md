# LOT-FREE4-CONNECTIONS-HUB-SPEC — Centre Unifié « Connexions & Clés API » dans Paramètres, OAuth 2.0 Navigateur (Google Drive / YouTube / GitHub / Hugging Face) & Guides `?` Étape par Étape

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-25  
**Socle vérifié :** `main @ 15a8ebbc` (Lots FREE-1 à FREE-3 validés et commités).  
**Plan parent :** `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md`  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE4-REPORT.md`

---

## 0. Inventaire exact & Garde-fous stricts

### Objectif produit
Rassembler **100 % des services externes du logiciel qui requièrent une clé API, un jeton ou une authentification** dans une seule section dédiée de l'écran **Paramètres** (*« Connexions & Clés API »*) :
1. **OAuth 2.0 / confirmation navigateur** partout où le fournisseur le permet sans backend payant :
   - **Google Drive** (OAuth 2.0 PKCE déjà existant),
   - **YouTube Data API v3** (OAuth 2.0 PKCE `youtube.readonly` réutilisant le client Google Desktop importé pour Drive + repli clé API ; bouton OAuth désactivé avec note explicite si `client_secret_*.json` Drive n'est pas encore importé),
   - **GitHub Releases** (Jeton *Fine-grained* en accès direct rapide + OAuth 2.0 **Device Flow RFC 8628** en parcours guidé 2 étapes une fois le `Client ID` renseigné : code `XXXX-XXXX` + compte à rebours `mm:ss` + bouton `Copié ✓` + lien *« Rouvrir github.com/login/device ↗ »* + sondage non bloquant),
   - **Hugging Face** (Jeton *Fine-grained* en accès direct rapide + OAuth 2.0 **PKCE S256** vers `https://huggingface.co/oauth/authorize` une fois le `Client ID` renseigné),
   - **Google Flow (CEF)** (session navigateur intégrée — 0 clé).
2. **Icône d'aide interactive `?` étape par étape** sur **chaque** service nécessitant une clé API (et sur l'étape unique d'identifiant OAuth), ouvrant une **modale légère centrée** (`role="dialog"`, `aria-modal="true"`, `Échap`, clic extérieur, retour du focus sur `?`) avec :
   - un bouton **« Ouvrir la page officielle ↗ »** ouvrant exactement la bonne URL dans le navigateur système (liste blanche stricte côté Rust par `service_id`),
   - **3 à 5 étapes numérotées ultra-claires** indiquant exactement où cliquer pour générer/récupérer la clé,
   - un rappel **« 0 € · Sans carte »** et les permissions minimales à cocher.
3. **Zéro duplication de secrets & séparation claire avec l'onglet Drive :** les clés restent stockées dans leurs entrées Windows Keyring existantes (`TrackContentDesktop` et `track-content-desktop.google-drive-oauth`). *Connexions & Clés API* gère l'authentification et les clés des **12 services** ; *Google Drive & Cloud* gère la synchronisation et le Pont Gemini (avec lien croisé `Réglages de synchro →` sur la carte `google_drive`). Les tiroirs existants dans les ateliers restent fonctionnels et affichent un lien discret **« Tout gérer dans Paramètres → »** ciblant le service concerné.

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` et `Cargo.lock` *(0 nouvelle dépendance)*
- `native/track-content-desktop/src/storage/`
- `native/track-content-desktop/src/editing_studio/cloud_stt/*`
- `native/track-content-desktop/docs/native-export-unified/*`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (`204 800` o) ; chaque fichier sous `src/connections_hub/` **< 24 000 o**.
- **0 fichier UI v2 > 45 Ko** (`46 080` o) ; `SettingsScreen.svelte` (13 037 o) **< 18 000 o** ; `SettingsConnectionsTab.svelte` **< 28 000 o** ; `ConnectionServiceCard.svelte` **< 18 000 o** ; `ConnectionGuidePopover.svelte` **< 12 000 o** ; `connectionsHub.svelte.ts` **< 16 000 o**.
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`** brut, **0 appel réseau** dans `cargo test`, **0 couleur hex/rgba codée en dur** dans les nouveaux styles Svelte (`100 %` `tokens.css` Clair & Sombre).

### Nouveaux fichiers à créer (11 fichiers)
1. `native/track-content-desktop/src/connections_hub/mod.rs` — Agrégation de statut des 12 services (`connections_status`), configuration non-secrète des `client_id` OAuth publics (`connections-oauth-clients.json`), ouverture whitelistée `open_guide_url(service_id)` et orchestration des 7 actions.
2. `native/track-content-desktop/src/connections_hub/guides.rs` — Catalogue déclaratif SSOT des **12 services** répartis en **4 groupes métier créateur** : `id`, `label`, `category`, `category_label`, `used_by`, `auth_modes`, `zero_cost_note`, `shared_note`, `guide` (`url`, `url_label`, `steps`, `security_tip`) et `oauth_setup_guide` (pour obtenir le `client_id` gratuit une seule fois).
3. `native/track-content-desktop/src/connections_hub/oauth_flows.rs` — Moteur OAuth 2.0 pur Rust :
   - **YouTube OAuth 2.0 PKCE loopback** (`https://www.googleapis.com/auth/youtube.readonly`, réutilise `client_id`/`client_secret` Google Drive, stocke le `OAuthTokenSet` dans Keyring `TrackContentDesktop` sous `youtube-oauth:{account_id}`, rafraîchissement auto).
   - **GitHub OAuth 2.0 Device Flow (RFC 8628)** : `start_github_device_flow` (renvoie `sessionId`, `userCode`, `verificationUri`, `expiresIn`, `interval` ; conserve `device_code` uniquement en mémoire dans un `Mutex<HashMap<String, PendingDeviceSession>>` borné et jamais sérialisé vers l'UI/CLI !) + `poll_github_device_flow(session_id)` (enregistre `access_token` dans `asset_vault::keyring` `gh-token:default` dès validation).
   - **Hugging Face OAuth 2.0 PKCE loopback** (`https://huggingface.co/oauth/authorize` + `https://huggingface.co/oauth/token`, `scope = "openid profile read-repos"`, `code_challenge_method = S256`, enregistre `access_token` dans `asset_vault::keyring` `hf-token:default`).
   - **Google Drive OAuth 2.0** : délègue proprement à `crate::google_drive::{connect_api_v3_interactive, disconnect_api_v3}`.
4. `native/track-content-desktop/src/connections_hub/tests.rs` — **≥ 14 tests unitaires 100 % hors-ligne** (0 appel réseau, 0 écriture Keyring réel).
5. `native/track-content-desktop/src/agent_cli/connections.rs` — 7 sous-commandes CLI `connections <status|guide|open-guide|oauth-client-set|oauth-start|oauth-poll|oauth-disconnect>`.
6. `native/track-content-desktop/src/ui_bridge/connections.rs` — 7 handlers RPC `connections.{status,guide,open_guide,oauth.client_set,oauth.start,oauth.poll,oauth.disconnect}`.
7. `native/track-content-desktop/schemas/connections-hub-request.v1.schema.json` — Schéma Draft 2020-12 strict (`"additionalProperties": false`).
8. `native/track-content-desktop/resources/ui-v2/src/lib/connectionsHub.svelte.ts` — Store Svelte 5 unifié (état des 12 services, `focusServiceId` pour le saut contextuel depuis les ateliers, actions save/delete routées vers les RPC canoniques existants, machine à états GitHub Device Flow avec minuteur de sondage + compte à rebours + bouton Copier le code, OAuth PKCE et guides `?`).
9. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/ConnectionGuidePopover.svelte` — Modale légère centrée accessible (`role="dialog"`, `aria-modal="true"`, touche `Échap`, clic extérieur, retour du focus sur `?`, 100 % `tokens.css`) affichant les étapes numérotées + bouton *« Ouvrir la page officielle ↗ »* + rappel 0 €/sécurité.
10. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/ConnectionServiceCard.svelte` — Carte service en **Progressive Disclosure** (mode lecture compact par défaut, bouton `Configurer` / `Modifier` pour déplier les champs, confirmation inline 2 clics sur `Effacer` / `Déconnecter`, parcours OAuth honnête et encart GitHub Device Flow).
11. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/SettingsConnectionsTab.svelte` — Section complète **Connexions & Clés API** regroupant les **12 services** en **4 groupes métier** (grille 2 colonnes), barre de progression `X / 12`, filtres rapides et guides `?`.

### Fichiers existants à modifier (vérifiés sur `HEAD 15a8ebbc`)
1. `native/track-content-desktop/src/lib.rs` (et/ou crate parent contenant `google_drive` / `workspace_hub` / `creators_radar`) — Déclarer `pub mod connections_hub;`.
2. `native/track-content-desktop/src/creators_radar/keyring_store.rs` & `store.rs` & `youtube.rs` — Ajouter la lecture/sauvegarde/suppression du jeton OAuth YouTube (`youtube-oauth:{account_id}`), et permettre aux appels YouTube Data API v3 d'utiliser **`Authorization: Bearer <oauth_token>`** (avec refresh auto via `google_drive::oauth::refresh_access_token`) lorsqu'une session OAuth YouTube est connectée, avec repli transparent sur la clé API v3 si présente.
3. `native/track-content-desktop/src/agent_cli/mod.rs` & `src/agent_cli/schemas.rs` — Router `["connections", rest @ ..] => connections::handle_connections_cli(rest)` et enregistrer `schema!("connections-hub-request.v1.schema.json")`.
4. `native/track-content-desktop/src/ui_bridge/mod.rs` & `src/ui_bridge/handlers.rs` — Déclarer `pub mod connections;` et dispatcher `m if m.starts_with("connections.") => connections::dispatch(...)`.
5. `native/track-content-desktop/src/workspace_leases/guard.rs` — Ajouter `"connections.guide"` à `READ_METHODS` (`connections.status` est déjà couvert par le suffixe `.status`).
6. `native/track-content-desktop/src/agent_registry/catalog_cli.rs` (ou `catalog_cli_workspace.rs`) — Enregistrer les **7** commandes `cli.connections.*` sous `Domain::Settings` avec leurs 7 équivalents RPC 1:1 `connections.*` et `Some("connections-hub-request.v1.schema.json")`.
7. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` — Enregistrer tous les nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.
8. `native/track-content-desktop/resources/ui-v2/src/lib/types.ts` — Étendre `SettingsDashboardTab` à `'overview' | 'connections' | 'google_drive' | 'appearance' | 'system'`.
9. `native/track-content-desktop/resources/ui-v2/src/components/screens/settings/SettingsScreen.svelte` & `SettingsOverviewTab.svelte` — Ajouter l'onglet **Connexions & Clés API** (2e position dans `SECTIONS` + raccourci KPI / Vue d'ensemble).
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioCaptionsPanel.svelte`, `StudioVaultPanel.svelte` & `frame-design/FrameDesignInspectorPanel.svelte` — Ajouter un lien discret **« Tout gérer dans Paramètres → »** ouvrant `settingsStore.setTab('connections'); app.openScreen('settings');`.
11. `native/track-content-desktop/docs/free-cloud-architecture/MASTER-PLAN.md` *(mise à jour statut en fin de lot)*.

---

## Étape 1 — Catalogue SSOT des 12 Services, 4 Groupes Métier & Guides `?` (`connections_hub/guides.rs`)

Les **12 services** sont regroupés en **4 groupes métier créateur** (et non par protocole) :
1. **Comptes Google & YouTube** : `google_drive`, `youtube`, `google_flow`
2. **IA Voix, Sous-titres & Visuels** : `gemini`, `groq`, `cloudflare`, `poof`
3. **Coffre Cloud & Sauvegardes** : `hf`, `github`, `b2`
4. **Médias & B-roll libres** : `pexels`, `pixabay`

Chaque service de la liste ci-dessous DOIT figurer dans `ALL_SERVICE_GUIDES` avec :
- son `id` canonique,
- `used_by` (liste exacte des fonctionnalités alimentées),
- `auth_modes` (`oauth2_pkce`, `oauth2_device`, `cef_session`, `api_key`),
- `guide.url` (HTTPS strict vérifié, utilisé par `open_guide_url(service_id)` — **aucune URL arbitraire acceptée**),
- `guide.steps` (3 à 5 étapes précises en français simple, prêtes à suivre sans chercher),
- `guide.security_tip` (permissions minimales & rappel 0 € / sans carte).

| `id` | Service | Fonctionnalités (`usedBy`) | Modes d'auth | URL officielle whitelistée (`guide.url`) | Étapes rapides du guide `?` |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `google_drive` | **Google Drive** | Synchronisation projets, pont Gemini | `oauth2_pkce` | `https://console.cloud.google.com/apis/credentials` | 1. Créer/sélectionner un projet Google Cloud et activer *Google Drive API*. 2. *Identifiants → + Créer → ID client OAuth → Application de bureau*. 3. Télécharger le fichier `client_secret_*.json` et l'importer ici. 4. Cliquer **Se connecter avec Google** et valider dans le navigateur. |
| `youtube` | **YouTube Data v3** | Hub Créateurs, Radar & Découverte | `oauth2_pkce`, `api_key` | `https://console.cloud.google.com/apis/library/youtube.googleapis.com` | **OAuth (recommandé si Drive configuré) :** 1. Activer *YouTube Data API v3* dans le même projet Google Cloud. 2. Cliquer **Se connecter avec Google**. **Ou Clé API :** 3. *Identifiants → + Créer → Clé API* → restreindre à *YouTube Data API v3* → copier et coller ici. |
| `github` | **GitHub Releases** | Coffre Cloud (packs privés < 2 Gio) | `oauth2_device`, `api_key` | `https://github.com/settings/personal-access-tokens/new` | **OAuth navigateur (Device Flow) :** renseigner le *Client ID* de ton OAuth App GitHub (Device Flow activé) puis cliquer **Connecter GitHub** et valider le code affiché sur `github.com/login/device`. **Ou Jeton PAT :** 1. Ouvrir *Fine-grained personal access tokens*. 2. Sélectionner uniquement le dépôt de tes packs. 3. *Repository permissions → Contents : Read-only*. 4. Générer et coller ici. |
| `hf` | **Hugging Face** | Coffre Cloud (100 Go privés) | `oauth2_pkce`, `api_key` | `https://huggingface.co/settings/tokens/new?tokenType=fineGrained` | **OAuth navigateur (PKCE) :** renseigner le *Client ID* d'une OAuth App publique Hugging Face puis cliquer **Connecter Hugging Face**. **Ou Jeton :** 1. Ouvrir *Access Tokens → Create new token (Fine-grained)*. 2. Cocher uniquement la lecture sur ton bucket/dataset privé. 3. Créer, copier (`hf_...`) et coller ici. |
| `google_flow` | **Google Flow (CEF)** | Frame & Design (Nano Banana 3 · 20 img/j + 200 upscales 2K) | `cef_session` | `https://labs.google/fx/tools/flow` | 1. Cliquer **Ouvrir dans le navigateur intégré**. 2. Se connecter à ton compte Google directement dans l'onglet CEF. 3. La session reste persistante : aucune clé API à copier. |
| `gemini` | **Google AI Studio (Gemini)** | Voice Studio TTS, Légendes STT, Frame Vision | `api_key` | `https://aistudio.google.com/apikey` | 1. Ouvrir Google AI Studio et se connecter avec un compte Google. 2. Cliquer **Create API key** (ou **Get API key**). 3. Choisir un projet **sans compte de facturation** (Free Tier 0 €). 4. Copier la clé (`AIza...`) et la coller ici (partagée automatiquement avec Voix, Légendes et Frame Studio). |
| `groq` | **Groq** | Légendes STT (Whisper Turbo · 2 h/j · ZDR) | `api_key` | `https://console.groq.com/keys` | 1. Créer un compte gratuit (sans carte) et ouvrir *API Keys*. 2. Cliquer **Create API Key**, la nommer et la copier (`gsk_...`). 3. *(Recommandé pour le mode Privé)* Aller dans *Settings → Data Controls* et activer **Zero Data Retention (ZDR)**. 4. Coller la clé ici. |
| `cloudflare` | **Cloudflare** | Légendes STT (repli), Fonds Flux (0 €), Index Edge D1 | `api_key` | `https://dash.cloudflare.com/profile/api-tokens` | 1. Ouvrir un compte Cloudflare gratuit **sans ajouter de carte bancaire** (ne pas activer R2). 2. Copier ton **Account ID** (visible dans l'URL ou colonne droite du tableau de bord). 3. Aller dans *API Tokens → Create Token → Custom token* et ajouter la permission **Account · Workers AI · Read/Run**. 4. Copier le jeton et renseigner les deux champs ici *(+ URL `*.workers.dev` et `EDGE_ADMIN_TOKEN` si tu déploies l'Index Edge D1)*. |
| `b2` | **Backblaze B2** | Sauvegardes SQLite (10 Go gratuits) | `api_key` | `https://secure.backblaze.com/b2_buckets.htm` | 1. Créer un compte gratuit sans carte et créer un bucket **Privé** (jamais public). 2. Relever son **Bucket ID** et vérifier dans *Caps & Alerts* que les plafonds gratuits (10 Go / 1 Go/j) sont actifs. 3. Aller dans *Application Keys → Add a New Application Key* restreinte à ce seul bucket (*Read and Write*). 4. Copier `keyID` et `applicationKey` (affichée une seule fois) et coller les 3 valeurs ici. |
| `poof` | **Poof API** | Frame & Design — Détourage 1-clic (opt-in, 100/mois) | `api_key` | `https://poof.bg/` | 1. Créer un compte gratuit sur `poof.bg` (sans carte bancaire). 2. Ouvrir l'espace développeur / tableau de bord API et générer une clé API. 3. Copier et coller la clé ici. 4. Vérifier les conditions commerciales Poof avant un usage YouTube monétisé. |
| `pexels` | **Pexels** | Recherche B-roll & photos libres | `api_key` | `https://www.pexels.com/api/` | 1. Créer un compte Pexels gratuit et ouvrir la page *Pexels API*. 2. Cliquer **Request API Access** (validation quasi immédiate, usage personnel/créatif). 3. Copier la clé API affichée et la coller ici. |
| `pixabay` | **Pixabay** | Recherche B-roll, images & sons libres | `api_key` | `https://pixabay.com/api/docs/` | 1. Se connecter sur Pixabay puis ouvrir la page *API Documentation*. 2. Faire défiler jusqu'à la section **Parameters** : ta clé personnelle s'affiche directement à côté de `key`. 3. Copier et coller la clé ici. |

*(Total : 12 cartes exactes — Pexels et Pixabay étant 2 entrées séparées dans `src/sites.rs` — toutes vérifiées présentes dans le code réel.)*

---

## Étape 2 — Moteur OAuth 2.0 Navigateur (`connections_hub/oauth_flows.rs` & raccordement YouTube)

### 2.1 Configuration non-secrète des `client_id` OAuth publics (`connections-oauth-clients.json`)
Stockée dans `<desktop_data>/connections-oauth-clients.json` (écriture atomique `.tmp` → `rename`, **aucun secret jamais écrit dedans**) :
```rust
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct OAuthClientRegistry {
    pub github_client_id: Option<String>,
    pub huggingface_client_id: Option<String>,
}
```
Validation stricte : `client_id` ASCII imprimable sans espace ni contrôle (`6..=160` chars).
*(Pour Google Drive & YouTube, réutiliser directement `drive_config.api_v3_client_id` + `google_drive::oauth::load_client_secret()` afin que l'utilisateur n'importe qu'un seul fichier Google Desktop !)*

### 2.2 GitHub OAuth 2.0 Device Flow (RFC 8628 — sans secret, non bloquant)
1. **`start_github_device_flow(client_id)` :**
   - `POST https://github.com/login/device/code` avec `Accept: application/json` et formulaire `client_id=<id>&scope=repo`.
   - Parse pure `parse_github_device_code_response(&Value) -> Result<GitHubDeviceStart, String>` : lit `device_code`, `user_code`, `verification_uri`, `expires_in` (défaut 900), `interval` (défaut 5).
   - Vérifie que `verification_uri` commence par `https://github.com/` (sécurité anti-redirection).
   - Crée un `session_id = uuid::Uuid::new_v4().simple().to_string()`, stocke `(client_id, device_code, expires_at_epoch, interval)` dans un `Mutex<HashMap<String, PendingDeviceSession>>` en mémoire (en purgeant les sessions expirées).
   - Ouvre `verification_uri` dans le navigateur système via `crate::google_drive::oauth::open_in_system_browser(&verification_uri)?`.
   - Retourne `{ ok: true, mode: "device_flow", sessionId, userCode, verificationUri, expiresIn, interval }` (**jamais `device_code`**).
2. **`poll_github_device_flow(session_id)` :**
   - Lit la session en mémoire (erreur claire si expirée/inconnue).
   - `POST https://github.com/login/oauth/access_token` avec `Accept: application/json` et formulaire `client_id`, `device_code`, `grant_type=urn:ietf:params:oauth:grant-type:device_code`.
   - Parse pure `parse_github_device_poll_response(&Value) -> GitHubPollOutcome` :
     - `access_token` présent → enregistre le jeton via `crate::editing_studio::asset_vault::keyring::save_provider(VaultProvider::Github, ...)` (entrée `gh-token:default`), supprime la session mémoire et retourne `{ ok: true, status: "connected", maskedHint }`.
     - `error == "authorization_pending"` → `{ ok: true, status: "pending", interval }`.
     - `error == "slow_down"` → augmente `interval += 5` en mémoire et retourne `{ ok: true, status: "pending", interval }`.
     - `error == "expired_token"` / `"access_denied"` → supprime la session mémoire et retourne `{ ok: true, status: "expired" | "denied", message }`.

### 2.3 Hugging Face OAuth 2.0 PKCE Loopback (RFC 8252 + RFC 7636)
- Endpoints vérifiés :
  - Authorize : `https://huggingface.co/oauth/authorize` (`response_type=code`, `client_id`, `redirect_uri=http://127.0.0.1:{port}/oauth2/callback`, `scope=openid profile read-repos`, `state`, `code_challenge`, `code_challenge_method=S256`).
  - Token : `POST https://huggingface.co/oauth/token` (`grant_type=authorization_code`, `client_id`, `code`, `redirect_uri`, `code_verifier`).
- Réutilise exactement le mécanisme PKCE S256 + `TcpListener::bind("127.0.0.1:0")` + page HTML de confirmation locale déjà éprouvé dans `google_drive/oauth.rs` (ne pas dupliquer inutilement : rendre `pub(crate)` les helpers PKCE / callback si propre, ou factoriser).
- Sur succès, enregistre `access_token` via `asset_vault::keyring::save_provider(VaultProvider::HuggingFace, ...)` (`hf-token:default`).

### 2.4 YouTube Data API v3 OAuth 2.0 PKCE (`youtube.readonly`)
- Scope exact vérifié : `https://www.googleapis.com/auth/youtube.readonly`.
- Réutilise `drive_config.api_v3_client_id` + `google_drive::oauth::load_client_secret()`.
- Stocke son propre `OAuthTokenSet` JSON dans Windows Keyring (`TrackContentDesktop`, entrée `youtube-oauth:{account_id}`) via `src/creators_radar/keyring_store.rs` (`has_youtube_oauth_token`, `load_youtube_oauth_token`, `save_youtube_oauth_token`, `delete_youtube_oauth_token`).
- Dans `src/creators_radar/youtube.rs` & `store.rs` :
  - Introduire `pub enum YouTubeAuth { ApiKey(String), OAuthBearer(String) }`.
  - Si un jeton OAuth YouTube existe pour le compte actif : rafraîchir si expiré via `google_drive::oauth::refresh_access_token` (puis re-sauvegarder), et envoyer `Authorization: Bearer <token>` (sans paramètre `?key=` dans l'URL).
  - Sinon : comportement actuel avec la clé API v3 (`?key=...`), 100 % rétrocompatible.
  - `creators.api_key.status` reste rétrocompatible (`apiKeyConfigured: true` si clé API OU OAuth configuré, enrichi de `authMode: "oauth" | "api_key" | "none"` et `oauthConfigured: bool`).

---

## Étape 3 — Parité 100 % Agent-First (CLI / RPC / Schéma / SSOT) & UI v2

### 3.1 7 Paires 1:1 CLI ↔ RPC ↔ SSOT (`Domain::Settings`, schéma `connections-hub-request.v1.schema.json`)
1. `connections status` ↔ `connections.status` (`cli.connections.status`, `R::Read`)
2. `connections guide --service <id>` ↔ `connections.guide` (`cli.connections.guide`, `R::Read`, ajouté à `READ_METHODS` dans `workspace_leases/guard.rs`)
3. `connections open-guide --service <id>` ↔ `connections.open_guide` (`cli.connections.open_guide`, `R::Write`)
4. `connections oauth-client-set --provider <github|hf> [--client-id <id>] [--delete]` ↔ `connections.oauth.client_set` (`cli.connections.oauth.client_set`, `R::Write`)
5. `connections oauth-start --provider <google_drive|youtube|github|hf>` ↔ `connections.oauth.start` (`cli.connections.oauth.start`, `R::Write`)
6. `connections oauth-poll --provider <github> --session-id <id>` ↔ `connections.oauth.poll` (`cli.connections.oauth.poll`, `R::Write`)
7. `connections oauth-disconnect --provider <google_drive|youtube|github|hf>` ↔ `connections.oauth.disconnect` (`cli.connections.oauth.disconnect`, `R::Write`)

### 3.2 Interface UI v2 (`SettingsConnectionsTab.svelte` + `ConnectionServiceCard.svelte` + `ConnectionGuidePopover.svelte`)
1. **`SettingsScreen.svelte` :**
   - Ajouter `{ id: 'connections', label: 'Connexions & Clés API', subtitle: 'OAuth navigateur, clés & guides' }` en 2e position de `SECTIONS` avec badge `X/12`.
   - Remplacer la 2e carte KPI Drive (`SYNCHRONISATION`, redondante) par une carte **`CONNEXIONS & CLÉS`** (`X / 12 configurés`, clic → `settingsStore.setTab('connections')`).
   - Dans `SettingsOverviewTab.svelte`, ajouter un accès direct vers `settingsStore.setTab('connections')`.
2. **`SettingsConnectionsTab.svelte` (< 28 Ko) & `ConnectionServiceCard.svelte` (< 18 Ko) — 100 % `tokens.css` Clair & Sombre, 0 couleur en dur :**
   - Barre supérieure : compteur `X / 12 services configurés`, filtre rapide (`Tous` · `OAuth / Navigateur` · `Clés API` · `Connectés`), bouton `Actualiser`.
   - **4 groupes métier en grille 2 colonnes** (`repeat(auto-fit, minmax(340px, 1fr))`).
   - **Cartes en Progressive Disclosure** (compactes par défaut : titre, pastille d'état, valeur masquée `4…4`, badges `usedBy`, note de partage éventuelle sur Gemini/Cloudflare, bouton `?`, et un seul CTA `Configurer` / `Modifier` / `Connecter` ; le formulaire `password` se déplie inline à la demande).
   - **Parcours OAuth honnête :**
     - `google_drive` : import JSON + `Connecter mon compte Google` + lien croisé `Réglages de synchro →` vers `google_drive`.
     - `youtube` : bouton OAuth désactivé avec note inline si le fichier Google Desktop Drive n'est pas encore importé ; repli clé API v3 direct.
     - `github` & `hf` : jeton *Fine-grained* en accès direct (3 clics) + section OAuth 2 étapes explicite (*1. Renseigner Client ID → 2. Connecter dans le navigateur*, bouton OAuth désactivé tant que le `Client ID` manque).
     - GitHub Device Flow actif : encart inline affichant le code `XXXX-XXXX`, bouton **Copier le code** (`Copié ✓`), compte à rebours `mm:ss`, lien **Rouvrir github.com/login/device ↗**, indicateur d'attente et bouton *Annuler*.
     - `google_flow` : bouton **« Ouvrir dans le navigateur intégré »** (`app.openScreen('browser')`).
   - **Confirmation inline en 2 clics** sur `Effacer` / `Déconnecter` (`Effacer` → `Confirmer ?` / `Annuler`) pour éviter toute suppression accidentelle (notamment Backblaze B2).
3. **`ConnectionGuidePopover.svelte` (< 12 Ko) :**
   - Modale légère centrée (`role="dialog"`, `aria-modal="true"`, `Échap`, clic extérieur, retour du focus sur le bouton `?` déclencheur), zéro clipping dans le scroll WebView2.
4. **Liens discrets dans les ateliers :**
   - Dans `StudioCaptionsPanel.svelte`, `StudioVaultPanel.svelte` et `FrameDesignInspectorPanel.svelte`, ajouter un bouton lien discret **« Tout gérer dans Paramètres → »** qui positionne `connectionsHub.setFocusService(...)`, active `settingsStore.setTab('connections')` et ouvre `app.openScreen('settings')`.

---

## Étape 4 — Tests Unitaires Obligatoires (≥ 14 Tests 100 % Hors-Ligne) & Passe Unique de Validation

### 4.1 Tests unitaires dans `src/connections_hub/tests.rs` (0 appel réseau, 0 écriture Keyring)
1. `catalog_lists_all_12_services_with_unique_ids_and_valid_https_guides`
2. `open_guide_lookup_accepts_known_services_and_rejects_unknown_or_urls`
3. `oauth_client_registry_persists_validates_and_deletes_without_secrets`
4. `github_device_code_parser_validates_https_github_uri_and_fields`
5. `github_device_poll_parser_handles_pending_slow_down_expired_denied_and_token`
6. `github_device_session_store_never_exposes_device_code_and_expires_old_sessions`
7. `huggingface_pkce_authorize_url_uses_s256_and_read_repos_scope`
8. `huggingface_token_response_parser_extracts_access_token_and_rejects_errors`
9. `youtube_pkce_authorize_url_requests_youtube_readonly_scope_only`
10. `youtube_auth_prefers_oauth_bearer_header_and_falls_back_to_api_key`
11. `connections_status_payload_masks_all_secrets_and_counts_services`
12. `oauth_disconnect_validator_accepts_only_oauth_providers`
13. `guide_response_contains_ordered_steps_and_zero_cost_note_for_every_service`
14. `creators_radar_youtube_request_builder_supports_bearer_without_query_key`

### 4.2 Validation consolidée (Code-Only First → 1 seule passe de vérification)
Écrire **tout le code et tous les tests d'abord**, puis exécuter une seule passe consolidée :
1. Vérifier les fichiers protégés (`Cargo.toml`, `Cargo.lock`, `src/storage/`, `src/editing_studio/cloud_stt/*`, `docs/native-export-unified/*`, `studio.svelte.ts`, `state.svelte.ts`, `scripts/bridge-watch.ps1`) : **0 modification**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` (`0` erreur) puis `pnpm --dir native/track-content-desktop/resources/ui-v2 build` (code 0).
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` (code 0, `0` warning, `0` `#[allow(dead_code)]`, `0` `Command::new` brut).
4. Tests ciblés hors-ligne sur les bons crates (**> 0 tests sur chaque cible**) :
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --workspace connections_hub` (ou crate exact contenant `connections_hub`)
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --workspace creators_radar`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli agent_registry`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-agent-cli schemas`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands`
5. Smoke tests CLI hors-ligne (profil isolé, réseau bloqué) :
   - `connections status` (retourne les 12 services, `totalCount: 12`, 0 secret brut)
   - `connections guide --service groq` et `connections guide --service github` (retournent étapes numérotées + URL HTTPS officielle)
   - `connections open-guide --service inconnu` (refus propre)
   - `agent search "connections"` (retourne les 7 routes `cli.connections.*`)
   - `agent schema connections-hub-request.v1`
6. Contrôle visuel dans l'application (thèmes Sombre & Clair) de **Paramètres → Connexions & Clés API** + ouverture du guide `?` + vérification qu'aucune barre horizontale ni texte coupé n'apparaît.
7. Rédiger `native/track-content-desktop/docs/free-cloud-architecture/LOT-FREE4-REPORT.md` (tailles exactes en octets, écarts justifiés, résultats des portes, et ce qui reste à tester en ligne avec un vrai navigateur OAuth) et mettre à jour le statut de FREE-4 dans `MASTER-PLAN.md`.
