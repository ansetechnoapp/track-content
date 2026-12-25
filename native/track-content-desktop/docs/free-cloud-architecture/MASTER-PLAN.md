# Plan Directeur — Architecture Cloud Gratuite 0 € & Sans Carte Bancaire (`FREE-1 → FREE-3`)

Date : 2026-12-25  
Statut global : **TERMINÉ — Lots FREE-1 à FREE-3 VALIDÉS**  
Socle actif : `main @ 6e4814fe`, UI v2 unique (`tao` + `wry`/WebView2 + Svelte 5), politique **0 € · Zéro IA Locale lourde · Sans Carte Bancaire**, coffre-fort Windows Keyring (`TrackContentDesktop`), garde-fou `BILLING_REQUIRED_BLOCKED`.

---

## 1. Décisions d'Architecture Verrouillées (Audit Décembre 2026 — Cotonou / Bénin)

Toutes les décisions ci-dessous sont calibrées sur les quotas et CGU vérifiés les **24–25 décembre 2026** ainsi que sur la connectivité moyenne mesurée au Bénin (~35,9 Mb/s en réception via les PoP CDN de Lagos/Accra, ~9,7 Mb/s en envoi) :

1. **Frontière physique stricte Cloud vs Local :**
   - **100 % Local (Rust + FFmpeg + WebGL 2 + WebView2) :** timeline, compositeur GPU, proxies, cuisson `LiveScene` et rendu vidéo final MP4. Déporter des rushs vidéo (1,5 Gio+) vers un cloud gratuit est à la fois 4× à 8× plus lent à cause de l'upload (~25 min rien qu'en envoi) et contractuellement interdit sur GitHub Actions / Colab / Kaggle.
   - **Cloud 0 € Sans Carte (flux légers en bande passante, lourds en IA ou réutilisables) :** transcription audio (Ogg/Opus 32 kbps ≤ 12 min = 2,75 Mio), synthèse vocale, analyse d'image / détourage / fonds générés et stockage d'actifs réutilisables (`StudioCatalog`) hydratés à la demande dans un cache local LRU SHA-256 purgable et re-téléchargeable sur n'importe quel projet.
2. **Zéro carte bancaire & Zéro surprise de facturation :**
   - **Exclus par défaut :** Cloudflare R2 (exige un moyen de paiement), Modal Starter (moyen de paiement requis), Oracle Cloud (vérification carte stricte), Storj (free tier arrêté), ElevenLabs Free & Photoroom Free & Vercel Hobby (usage commercial YouTube interdit), `remove.bg` (fermé le 1er déc. 2026), Supabase Free (pause auto après 7 j), Cerebras / Together / SambaNova (free tiers permanents arrêtés fin 2026).
   - **Verrou `BILLING_REQUIRED_BLOCKED` étendu** à tous les connecteurs cloud (STT, Coffre d'Actifs, Index Edge & Créatif) afin d'interdire tout basculement silencieux vers un modèle, un hôte S3/R2 payant ou un mode facturé.
3. **Zéro modification de `Cargo.toml` / `Cargo.lock` :**
   - Toutes les briques nécessaires (`reqwest = "=0.12.24"` avec `blocking/json/rustls-tls`, `sha2`, `keyring`, `base64`, `rusqlite` avec `backup`, `image`, `serde_json`, `url`, `uuid`, `time`) sont déjà dans le workspace. Les requêtes `multipart/form-data` (Groq, Poof) et le calcul RFC 3174 SHA-1 (Backblaze B2) sont implémentés en pur Rust sans nouvelle crate.

---

## 2. Pile Cloud Retenue par Pilier (0 €, Sans Carte, Conforme Monétisation YouTube)

| Pilier | Choix Principal | Cascade / Secours Automatique | Capacité Gratuite Vérifiée (25 déc. 2026) | Garde-fou Clé |
| :--- | :--- | :--- | :--- | :--- |
| **STT & Sous-titres** (`auto_captions.rs` + `cloud_stt/`) | **Gemini Transcribe 1** (`gemini-transcribe-1`) | **Groq** (`whisper-large-v3-turbo`) → **Cloudflare Workers AI** (`@cf/openai/whisper-large-v3-turbo`) → `whisper-cli.exe` local | Gemini : 300 RPD, 100K TPM · Groq : 2 h/j (30 min/h post-14 déc.) · CF : 214,5 min/j (46,63 Neurons/min) | Opus 16 kHz mono 32 kbps en tranches ≤ **12 min** (5 min sur CF), `-ss` après `-i` ; `verbatim` + `word` obligatoire ; profil `private_zdr`. |
| **Stockage Actifs & Sauvegardes** (`asset_vault/` + `StudioCatalog`) | **Hugging Face Private Storage Buckets** *(ou Dataset privé)* | **GitHub Releases** (packs immuables < 2 Gio) + **Backblaze B2** (sauvegardes SQLite WAL-safe) | HF : 100 Go privés · GH Releases : sans plafond total (< 2 Gio/fichier) · B2 : 10 Go + API Class A/B/C gratuites | Cache local LRU SHA-256 (2 Gio par défaut, réglable), téléchargement résilient HTTP `Range`, épinglage des actifs, liste blanche d'hôtes gratuits. |
| **Index Edge & Créatif Optionnel** (`asset_vault/edge_sync.rs` + `frame_studio/creative_cloud.rs`) | **Cloudflare Workers Free + D1** (PoP Lagos/Accra) · **Google Flow CEF** | **Poof API** (opt-in, 100 cutouts/mois) · **CF `@cf/black-forest-labs/flux-1-schnell`** (~121 img 1024²/j hors matelas STT) · `native_rust` | Workers : 100K req/j · D1 : 5 Go, 5M lect/j (blocage dur sans surcoût) · Flow : 20 img 1K + 200 upscales 2K/j | Matelas prioritaire **3 000 Neurons/j** réservé au STT audio ; vérification commerciale Poof/CF ; verrou `BILLING_REQUIRED_BLOCKED`. |

---

## 3. Feuille de Route des 3 Lots (`FREE-1 → FREE-3`)

| Lot | Nom | Périmètre & Livrables Clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot FREE-1** | **Cascade STT Cloud 0 € (`cloud_stt/`) & Pré-encodage Opus 12 min** | 6 modules `src/editing_studio/cloud_stt/{mod,keyring,quota,chunker,providers,tests}.rs`, raccordement rétrocompatible `auto_captions.rs`, parité CLI/RPC/Schéma/SSOT (`studio.captions.cloud_config`), `StudioCaptionsPanel.svelte` (100 % `tokens.css`), 16 tests hors-ligne + 149 tests ciblés verts, 0 warning Clippy (`LOT-FREE1-REPORT.md`). | **VALIDÉ & COMMITÉ (`b8b1ecb3`)** *(1er test réel API à faire avec clés actives)* |
| **Lot FREE-2** | **Coffre d'Actifs Cloud (`asset_vault/`) & Cache Local LRU SHA-256** | 7 modules `src/editing_studio/asset_vault/{mod,keyring,manifest,cache,downloader,b2_backup,tests}.rs`, manifeste léger `catalog-index.v1.json`, téléchargeur résilient HTTP `Range` + SHA-256 (HF Buckets/Datasets, GitHub Releases), sauvegarde SQLite WAL-safe Backblaze B2 (API v3 + SHA-1 pur Rust + `--dry-run`), cache local LRU 2 Gio avec épinglage projet & réhydratation `StudioCatalog`, 6 routes CLI/RPC/SSOT + `StudioVaultPanel.svelte`, 15 tests `asset_vault` + 163 tests ciblés verts + 3 vrais téléchargements publics (`LOT-FREE2-REPORT.md`). | **VALIDÉ & COMMITÉ (`6e4814fe`)** *(accès privés HF/GH et envoi B2 à tester avec de vraies clés)* |
| **Lot FREE-3** | **Index Edge Cloudflare Workers + D1 & Connecteurs Créatifs Optionnels (Poof + CF Flux-1-schnell)** | Template Worker Edge déployable `resources/cloud-edge/catalog-worker/{schema.sql,worker.js,wrangler.toml.example,README.md}`, synchronisation ETag/304 & push manifeste (`asset_vault/edge_sync.rs`, `vault push-manifest`), connecteurs créatifs optionnels dans `frame_studio/creative_cloud.rs` (**Poof API** détourage 1-clic opt-in 100/mois + **Cloudflare `@cf/black-forest-labs/flux-1-schnell`** avec matelas **3 000 Neurons/j** protégé pour le STT), alignement `read_gemini_api_key` sur `active_account_id()`, 3 nouvelles paires CLI ↔ RPC ↔ SSOT + 2 schémas JSON v1 + UI v2 dans `StudioVaultPanel.svelte` et `FrameDesignInspectorPanel.svelte`. | **VALIDÉ (`LOT-FREE3-REPORT.md`)** |

---

## 4. Garde-fous Transversaux Obligatoires (Tous Lots)

1. **Isolation stricte :** ne jamais modifier `Cargo.toml`, `Cargo.lock`, `src/storage/`, `src/editing_studio/cloud_stt/*`, `studio.svelte.ts`, `state.svelte.ts`, `docs/native-export-unified/*` ni `scripts/bridge-watch.ps1`.
2. **Sécurité des secrets :** aucune clé brute dans SQLite, les dossiers projet, les réponses RPC/CLI ou les logs ; stockage exclusif dans Windows Keyring (`TrackContentDesktop`) avec masquage `4…4`.
3. **Tests 100 % hors-ligne sur les bons crates :** `cargo test` ne doit exécuter **aucun appel réseau** et doit cibler explicitement `tc-studio`, `tc-agent-cli`, le binaire `track-content-desktop` et `--test no_unprotected_commands`.
4. **Hygiène & modularité :** `0` fichier Rust `> 200 Ko` (`204 800` o), `0` fichier UI v2 `> 45 Ko` (`46 080` o), `0` `#[allow(dead_code)]`, `0` `std::process::Command::new` brut, `100 %` variables CSS `tokens.css` (Clair & Sombre), parité stricte CLI ↔ RPC ↔ SSOT.
