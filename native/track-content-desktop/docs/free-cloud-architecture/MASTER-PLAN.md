# Plan Directeur — Architecture Cloud Gratuite 0 € & Sans Carte Bancaire (`FREE-1 → FREE-3`)

Date : 2026-12-24  
Statut global : **EN COURS — Lot FREE-1 implémenté et validé hors-ligne ([rapport](LOT-FREE1-REPORT.md)) ; premier appel réel aux fournisseurs à faire**  
Socle de départ : `main @ 4639846c`, UI v2 unique (`tao` + `wry`/WebView2 + Svelte 5), politique **0 € · Zéro IA Locale lourde · Sans Carte Bancaire**, coffre-fort Windows Keyring (`TrackContentDesktop`), garde-fou `BILLING_REQUIRED_BLOCKED`.

---

## 1. Décisions d'Architecture Verrouillées (Audit Décembre 2026 — Cotonou / Bénin)

Toutes les décisions ci-dessous sont calibrées sur les quotas et CGU vérifiés le **24 décembre 2026** ainsi que sur la connectivité moyenne mesurée au Bénin (~35,9 Mb/s en réception via les PoP CDN de Lagos/Accra, ~9,7 Mb/s en envoi) :

1. **Frontière physique stricte Cloud vs Local :**
   - **100 % Local (Rust + FFmpeg + WebGL 2 + WebView2) :** timeline, compositeur GPU, proxies, cuisson `LiveScene` et rendu vidéo final MP4. Déporter des rushs vidéo (1,5 Gio+) vers un cloud gratuit est à la fois 4× à 8× plus lent à cause de l'upload (~25 min rien qu'en envoi) et contractuellement interdit sur GitHub Actions / Colab / Kaggle.
   - **Cloud 0 € Sans Carte (flux légers en bande passante, lourds en IA) :** transcription audio (Ogg/Opus 32 kbps ≤ 12 min = 2,75 Mio), synthèse vocale, analyse d'image / détourage et stockage d'actifs réutilisables (`StudioCatalog`) hydratés à la demande dans un cache local LRU.
2. **Zéro carte bancaire & Zéro surprise de facturation :**
   - **Exclus par défaut :** Cloudflare R2 (exige un moyen de paiement), Modal Starter (moyen de paiement requis), Oracle Cloud (vérification carte stricte), Storj (free tier arrêté), ElevenLabs Free & Photoroom Free & Vercel Hobby (usage commercial YouTube interdit), `remove.bg` (fermé le 1er déc. 2026), Supabase Free (pause auto après 7 j), Cerebras / Together / SambaNova (free tiers permanents arrêtés fin 2026).
   - **Verrou `BILLING_REQUIRED_BLOCKED` étendu** à tous les nouveaux connecteurs cloud afin d'interdire tout basculement silencieux vers un modèle ou mode facturé.
3. **Zéro modification de `Cargo.toml` / `Cargo.lock` :**
   - Toutes les briques nécessaires (`reqwest = "=0.12.24"` avec `blocking/json/rustls-tls`, `sha2`, `keyring`, `base64`, `rusqlite`, `serde_json`, `uuid`, `time`) sont déjà dans le workspace. Les requêtes `multipart/form-data` (Groq Whisper) sont construites en pur Rust (`Vec<u8>`) sans activer de feature Cargo supplémentaire.

---

## 2. Pile Cloud Retenue par Pilier (0 €, Sans Carte, Conforme Monétisation YouTube)

| Pilier | Choix Principal | Cascade / Secours Automatique | Capacité Gratuite Vérifiée (24 déc. 2026) | Garde-fou Clé |
| :--- | :--- | :--- | :--- | :--- |
| **STT & Sous-titres** (`auto_captions.rs` + `cloud_stt/`) | **Gemini Transcribe 1** (`gemini-transcribe-1`) | **Groq** (`whisper-large-v3-turbo`) → **Cloudflare Workers AI** (`@cf/openai/whisper-large-v3-turbo`) → `whisper-cli.exe` local | Gemini : 300 RPD, 100K TPM · Groq : 2 h/j (30 min/h post-14 déc.) · CF : 214,5 min/j (10K Neurons/j) | Opus 16 kHz mono 32 kbps en tranches ≤ **12 min** (5 min sur CF) ; `verbatim` + `word` obligatoire (bug silence 60 s) ; profil `private_zdr` court-circuitant Gemini. |
| **Stockage Actifs & Sauvegardes** (`asset_vault.rs` + `StudioCatalog`) | **Hugging Face Private Storage Buckets** *(ou Dataset privé)* | **GitHub Releases** (packs immuables < 2 Gio) + **Backblaze B2** (sauvegardes SQLite) | HF : 100 Go privés · GH Releases : sans plafond total · B2 : 10 Go + API gratuites | Cache local LRU SHA-256 (2 Go par défaut), téléchargement résilient HTTP `Range`, épinglage des actifs du projet actif. |
| **Index Edge & Créatif Optionnel** (`catalog_sync.rs` + `frame_studio/cloud.rs`) | **Cloudflare Workers Free + D1 + KV** · **Google Flow CEF** | **Turso Free** / **Neon Free** · **Poof API** (100 cutouts/mois) · **CF Flux-1-schnell** (~173 img/j) · `native_rust` | Workers : 100K req/j · D1 : 5 Go, 5M lect/j (blocage dur sans surcoût) · Flow : 20 img 1K + 200 upscales 2K/j | Réserve protégée de Neurons CF pour le STT ; vérification commerciale Poof/CF ; verrou `BILLING_REQUIRED_BLOCKED`. |

---

## 3. Feuille de Route des 3 Lots (`FREE-1 → FREE-3`)

| Lot | Nom | Périmètre & Livrables Clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot FREE-1** | **Cascade STT Cloud 0 € (`cloud_stt/`) & Pré-encodage Opus 12 min** | Nouveau sous-module `src/editing_studio/cloud_stt/` (`mod.rs`, `keyring.rs`, `chunker.rs`, `quota.rs`, `providers.rs`, `tests.rs`), pré-encodage FFmpeg Ogg/Opus 16 kHz mono 32 kbps + découpe sur silences ≤ 12 min (5 min CF), connecteurs Gemini Transcribe 1 (`verbatim` + `word` + `custom_vocabulary` + diarisation ≤ 12 min), Groq Whisper Turbo (multipart pur Rust + lecture en-têtes `x-ratelimit-*`), Cloudflare Workers AI Whisper Turbo (compteur Neurons UTC), repli auto vers `whisper-cli.exe`, sélecteur `standard` vs `private_zdr`, parité CLI/RPC/Schéma/SSOT (`studio.captions.cloud_config`) et mise à jour `StudioCaptionsPanel.svelte`. | **IMPLÉMENTÉ, validé hors-ligne (`LOT-FREE1-REPORT.md`)** |
| **Lot FREE-2** | **Coffre d'Actifs Cloud (`asset_vault.rs`) & Cache Local LRU SHA-256** | Module `src/editing_studio/asset_vault/` branché sur `StudioCatalog` : manifeste léger `catalog-index.v1.json`, téléchargeur `reqwest` avec reprise HTTP `Range` et contrôle SHA-256 pour **Hugging Face Private Buckets / Datasets** (`resolve` + `Bearer`), **GitHub Releases** et **Backblaze B2** (sauvegarde chiffrée SQLite), cache local LRU 2 Go avec épinglage projet actif et commandes `editing-studio vault status|prefetch|prune|backup`. | Planifié (après clôture FREE-1) |
| **Lot FREE-3** | **Index Edge Cloudflare D1 & Connecteurs Créatifs Optionnels** | Synchronisation légère de l'index `StudioCatalog` via **Cloudflare Workers Free + D1** (PoP Lagos/Accra), connecteur optionnel **Poof API** (détourage 1-clic) et générateur de textures/fonds **Cloudflare `@cf/black-forest-labs/flux-1-schnell`** dans `frame_studio/cloud.rs` avec matelas Neurons réservé au STT. | Planifié (après clôture FREE-2) |

---

## 4. Garde-fous Transversaux Obligatoires (Tous Lots)

1. **Isolation stricte des chantiers parallèles :** ne jamais modifier les fichiers du chantier `native-export-unified` en cours ni `Cargo.toml`, `Cargo.lock`, `src/storage.rs` ou `scripts/bridge-watch.ps1`.
2. **Sécurité des secrets :** aucune clé brute dans SQLite, les dossiers projet, les réponses RPC/CLI ou les logs ; stockage exclusif dans Windows Keyring (`TrackContentDesktop`) avec masquage `4…4`.
3. **Tests 100 % hors-ligne :** `cargo test` ne doit exécuter **aucun appel réseau** (parsers, sérialiseurs multipart, découpeur, routeur de cascade, compteur de quotas et `BILLING_REQUIRED_BLOCKED` testés en isolation totale).
4. **Hygiène & modularité :** `0` fichier Rust `> 200 Ko` (`204 800` o), `0` fichier UI v2 `> 45 Ko` (`46 080` o), `0` `#[allow(dead_code)]`, `0` `std::process::Command::new` brut (`run_scheduled_media_command` / `background_command` uniquement), `100 %` variables CSS `tokens.css` (Clair & Sombre), `0` exception ajoutée à `ALLOWED_UNMAPPED_RPCS`.
