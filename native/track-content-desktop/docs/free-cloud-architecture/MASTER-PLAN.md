# Plan Directeur — Architecture Cloud Gratuite 0 € & Sans Carte Bancaire (`FREE-1 → FREE-5`)

Date : 2026-12-25  
Statut global : **TERMINÉ — Lots FREE-1 à FREE-5 VALIDÉS** (FREE-1 `b8b1ecb3`, FREE-2 `6e4814fe`, FREE-3 `1862bda6`, FREE-4 `ef44dc4a`, FREE-5 `LOT-FREE5-REPORT.md`)  
Socle actif : `main @ ef44dc4a` (arbre propre), UI v2 unique (`tao` + `wry`/WebView2 + Svelte 5), politique **0 € · Zéro IA Locale lourde · Sans Carte Bancaire**, coffre-fort Windows Keyring (`TrackContentDesktop`), garde-fou `BILLING_REQUIRED_BLOCKED`.

---

## 1. Décisions d'Architecture Verrouillées (Audit Décembre 2026 — Cotonou / Bénin)

1. **Frontière physique stricte Cloud vs Local :**
   - **100 % Local (Rust + FFmpeg + WebGL 2 + WebView2) :** timeline, compositeur GPU, proxies, cuisson `LiveScene` et rendu vidéo final MP4.
   - **Cloud 0 € Sans Carte (flux légers en bande passante, lourds en IA ou réutilisables) :** transcription audio (Ogg/Opus 32 kbps ≤ 12 min = 2,75 Mio), synthèse vocale, traitement image IA éphémère (détourage commercial, upscale/restauration d'archives, fonds générés) et stockage d'actifs réutilisables (`StudioCatalog`) hydratés à la demande dans un cache local LRU SHA-256.
2. **Zéro carte bancaire & Zéro surprise de facturation :**
   - **Exclus par défaut :** Cloudflare R2, Modal Starter, Oracle Cloud, Storj, ElevenLabs Free, Photoroom Free, Vercel Hobby, `remove.bg` (fermé déc. 2026), Supabase Free, Cerebras / Together / SambaNova, et **Publitio Free** (aucune IA gratuite, 1080p vidéo bloqué, redondant face à 100 Go Hugging Face).
   - **Mode Éphémère Garanti sur Cloudinary & ImageKit (Lot FREE-5) :** les 2 plateformes ne servent **jamais** de stockage permanent ni de moteur vidéo ; chaque frame est téléversée temporairement (`tc_tmp_<uuid>`), transformée par URL IA, téléchargée en PNG local, puis **immédiatement supprimée du cloud** pour maintenir le stockage à ~0 Mo.
   - **Verrou `BILLING_REQUIRED_BLOCKED` étendu** à tous les connecteurs cloud (modèles, hôtes, transformations coûteuses telles que `e-removedotbg` sur ImageKit).
3. **Centralisation UX & Authentification 1-clic (Lots FREE-4 & FREE-5) :**
   - Tous les accès externes du logiciel (**14 services**) sont réunis dans **Paramètres → Connexions & Clés API**, sans dupliquer le Keyring, avec OAuth 2.0 navigateur lorsque disponible et guides interactifs `?` étape par étape.
4. **Zéro modification de `Cargo.toml` / `Cargo.lock` :**
   - Toutes les briques nécessaires (`reqwest`, `sha2`, `keyring`, `base64`, `rusqlite`, `image`, `serde_json`, `url`, `uuid`, `time`) sont déjà dans le workspace.

---

## 2. Feuille de Route des 5 Lots (`FREE-1 → FREE-5`)

| Lot | Nom | Périmètre & Livrables Clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot FREE-1** | **Cascade STT Cloud 0 € (`cloud_stt/`) & Pré-encodage Opus 12 min** | 6 modules `cloud_stt/*`, `auto_captions.rs`, parité CLI/RPC/SSOT (`studio.captions.cloud_config`), `StudioCaptionsPanel.svelte`, 16 tests hors-ligne (`LOT-FREE1-REPORT.md`). | **VALIDÉ & COMMITÉ (`b8b1ecb3`)** |
| **Lot FREE-2** | **Coffre d'Actifs Cloud (`asset_vault/`) & Cache Local LRU SHA-256** | 7 modules `asset_vault/*`, HF Buckets/Datasets + GitHub Releases + Backblaze B2 (SHA-1 pur Rust + WAL-safe), cache LRU 2 Gio + épinglage + `StudioCatalog`, 6 routes CLI/RPC/SSOT + `StudioVaultPanel.svelte`, 15 tests hors-ligne (`LOT-FREE2-REPORT.md`). | **VALIDÉ & COMMITÉ (`6e4814fe`)** |
| **Lot FREE-3** | **Index Edge Cloudflare D1 & Connecteurs Créatifs Optionnels (Poof + Flux)** | Worker D1 `resources/cloud-edge/catalog-worker/*`, `edge_sync.rs` (ETag/304 + `push-manifest`), `creative_cloud.rs` + `creative_quota.rs` (Poof opt-in + Flux-1-schnell avec matelas 3 000 Neurons STT), correctif `is_allowed_ui_media_path` pour `frame_studio` (`LOT-FREE3-REPORT.md`). | **VALIDÉ & COMMITÉ (`1862bda6`)** |
| **Lot FREE-4** | **Centre Unifié « Connexions & Clés API » dans Paramètres, OAuth 2.0 Navigateur & Guides `?`** | Module `src/connections_hub/{mod,guides,oauth_clients,oauth_flows,tests}.rs`, OAuth 2.0 navigateur (Google Drive, YouTube `youtube.readonly`, GitHub Device Flow RFC 8628, Hugging Face PKCE), guides `?` étape par étape (12 services), 7 paires CLI/RPC/SSOT, `SettingsConnectionsTab.svelte` + `ConnectionServiceCard.svelte` + `ConnectionGuidePopover.svelte`, 22 tests hors-ligne (`LOT-FREE4-REPORT.md`). | **VALIDÉ & COMMITÉ (`ef44dc4a`)** |
| **Lot FREE-5** | **Moteurs IA Image Éphémères 0 € : Cloudinary + ImageKit dans `Frame & Design` & Hub Connexions (14 services)** | Nouveau module `src/editing_studio/frame_studio/ephemeral_media.rs` + `ephemeral_media_tests.rs` (upload temporaire → transformation IA → téléchargement PNG → **suppression distante garantie**), cascade détourage commercial 1-clic (**Cloudinary `e_background_removal`** → **ImageKit `e-bgremove`** → Poof → Flow CEF → `native_rust`), nouvelle commande 1:1 **`frame-studio enhance`** ↔ **`studio.frame_studio.enhance`** (**ImageKit `e-upscale` / `e-retouch`** 130/mois → **Cloudinary `e_enhance`** + `e_gen_background_replace`), compteurs glissants 30 j (22/25 crédits) et mensuels (620/650 Extension Units), blocage `e-removedotbg`, ajout **Cloudinary** et **ImageKit** dans **Paramètres → Connexions & Clés API** (12 → 14 services) + boutons 1-clic dans `FrameDesignInspectorPanel.svelte`. | **VALIDÉ** (`LOT-FREE5-REPORT.md`) |

---

## 3. Garde-fous Transversaux Obligatoires (Tous Lots)

1. **Isolation stricte :** ne jamais modifier `Cargo.toml`, `Cargo.lock`, `src/storage/`, `src/editing_studio/cloud_stt/*`, `studio.svelte.ts`, `state.svelte.ts`, `docs/native-export-unified/*` ni `scripts/bridge-watch.ps1`.
2. **Sécurité & Mode Éphémère :** aucune clé brute dans SQLite, les URLs ou les logs (`Authorization: Basic` en en-tête uniquement, `error.without_url()`, masquage `4…4`) ; suppression cloud systématique après chaque traitement Cloudinary / ImageKit.
3. **Tests 100 % hors-ligne sur les bons crates :** `cargo test` sans aucun appel réseau, ciblant explicitement chaque crate concerné.
4. **Hygiène & modularité :** `0` fichier Rust `> 200 Ko`, `0` fichier UI v2 `> 45 Ko`, `0` `#[allow(dead_code)]`, `0` `std::process::Command::new` brut, `100 %` variables CSS `tokens.css` (Clair & Sombre), parité stricte CLI ↔ RPC ↔ SSOT.
