# Plan Directeur — Architecture Cloud Gratuite 0 € & Sans Carte Bancaire (`FREE-1 → FREE-4`)

Date : 2026-12-25  
Statut global : **TERMINÉ — Lots FREE-1 à FREE-4 VALIDÉS**  
Socle actif : `main @ 15a8ebbc`, UI v2 unique (`tao` + `wry`/WebView2 + Svelte 5), politique **0 € · Zéro IA Locale lourde · Sans Carte Bancaire**, coffre-fort Windows Keyring (`TrackContentDesktop`), garde-fou `BILLING_REQUIRED_BLOCKED`.

---

## 1. Décisions d'Architecture Verrouillées (Audit Décembre 2026 — Cotonou / Bénin)

Toutes les décisions ci-dessous sont calibrées sur les quotas et CGU vérifiés les **24–25 décembre 2026** ainsi que sur la connectivité moyenne mesurée au Bénin (~35,9 Mb/s en réception via les PoP CDN de Lagos/Accra, ~9,7 Mb/s en envoi) :

1. **Frontière physique stricte Cloud vs Local :**
   - **100 % Local (Rust + FFmpeg + WebGL 2 + WebView2) :** timeline, compositeur GPU, proxies, cuisson `LiveScene` et rendu vidéo final MP4.
   - **Cloud 0 € Sans Carte (flux légers en bande passante, lourds en IA ou réutilisables) :** transcription audio (Ogg/Opus 32 kbps ≤ 12 min = 2,75 Mio), synthèse vocale, analyse d'image / détourage / fonds générés et stockage d'actifs réutilisables (`StudioCatalog`) hydratés à la demande dans un cache local LRU SHA-256.
2. **Zéro carte bancaire & Zéro surprise de facturation :**
   - **Exclus par défaut :** Cloudflare R2, Modal Starter, Oracle Cloud, Storj, ElevenLabs Free, Photoroom Free, Vercel Hobby, `remove.bg` (fermé déc. 2026), Supabase Free, Cerebras / Together / SambaNova.
   - **Verrou `BILLING_REQUIRED_BLOCKED` étendu** à tous les connecteurs cloud.
3. **Centralisation UX & Authentification 1-clic (Lot FREE-4) :**
   - Tous les accès externes du logiciel (**12 services** en **4 groupes métier**) sont réunis dans un seul onglet **Paramètres → Connexions & Clés API**, sans dupliquer les entrées Keyring.
   - Les services compatibles **OAuth 2.0** (Google Drive, YouTube Data v3, GitHub Device Flow, Hugging Face PKCE) offrent un flux **« Se connecter dans le navigateur »** (plus session CEF pour Google Flow).
   - Tous les services nécessitant une **clé API** (ou une configuration initiale) disposent d'une icône **`?`** ouvrant un guide interactif étape par étape + bouton direct **« Ouvrir la page officielle ↗ »**.
4. **Zéro modification de `Cargo.toml` / `Cargo.lock` :**
   - Toutes les briques nécessaires (`reqwest`, `sha2`, `keyring`, `base64`, `rusqlite`, `image`, `serde_json`, `url`, `uuid`, `time`) sont déjà dans le workspace.

---

## 2. Feuille de Route des 4 Lots (`FREE-1 → FREE-4`)

| Lot | Nom | Périmètre & Livrables Clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot FREE-1** | **Cascade STT Cloud 0 € (`cloud_stt/`) & Pré-encodage Opus 12 min** | 6 modules `cloud_stt/*`, `auto_captions.rs`, parité CLI/RPC/SSOT (`studio.captions.cloud_config`), `StudioCaptionsPanel.svelte`, 16 tests hors-ligne (`LOT-FREE1-REPORT.md`). | **VALIDÉ & COMMITÉ (`b8b1ecb3`)** |
| **Lot FREE-2** | **Coffre d'Actifs Cloud (`asset_vault/`) & Cache Local LRU SHA-256** | 7 modules `asset_vault/*`, HF Buckets/Datasets + GitHub Releases + Backblaze B2 (SHA-1 pur Rust + WAL-safe), cache LRU 2 Gio + épinglage + `StudioCatalog`, 6 routes CLI/RPC/SSOT + `StudioVaultPanel.svelte`, 15 tests hors-ligne (`LOT-FREE2-REPORT.md`). | **VALIDÉ & COMMITÉ (`6e4814fe`)** |
| **Lot FREE-3** | **Index Edge Cloudflare D1 & Connecteurs Créatifs Optionnels (Poof + Flux)** | Worker D1 `resources/cloud-edge/catalog-worker/*`, `edge_sync.rs` (ETag/304 + `push-manifest`), `creative_cloud.rs` + `creative_quota.rs` (Poof opt-in + Flux-1-schnell avec matelas 3 000 Neurons STT), correctif `is_allowed_ui_media_path` pour `frame_studio` (`LOT-FREE3-REPORT.md`). | **VALIDÉ & COMMITÉ (`1862bda6`)** |
| **Lot FREE-4** | **Centre Unifié « Connexions & Clés API » dans Paramètres, OAuth 2.0 Navigateur & Guides `?` Étape par Étape** | Module `src/connections_hub/{mod,guides,oauth_flows,tests}.rs` agrégeant les **12 services** (4 groupes métier) sans dupliquer le Keyring : OAuth 2.0 navigateur (Google Drive, YouTube `youtube.readonly` branché dans `creators_radar`, GitHub Device Flow RFC 8628, Hugging Face PKCE RFC 7636) + session CEF Google Flow + modale guide `?` centrée (étapes numérotées + ouverture navigateur whitelistée), 7 paires CLI ↔ RPC ↔ SSOT + schéma `connections-hub-request.v1.schema.json`, `SettingsConnectionsTab.svelte` + `ConnectionServiceCard.svelte` + `ConnectionGuidePopover.svelte` + liens contextuels depuis les 3 ateliers (`LOT-FREE4-REPORT.md`). | **VALIDÉ** |

---

## 3. Garde-fous Transversaux Obligatoires (Tous Lots)

1. **Isolation stricte :** ne jamais modifier `Cargo.toml`, `Cargo.lock`, `src/storage/`, `src/editing_studio/cloud_stt/*`, `studio.svelte.ts`, `state.svelte.ts`, `docs/native-export-unified/*` ni `scripts/bridge-watch.ps1`.
2. **Sécurité des secrets :** aucune clé brute, `device_code` ou `access_token` dans SQLite, les logs ou les réponses CLI/RPC ; masquage `4…4` et ouverture navigateur strictement limitée à la liste blanche statique `guides.rs`.
3. **Tests 100 % hors-ligne sur les bons crates :** `cargo test` sans aucun appel réseau, ciblant explicitement chaque crate concerné.
4. **Hygiène & modularité :** `0` fichier Rust `> 200 Ko`, `0` fichier UI v2 `> 45 Ko`, `0` `#[allow(dead_code)]`, `0` `std::process::Command::new` brut, `100 %` variables CSS `tokens.css` (Clair & Sombre), parité stricte CLI ↔ RPC ↔ SSOT.
