# Spécification d'implémentation — Lot V1 : Voice Studio Natif 0 € (Gemini 3.8 TTS Free Tier + Edge TTS + Voice Lab Design/Remix)

> **Destinataire :** Agent d'implémentation local.  
> **Objectif :** Rendre immédiatement opérationnels **Google Gemini 3.8 TTS (Free Tier AI Studio — 0 €)** et **Edge TTS (local gratuit illimité)** directement dans `Studio → Audio → Voix`, en CLI et dans le registre SSOT `agent_registry`, avec contrôle complet du jeu d'acteur humain, Voice Design/Remix, bibliothèque étendue 2 000+ voix, orchestrateur anti-429 Quota-Safe et post-traitement broadcast `-14.0 LUFS`.  
> **Contrainte budgétaire :** **0 € / 0 $** (Free Tier AI Studio + Edge TTS local uniquement ; aucun endpoint facturé ; Voice Replication reporté en V2).

---

## 0. Garde-fous & Inventaire Exact des Fichiers

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml` *(0 nouvelle crate — tout est déjà présent : `reqwest` blocking+json+rustls, `keyring`, `rusqlite`, `base64`, `sha2`, `uuid`, `serde_json`, `jsonschema`)*
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs` *(198,7 Ko — 0 octet ajouté : toutes les tables SQLite sont auto-initialisées dans `voice_studio/store.rs`)*
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` *(43,9 Ko)*
- `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts` *(32,1 Ko — laisser intact ou < 33 Ko en déportant tout dans `voiceStudio.svelte.ts`)*
- `scripts/bridge-watch.ps1`

### Plafonds de modularité obligatoires
- **0 fichier Rust > 200 Ko** (visée < 28 Ko par nouveau fichier).
- **0 fichier UI v2 > 45 Ko** (visée < 24 Ko par nouveau composant/store).
- **0 `#[allow(dead_code)]` ajouté.**
- **100 % variables `tokens.css`** (thèmes Clair & Sombre supportés, aucune couleur hex codée en dur dans les nouveaux styles).

### Nouveaux fichiers à créer
1. `native/track-content-desktop/src/editing_studio/voice_studio/mod.rs` *(DTOs publics, 30 voix studio Gemini 3.8, presets de style, découpage macro-blocs intelligent, détection de balises `<...>` et `/IPA/`, helpers d'estimation quota — < 18 Ko)*
2. `native/track-content-desktop/src/editing_studio/voice_studio/keyring_store.rs` *(clé Gemini AI Studio par `account_id` dans Windows Keyring `TrackContentDesktop` / `gemini-api-key:{account_id}` + fallback lecture seule `GEMINI_API_KEY` env var — jamais dans SQLite ni dans les logs — < 7 Ko)*
3. `native/track-content-desktop/src/editing_studio/voice_studio/store.rs` *(tables SQLite auto-initialisées : `voice_studio_profiles` pour les voix personnalisées/chaîne, `voice_studio_library_cache` cache 24h des 2 000+ voix, `voice_studio_sessions` suivi/reprise par bloc + compteur quotidien RPD Free Tier — < 22 Ko)*
4. `native/track-content-desktop/src/editing_studio/voice_studio/gemini_client.rs` *(client HTTP `reqwest::blocking` vers `https://generativelanguage.googleapis.com/v1beta` : `generateContent` audio Solo/Duo/Multi-parts pour `gemini-3.8-flash-tts` et `gemini-3.8-flash-lite-tts`, `GET /v1beta/voices`, `POST /v1beta/voices` Design & Remix, `DELETE /v1beta/voices/{id}`, garde anti-facturation, gestion HTTP 429 avec `retry_after` — < 24 Ko)*
5. `native/track-content-desktop/src/editing_studio/voice_studio/edge_runner.rs` *(exécuteur Edge TTS local gratuit via `edge-tts` CLI / Python en respectant strictement `tts_catalog.rs` et `is_forbidden_voice`, support Solo/Duo, rate/pitch/profils — < 14 Ko)*
6. `native/track-content-desktop/src/editing_studio/voice_studio/pipeline.rs` *(orchestrateur unifié Audition / Narration complète / Régénération segment : macro-blocs Quota-Safe, pacing entre appels Gemini, reprise de session par bloc, assemblage WAV 48 kHz via `ffmpeg`, nettoyage silences `> 400 ms` optionnel, normalisation EBU R128 2 passes `-14.0 LUFS / <= -1.5 dBTP` optionnelle, import officiel dans la composition en `VoiceoverCandidateStatus::Candidate` — < 26 Ko)*
7. `native/track-content-desktop/src/editing_studio/voice_studio/tests.rs` *(>= 14 tests unitaires hors-ligne : découpage macro-blocs sans couper les phrases ni les balises `<...>`/`/IPA/`, blocage voix interdites Edge, sérialisation JSON Gemini 3.8 Solo/Duo/Multi-parts, garde anti-facturation, persistance profils & reprise session SQLite, validation schémas JSON v1 — < 18 Ko)*
8. `native/track-content-desktop/src/ui_bridge/studio_voice.rs` *(10 handlers JSON-RPC `studio.audio.voice.*` + suivi asynchrone de génération en thread dédié avec push WebSocket `studio.audio.voice.progress` / `studio.audio.voice.completed` — < 24 Ko)*
9. `native/track-content-desktop/src/agent_cli/editing_studio/voice_ops.rs` *(10 sous-commandes CLI `editing-studio audio voice ...` avec validation stricte des schémas v1 et `cli_notify` — < 16 Ko)*
10. `native/track-content-desktop/src/agent_registry/catalog_cli_voice.rs` *(enregistrement SSOT des 10 commandes `cli.editing_studio.audio.voice.*` mappées 1:1 sur `studio.audio.voice.*` — < 12 Ko)*
11. `native/track-content-desktop/schemas/voice-studio-generate-request.v1.schema.json` *(Draft 2020-12 strict : audition, narration complète ou régénération de segment, provider `gemini` ou `edge_tts`)*
12. `native/track-content-desktop/schemas/voice-studio-design-request.v1.schema.json` *(Draft 2020-12 strict : Voice Design `prompted` et Voice Remix `remixed`)*
13. `native/track-content-desktop/resources/ui-v2/src/lib/voiceStudio.svelte.ts` *(store Svelte 5 dédié : statut moteurs, clé Keyring, catalogue 30 studio + 2 000+ bibliothèque + voix sauvegardées, Voice Design/Remix, génération + progression WS + reprise bloc par bloc, insertion prise candidate — < 18 Ko)*
14. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/VoiceLabModal.svelte` *(modale/tiroir Studio Voix : configuration clé AI Studio gratuite 0 €, explorateur 2 000+ voix avec filtres langue/genre/recherche + aperçu audio, créateur Voice Design & Voice Remix avec écoute immédiate + enregistrement dans la chaîne, et encart V2 Clonage verrouillé — < 24 Ko)*

### Fichiers existants à modifier (modifications chirurgicales)
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(déclarer `pub mod voice_studio;`)*
2. `native/track-content-desktop/src/ui_bridge/mod.rs` *(déclarer `pub mod studio_voice;`)*
3. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router `m if m.starts_with("studio.audio.voice.")` vers `studio_voice::dispatch`)*
4. `native/track-content-desktop/src/ui_bridge/studio_audio.rs` *(remplacer le bloc statique `"voice": { "available": false, ... }` dans `audio_state_json` par `crate::editing_studio::voice_studio::status_summary_json()`)*
5. `native/track-content-desktop/src/agent_cli/editing_studio/audio_ops.rs` *(ajouter `pub mod voice_ops;` et router `["voice", rest @ ..]` vers `voice_ops::handle_voice_cli(rest)`)*
6. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `voice-studio-generate-request.v1.schema.json` et `voice-studio-design-request.v1.schema.json`)*
7. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_voice;` et l'ajouter à `registry()`)*
8. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter les nouveaux fichiers dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*
9. `native/track-content-desktop/resources/ui-v2/src/lib/audioTypes.ts` *(enrichir `AudioStatePayload['voice']` avec `edgeAvailable`, `geminiKeyConfigured`, `geminiKeySource`, `dailyGeminiRequests`, `activeChannelVoiceId`)*
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioVoiceGeneratorTab.svelte` *(débloquer les 2 moteurs, brancher `voiceStudio.svelte.ts`, sélecteur de voix + préréglages de style + puces `<breath>`/`<short pause>`/`<long pause>`/`<sigh>`/`<laugh>`/`/IPA/`, import 1-clic du script de l'onglet Texte, barre de progression par bloc + reprise, boutons Générer / Insérer prise candidate / Ouvrir Studio Voix — < 22 Ko)*
11. `native/track-content-desktop/resources/editing-studio/audio-skills/gemini_tts_voice.md` et `gemini_tts_voice.json` *(documenter le moteur natif UI v2 + CLI `editing-studio audio voice`, les modèles `gemini-3.8-flash-tts` / `gemini-3.8-flash-lite-tts` et le mode Quota-Safe 0 €)*

### Fichier de retour obligatoire
- `native/track-content-desktop/docs/voice-studio-evolution/LOT-V1-REPORT.md`

---

## 1. Étape 1 — Socle Rust `src/editing_studio/voice_studio/`

### 1.1 Clé API Gemini sécurisée (`keyring_store.rs`)
- Calquer exactement `src/creators_radar/keyring_store.rs` :
  - Service : `"TrackContentDesktop"`
  - Clé par compte actif : `format!("gemini-api-key:{account_id}")` (récupérer `account_id` via `WorkspaceHubStore::open()?.bootstrap_summary()?.active_account.account_id`, fallback `"acc_default"`).
  - Validation : ASCII, sans espace, longueur `20..=128`.
  - **Résolution prioritaire en lecture (`resolve_gemini_api_key`) :**
    1. Windows Keyring pour le compte actif (`source = "keyring"`),
    2. Variable d'environnement du processus `GEMINI_API_KEY` (`source = "env_process"`),
    3. Variable utilisateur Windows `HKCU\Environment\GEMINI_API_KEY` si absente du processus (`source = "env_user"`).
  - **Règle absolue :** ne jamais retourner la valeur brute de la clé en RPC/CLI/logs ; exposer uniquement `{ configured: bool, source: "keyring" | "env_process" | "env_user" | "none", maskedHint: "AIza…XXXX" }`.

### 1.2 Modèle Gemini 3.8 & Catalogue (`mod.rs` + `gemini_client.rs`)
- **Modèles autorisés (liste fermée) :**
  - `gemini-3.8-flash-tts` (défaut narration & expressivité)
  - `gemini-3.8-flash-lite-tts` (auditions rapides, essais, économie de quota gratuit)
  - Refuser explicitement tout ancien modèle retiré (`gemini-2.5-*`, `gemini-3.1-*`) avec un message guidant vers `gemini-3.8-flash-tts`.
- **URL de base stricte :** `https://generativelanguage.googleapis.com/v1beta` (header `x-goog-api-key`). **Interdiction absolue** d'appeler `texttospeech.googleapis.com`.
- **Synthèse `POST /v1beta/models/{model}:generateContent` :**
  - Payload conforme Gemini 3.8 :
    - `generationConfig.responseModalities: ["AUDIO"]`
    - `generationConfig.speechConfig`:
      - Mode **Solo** : `voiceConfig: { prebuiltVoiceConfig: { voiceName } }` (ou `voiceId` si voix conçue/remixée `voice_...` ou de la bibliothèque étendue).
      - Mode **Duo** : `multiSpeakerVoiceConfig: { speakerVoiceConfigs: [{ speaker, voiceConfig }, ...] }`.
    - `contents`: un ou plusieurs `parts` permettant le **changement de style au fil de la scène** :
      - Chaque bloc peut spécifier `text` (lu mot à mot, avec balises `<breath>`, `<short pause>`, `<long pause>`, `<sigh>`, `<laugh>`, `<cough>`, `/IPA/`) et un `style` court en anglais transmis dans `speechMetadata.style` (jamais concaténé dans le texte parlé).
  - Décodage robuste de la réponse : extraire `candidates[0].content.parts[].inlineData` (`data` base64 + `mimeType`) ; si `audio/L16;codec=pcm;rate=24000`, encapsuler en WAV PCM 16-bit 24 kHz mono valide (`RIFF/WAVE` pur Rust, zéro appel externe requis pour l'en-tête) ; si `audio/wav`, vérifier l'en-tête `RIFF/WAVE`.
  - **Détection stricte d'erreur quota / facturation :**
    - HTTP `429` ou `RESOURCE_EXHAUSTED` → retourner `VoiceError::RateLimited { retry_after_ms, message }` pour déclencher backoff puis sauvegarde de session reprenable.
    - Message contenant `billing` / `paid tier` / `credit card` / `Voice Replication` → retourner `VoiceError::BillingRequiredBlocked` (arrêt immédiat, 0 contournement).
- **Catalogue 30 voix studio + Bibliothèque étendue (`GET /v1beta/voices`) :**
  - Embarquer en constante statique les 30 voix studio (`Kore`, `Leda`, `Zephyr`, `Aoede`, `Achernar`, `Callirrhoe`, `Despina`, `Erinome`, `Laomedeia`, `Pulcherrima`, `Schedar`, `Sulafat`, `Vindemiatrix`, `Puck`, `Charon`, `Fenrir`, `Algieba`, `Alnilam`, `Enceladus`, `Iapetus`, `Orus`, `Rasalgethi`, `Sadachbia`, `Sadaltager`, `Umbriel`, `Zubenelgenubi`, `Achird`, `Algenib`, `Autonoe`, `Gacrux`) avec genre, profil tonal recommandé et tag par défaut (`Kore` F / `Charon` ou `Puck` M).
  - Exposer `fetch_extended_voice_library(force_refresh: bool)` interrogeant `GET /v1beta/voices` avec cache SQLite 24h (`voice_studio_library_cache`) afin d'explorer/filtrer les 2 000+ voix sans consommer de requêtes à chaque ouverture.
- **Voice Design & Voice Remix (`POST /v1beta/voices`) — 100 % gratuit sur Free Tier :**
  - **Design :** `{ type: "prompted", prompt, sampleText, store: true }` → renvoie `{ voiceId, sampleAudioBase64 }` ; sauver le sample WAV dans le cache local pour écoute instantanée et enregistrer le profil dans `voice_studio_profiles` (avec nom personnalisé, notes de style, et option *Définir comme voix par défaut de la niche active*).
  - **Remix :** `{ type: "remixed", baseVoice, prompt, sampleText, store: true }` → même flux d'écoute immédiate et sauvegarde.
  - **Suppression :** `DELETE /v1beta/voices/{voice_id}` + suppression dans `voice_studio_profiles`.
  - **Clonage (`replicated`) :** volontairement non appelé en V1 ; si invoqué, retourner `code: "FEATURE_DEFERRED_TIER1"` avec message clair (*« Le clonage vocal requiert un compte API Gemini Tier 1 Payant (prévu en Lot V2). Utilise Voice Design / Remix gratuitement en V1. »*).

### 1.3 Moteur Edge TTS local (`edge_runner.rs`)
- Détecter automatiquement la disponibilité locale de `edge-tts` (`edge-tts --version` ou `python -m edge_tts --version`, résultat mis en cache en mémoire avec refresh possible).
- Résoudre les voix exclusivement via `crate::editing_studio::tts_catalog` et **rejeter toute voix où `is_forbidden_voice` est vrai** (`Henri`, `Éloïse`, `Fabrice`, `Gérard`).
- Profils intégrés :
  - `standard` (`rate: 0%`, `pitch: 0Hz`)
  - `narratif` (`rate: -4%`, `pitch: -1Hz` — profil documentaire validé sur EP01 ASML)
  - `dynamique` (`rate: +6%`, `pitch: +1Hz`)
  - Surcharge libre du curseur `rate` (`-30..=+30`).
- Support **Solo** et **Duo** (découpage par lignes `Locuteur 1:` / `Locuteur 2:` + concaténation propre `ffmpeg` avec `250 ms` d'inter-tour).
- Convertir la sortie MP3 d'Edge TTS vers WAV 48 kHz mono pour uniformité totale avec le pipeline broadcast Studio.

### 1.4 Orchestrateur Quota-Safe, Reprise & Post-traitement (`pipeline.rs` + `store.rs`)
- **Tables SQLite auto-initialisées dans `store.rs` (`Database::open()?`, 0 octet dans `storage.rs`) :**
  1. `voice_studio_profiles (profile_id TEXT PK, account_id TEXT, channel_id TEXT, provider TEXT, voice_id TEXT, display_name TEXT, mode TEXT, base_voice TEXT, design_prompt TEXT, default_style TEXT, sample_path TEXT, is_channel_default INTEGER, created_at_ms INTEGER, updated_at_ms INTEGER)`
  2. `voice_studio_library_cache (cache_key TEXT PK, payload_json TEXT, fetched_at_ms INTEGER)`
  3. `voice_studio_sessions (session_id TEXT PK, project_id TEXT, composition_id TEXT, provider TEXT, model TEXT, voice_id TEXT, style TEXT, status TEXT, total_chunks INTEGER, completed_chunks INTEGER, chunks_json TEXT, output_wav_path TEXT, last_error TEXT, created_at_ms INTEGER, updated_at_ms INTEGER)`
  4. `voice_studio_quota_log (day_utc TEXT, provider TEXT, model TEXT, request_count INTEGER, char_count INTEGER, PRIMARY KEY(day_utc, provider, model))`
- **Découpage macro-blocs intelligent (`split_into_quota_safe_chunks`) :**
  - Par défaut pour Gemini : cible `1 800` caractères par bloc (min `400`, max `3 200`), coupure prioritaire sur double saut de ligne (actes/paragraphes), puis fin de phrase (`.`, `?`, `!`), sans jamais couper au milieu d'une balise `<...>` ou d'une transcription `/IPA/`.
  - Nettoyage automatique pré-TTS configurable : retrait des `# titres`, `**gras**`, `---`, remplacement optionnel de `[pause]` par `<short pause>` (Gemini) ou paragraphe vide (Edge).
- **Exécution résiliente par session :**
  - Sauvegarde chaque bloc WAV réussi dans `%USERPROFILE%\.track-content\TrackContent\Desktop\voice-studio-work\{session_id}\chunk_{idx:03}.wav`.
  - Entre deux blocs Gemini : pause `pacing_ms` (défaut `4 500 ms` en Free Tier).
  - Si HTTP 429 : 2 retries avec backoff (`10 s`, `25 s`), puis passage de la session en `paused_quota` avec tous les blocs déjà générés intacts ; un clic **Reprendre** (ou CLI `resume`) ne synthétise que les blocs manquants !
  - **Concaténation + Mastering broadcast optionnel (`broadcast_master: bool`, défaut `true` en Narration complète) :**
    - Concaténation `ffmpeg` avec respiration calibrée (`320 ms` entre blocs) en WAV PCM 48 kHz mono.
    - Si `trim_silences_ms > 0` (défaut `400 ms`) : réduction des silences `> 400 ms` à `~300 ms` (préservation des respirations naturelles).
    - Si `normalize_lufs` activé (défaut `-14.0 LUFS`, `TP <= -1.5 dBTP`, `LRA <= 11`) : `highpass=f=75`, compression légère, `loudnorm` 2 passes + mesure finale (`measuredLufs`, `truePeakDb`, `durationSec`).
- **Insertion en prise candidate (JAMAIS silencieuse) :**
  - Action dédiée `insert_candidate_clip(project_id, composition_id, session_id, start_us)` :
    - Copie le WAV final dans le dossier contrôlé `assets/{uuid}.wav` de la composition (via le même pipeline d'import officiel que `import_composition_asset`, calcul SHA-256 + durée réelle `ffprobe` + waveform).
    - Crée un `AudioClip` sur la piste `voiceover` muni de `VoiceoverGenerationMetadata { status: Candidate, provider, source_text, voice, language, take, generation_id: session_id, settings }`.
    - L'utilisateur écoute ensuite le clip sur la timeline et clique **Valider la prise** ou **Rejeter** dans `AudioInspector` (`studio.audio.candidate_action`).
- **Régénération chirurgicale d'un segment (`regenerate_segment`) :**
  - Pour l'étape **3 Timeline** : régénère uniquement le texte d'un clip voix sélectionné (ou d'un passage du script) avec la même voix/style (ou un style corrigé / phonétique `/IPA/`), et l'importe en nouvelle prise candidate alignée sur le `start_us` du clip cible pour comparaison A/B avant validation.

---

## 2. Étape 2 — Pont RPC (`studio_voice.rs`), CLI (`voice_ops.rs`) & SSOT (`catalog_cli_voice.rs`)

### 2.1 Les 10 routes RPC 1:1 (`studio.audio.voice.*`) & CLI (`editing-studio audio voice ...`)

| # | Route JSON-RPC (`studio_voice.rs`) | Commande CLI (`voice_ops.rs`) | Rôle |
| :---: | :--- | :--- | :--- |
| 1 | `studio.audio.voice.status` | `editing-studio audio voice status` | État live : Edge dispo, clé Gemini configurée + source, compteur RPD du jour, voix par défaut de la niche, sessions récentes |
| 2 | `studio.audio.voice.api_key.save` | `editing-studio audio voice api-key-save --key <KEY>` *(ou `--from-env`)* | Enregistre la clé AI Studio gratuite dans Windows Keyring (compte actif, bloqué si compte verrouillé) |
| 3 | `studio.audio.voice.api_key.delete` | `editing-studio audio voice api-key-delete` | Supprime la clé Gemini du Keyring du compte actif |
| 4 | `studio.audio.voice.catalog` | `editing-studio audio voice catalog [--provider all\|gemini\|edge_tts] [--refresh]` | Retourne les voix Edge autorisées, les 30 voix studio Gemini, les profils personnalisés de la chaîne et la bibliothèque étendue en cache |
| 5 | `studio.audio.voice.design` | `editing-studio audio voice design <request.json>` | Crée (`prompted`) ou remixe (`remixed`) une voix Gemini 3.8 gratuite via `/v1beta/voices`, sauve le WAV d'aperçu et le profil local |
| 6 | `studio.audio.voice.profile.set_default` | `editing-studio audio voice set-default <profile-id>` | Définit une voix (studio, bibliothèque ou conçue) comme voix signature de la chaîne active |
| 7 | `studio.audio.voice.profile.delete` | `editing-studio audio voice profile-delete <profile-id>` | Supprime un profil local (et optionnellement la voix distante `voice_...`) |
| 8 | `studio.audio.voice.generate` | `editing-studio audio voice generate <request.json> [--dry-run]` | Lance une génération (Audition / Narration complète / Segment) en tâche de fond (RPC) ou synchrone (CLI) avec suivi WS `studio.audio.voice.progress` |
| 9 | `studio.audio.voice.session.resume` | `editing-studio audio voice resume <session-id>` | Reprend une session `paused_quota` / `failed` uniquement sur les blocs non encore générés |
| 10 | `studio.audio.voice.insert_candidate` | `editing-studio audio voice insert-candidate <request.json>` | Importe le WAV finalisé d'une session dans la composition active en **prise candidate** (`À VALIDER`) et émet `composition.changed` |

- **Garde-fou CLI agents :** `editing-studio audio voice generate` pour `provider: "gemini"` exige `user_authorization: "demande-explicite" | "permission-explicite"` dans le JSON (règle de confidentialité Free Tier préservée). Les appels initiés par clic humain dans UI v2 passent `user_authorization: "demande-explicite"` côté serveur.
- **Mise à jour `studio_audio.rs` :** dans `audio_state_json`, remplacer le stub `"voice": { "available": false, ... }` par l'état réel calculé (`available: edge_available || gemini_configured`, `edgeAvailable`, `geminiConfigured`, `geminiKeySource`, `dailyGeminiRequests`, `notice` clair).

---

## 3. Étape 3 — Interface UI v2 (`voiceStudio.svelte.ts`, `AudioVoiceGeneratorTab.svelte`, `VoiceLabModal.svelte`)

### 3.1 `AudioVoiceGeneratorTab.svelte` (< 22 Ko, 100 % `tokens.css`)
Débloque l'écran existant sans casser son ergonomie familière :
1. **Sélecteur de moteur réel en haut :**
   - `Edge TTS · Gratuit illimité` (point vert si `edge-tts` détecté)
   - `Google Gemini 3.8 · Gratuit AI Studio` (point vert si clé configurée, sinon lien direct `Configurer clé gratuite (0 €)` ouvrant `VoiceLabModal`)
   - Badge discret du compteur quotidien Free Tier (`X req aujourd'hui · 0 €`) et sélecteur de modèle Gemini (`Flash 3.8` / `Flash-Lite 3.8`).
2. **Les 3 étapes réellement actives :**
   - **1 · Tester la voix :** extrait `<= 1 500` car., lecteur audio inline instantané dès génération terminée (sans polluer la timeline).
   - **2 · Narration complète :** bouton **Charger le script de l'onglet Texte** (1 clic), aperçu du découpage Quota-Safe (`N blocs · ~N req Gemini`), cases à cocher **Nettoyer silences <= 400 ms** et **Master -14 LUFS**, barre de progression par bloc (`Bloc 2 / 5`) avec bouton **Reprendre** si pause quota 429.
   - **3 · Timeline :** affiche le clip voix sélectionné (ou le passage actif) pour **Régénérer uniquement ce segment** (ex. corriger un mot en `/IPA/` ou ajuster le ton) + bouton **Insérer la prise candidate** sur la piste `Voix`.
3. **Sélecteur de voix + Boîte à outils d'expressivité humaine (mode Gemini) :**
   - Menu déroulant groupé : *Voix de la chaîne*, *Mes voix conçues*, *30 Voix Studio*, plus bouton **Studio Voix (2 000+ & Créer)** ouvrant `VoiceLabModal.svelte`.
   - En mode **Duo**, deuxième sélecteur `Locuteur 2` + rappel syntaxe `Locuteur 1:` / `Locuteur 2:`.
   - Champ **Consigne de jeu (`style`, en anglais)** + puces préréglées 1-clic : `Documentary calm`, `Warm storyteller`, `Tense whisper`, `Investigative serious`, `Energetic hook`.
   - Barre de puces d'insertion au curseur dans le `<textarea>` : `<short pause>`, `<long pause>`, `<breath>`, `<sigh>`, `<laugh>`, `/IPA/`.
4. **En mode Edge TTS :**
   - Voix filtrées sur la langue (`Rémy`, `Vivienne`, `Denise`, `Ariane`, `Charline` pour `fr`), Profil (`Standard`, `Narratif -4%`, `Dynamique +6%`), curseur **Débit Edge (-30%..+30%)**.
5. **Respect du flux de validation humaine :**
   - Après génération, un lecteur d'écoute rapide s'affiche dans l'onglet avec les métriques (`durée`, `LUFS`, `True Peak`) et le bouton **Insérer la prise candidate** qui dépose le clip en statut `À VALIDER` sur la piste `Voix`.

### 3.2 `VoiceLabModal.svelte` (< 24 Ko, 100 % `tokens.css`, gestion occlusion CEF)
Modale propre à 4 onglets (zéro surcharge de la barre latérale) :
1. **Clé AI Studio (0 €) :** instructions courtes en 2 étapes (créer une clé gratuite sur Google AI Studio sans carte bancaire), champ mot de passe stocké dans Windows Keyring par compte, bouton Tester / Supprimer, indicateur si `GEMINI_API_KEY` est déjà détectée.
2. **Bibliothèque 2 000+ voix :** recherche texte + filtres langue/genre, bouton Actualiser (cache 24h), écoute d'aperçu, bouton **Utiliser** ou **Définir pour cette niche**.
3. **Créer & Remixer (Voice Design) :** mode *Créer de zéro* ou *Remixer une voix existante*, prompt descriptif (timbre, âge, grain, cadence), phrase d'essai FR, bouton **Générer l'aperçu (0 €)**, lecteur WAV immédiat, puis **Enregistrer dans mes voix** (et option *Voix par défaut de la chaîne*).
4. **Clonage vocal (V2) :** encart informatif sobre indiquant que *Voice Replication* nécessite un compte API Tier 1 payant et sera activé en Lot V2, sans aucun bouton trompeur ni appel réseau.

---

## 4. Étape 4 — Portes de Vérification Obligatoires (Avant Clôture)

Exécuter séquentiellement toutes les vérifications suivantes et consigner les résultats chiffrés dans `native/track-content-desktop/docs/voice-studio-evolution/LOT-V1-REPORT.md` :

1. **Frontend UI v2 :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **PASS**
2. **Rust Clippy strict :**
   - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
3. **Tests Rust ciblés :**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop voice_studio --jobs 2` → **>= 14/14 PASS**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop tts_catalog --jobs 2` → **PASS**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_audio --jobs 2` → **PASS**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry --jobs 2` → **PASS**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **PASS**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas --jobs 2` → **PASS**
4. **Smoke tests CLI réels (0 appel réseau payant) :**
   - `track-content-desktop editing-studio audio voice status` → retourne JSON valide (Edge détecté, statut clé Gemini sans jamais exposer la clé).
   - `track-content-desktop editing-studio audio voice catalog --provider all` → liste les 15 voix Edge autorisées + 30 voix studio Gemini.
   - `track-content-desktop agent search "voice"` → remonte les 10 commandes `cli.editing_studio.audio.voice.*`.
5. **Porte Qualité Maintenance :**
   - `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS** (`Rust >200KB: 0`, `UI v2 >45KB: 0`, `0` modification de `Cargo.toml`/`src/storage.rs`).
