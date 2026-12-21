# LOT-AV1-SPEC — Moteur « Voix Humaine Indétectable » v3 (Gemini 3.8 + Edge TTS + Mastering Studio DSP + Skills + Planner)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-19  
**Plan parent :** `native/track-content-desktop/docs/voice-studio-evolution/MASTER-PLAN.md`  
**Rapport obligatoire :** `native/track-content-desktop/docs/voice-studio-evolution/LOT-AV1-REPORT.md`

---

## 0. Règles Non Négociables & Fichiers Protégés

1. **Ne modifier AUCUN des fichiers protégés suivants :**
   - `native/track-content-desktop/Cargo.toml`
   - `native/track-content-desktop/Cargo.lock`
   - `native/track-content-desktop/resources/ui-v2/package.json`
   - `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
   - `native/track-content-desktop/src/storage.rs`
   - `native/track-content-desktop/src/editing_studio/text_audio.rs`
   - `scripts/bridge-watch.ps1`
2. **Zéro `std::process::Command::new` brut** (tout passe par `super::system_command`, qui délègue à `crate::system_command::background_command`), **zéro `#[allow(dead_code)]`**, **zéro appel réseau dans `cargo test`**, **politique stricte 0 €** (jamais `texttospeech.googleapis.com`).
3. **Budgets de taille :** tout fichier Rust modifié ou créé doit rester largement sous `100 Ko` (`pipeline.rs` < 55 Ko, `oralizer.rs` < 16 Ko).
4. **Budget Colis Planner :** `active-planner next` doit rester strictement `<= 6 000` octets sur toutes les étapes.

---

## 1. Nouveau Module `src/editing_studio/voice_studio/oralizer.rs` (< 16 Ko)

Créer `native/track-content-desktop/src/editing_studio/voice_studio/oralizer.rs` et le déclarer `pub mod oralizer;` dans `src/editing_studio/voice_studio/mod.rs`.

### 1.1 Liste officielle verrouillée des balises inline Gemini 3.8
```rust
pub const GEMINI_OFFICIAL_INLINE_TAGS: &[&str] = &[
    "<short pause>",
    "<long pause>",
    "<breath>",
    "<heavy breath>",
    "<exhales>",
    "<sigh>",
    "<laugh>",
    "<chuckle>",
    "<cough>",
    "<gasp>",
    "<pant>",
    "<throat-clearing>",
];
```

### 1.2 Nettoyage & Oralisation par Moteur (`prepare_text_for_provider`)
Implémenter `pub fn prepare_text_for_provider(raw: &str, provider: VoiceProvider) -> String` (appelée par `clean_script_for_tts` dans `mod.rs`) :
1. Supprimer les lignes de séparation Markdown (`---`, `***`, `___`) et préfixes de titres (`# `, `## `, `### `), listes (`- `, `* `, `• `), citations (`> `).
2. Convertir les liens Markdown `[libellé](https://...)` en `libellé` (jamais d'URL lue à voix haute).
3. Supprimer le formatage inline (`**`, `__`, `` ` ``, `*mot*`).
4. Normaliser les balises entre crochets legacy :
   - `[pause]` / `[pause courte]` → `<short pause>` (Gemini) ou `\n` (Edge TTS).
   - `[pause longue]` → `<long pause>` (Gemini) ou `\n\n` (Edge TTS).
   - Toute autre didascalie entre crochets `[rires]`, `[chuchote]`, `[ton grave]`, `[musique]` → supprimée (jamais lue à voix haute).
5. Traiter les balises `<...>` :
   - Si `provider == VoiceProvider::Gemini` : normaliser en minuscules les balises présentes dans `GEMINI_OFFICIAL_INLINE_TAGS` et **supprimer** toute autre balise `<...>` inconnue ou SSML (`<break ...>`, `<prosody ...>`, `<applause>`, `<whispering>`) qui dégrade la sortie ou serait lue.
   - Si `provider == VoiceProvider::EdgeTts` : remplacer `<short pause>` par `... `, `<long pause>` par `\n\n`, et supprimer toutes les autres balises `<...>`.
6. Supprimer toute notation `/IPA/` résiduelle (risque de lecture littérale des barres obliques) tout en préservant les fractions/dates numériques (`12/2026`, `24/7`).
7. Corriger automatiquement la micro-coquille française fréquente `que ASML` → `qu'ASML` (plus normalisation des guillemets doubles consécutifs et espaces multiples sans fusionner les doubles sauts de ligne `\n\n`).

### 1.3 Diagnostic d'Oralité Pré-Lancement (`audit_text_for_voice`)
Définir la struct sérialisée `#[serde(rename_all = "camelCase")]`:
```rust
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceOralAudit {
    pub score: u8,                     // 0..=100
    pub long_sentence_count: usize,    // phrases > 32 mots
    pub inline_tag_count: usize,
    pub stripped_incompatible_tags: usize,
    pub style_drift_risk: bool,
    pub warnings: Vec<String>,
}
```
Règles déterministes de `audit_text_for_voice(raw_text: &str, style: Option<&str>, provider: VoiceProvider) -> VoiceOralAudit` :
- Compter les phrases de plus de 32 mots → `-8` pts par phrase (plafonné à `-32`) + avertissement actionnable (*« N phrase(s) dépassent 32 mots : raccourcis-les ou ajoute des virgules/pauses pour éviter un débit essoufflé. »*).
- Compter les balises incompatibles ou crochets `[...]` détectés dans `raw_text` avant nettoyage → avertissement indiquant qu'elles ont été nettoyées automatiquement.
- Vérifier le champ `style` (en Gemini) :
  - Si longueur > `140` caractères → `style_drift_risk = true`, `-15` pts, avertissement (*« Consigne de style trop longue (> 140 car.) : risque de dérive vocale. Préfère vide ou 3–6 mots constants. »*).
  - Si `style` contient un mot tueur d'expressivité (`quiet`, `flat`, `monotone`, `careful`, `no rush`, `keep the same voice`) → `style_drift_risk = true`, `-10` pts, avertissement.
- Brancher `oral_audit: VoiceOralAudit` dans `VoiceGenerationPlan` (`voice_studio/mod.rs`, avec `#[serde(default)]`) et passer `style: Option<String>` dans `VoicePlanRequest` (optionnel, rétrocompatible).

---

## 2. Verrouillage Protocole Google Gemini 3.8 (`src/editing_studio/voice_studio/gemini_client.rs` & `mod.rs`)

### 2.1 Alignement strict `POST /v1beta/voices` (Voice Design & Remixing)
Dans `gemini_client.rs::design_or_remix_voice`:
1. Ajouter `#[serde(default)] pub display_name: Option<String>` et `#[serde(default)] pub language_code: Option<String>` à `GeminiVoiceDesignRequest` (renseignés par `studio_voice.rs::handle_design` et `voice_ops.rs`, défaut `"fr-FR"`).
2. Construire le payload REST officiel Gemini 3.8 :
```rust
let mut prompted = json!({
    "input": req.prompt.trim(),
});
if req.mode == "remixed" {
    if let Some(base) = req.base_voice.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        prompted["base_voice"] = json!(base);
    }
}
let mut voice_obj = json!({
    "type": "prompted",
    "prompted": prompted,
});
if let Some(name) = req.display_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
    voice_obj["display_name"] = json!(name);
}
let lang = req.language_code.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("fr-FR");
voice_obj["language_code"] = json!(lang);
let payload = json!({
    "store": req.store,
    "voice": voice_obj,
});
```
3. Parser la réponse défensivement (snake_case officiel + camelCase de compatibilité) :
   - `voice_id`: `json.get("id").or_else(|| json.pointer("/voice/id")).or_else(|| json.get("voiceId")).or_else(|| json.get("name"))`
   - `sample_audio`: `json.pointer("/sample_audio/data").or_else(|| json.pointer("/voice/sample_audio/data")).or_else(|| json.pointer("/sampleAudio/data")).or_else(|| json.get("sampleAudioBase64"))`
   - `mime_type`: `json.pointer("/sample_audio/mime_type").or_else(|| json.pointer("/sampleAudio/mimeType")).unwrap_or("audio/wav")`
4. En cas d'erreur HTTP `403`/`400` mentionnant `paid tier` / `tier 1` / `billing`, `check_billing_or_quota_error` renvoie proprement `VoiceError::billing_blocked(...)` avec explication claire (notamment si Google exige Tier 1 pour Voice Remixing).

### 2.2 Mode Duo Multi-Locuteurs Conforme Gemini 3.8
Dans `gemini_client.rs::build_generate_content_payload`:
1. Ajouter `#[serde(default)] pub speaker: Option<String>` sur `GeminiSynthesisPart`.
2. Ajouter un helper pur `pub fn split_duo_text_into_parts(text: &str, style: Option<&str>) -> Vec<GeminiSynthesisPart>` :
   - Découpe `text` ligne par ligne sur les préfixes `Locuteur 1:`, `Speaker 1:`, `Locuteur 2:`, `Speaker 2:` (insensible à la casse).
   - Retire le préfixe (`"Locuteur 1:"`) du champ `text` pour que Gemini 3.8 ne le lise jamais à voix haute !
   - Attache `speaker: Some("Locuteur 1")` ou `Some("Locuteur 2")` sur chaque `GeminiSynthesisPart` (en fusionnant les lignes consécutives du même locuteur).
3. Dans `build_generate_content_payload` :
   - Si `req.mode == VoiceMode::Duo` et qu'un `part` n'a pas `speaker`, appeler `split_duo_text_into_parts(&part.text, part.style.as_deref())`.
   - Pour chaque part émis : construire `speechMetadata` si `speaker.is_some()` ou `style.is_some()`, avec `{ "speaker"?: ..., "style"?: ... }`.

### 2.3 Presets de Style Optimisés Gemini 3.8 (`voice_studio/mod.rs`)
Mettre à jour `STYLE_PRESETS` pour refléter exactement le *Gemini TTS Prompting Guide* officiel (placer **Naturel pur (sans consigne)** en premier, consignes courtes 3–6 mots sans adjectifs robotiques) :
```rust
pub const STYLE_PRESETS: &[(&str, &str)] = &[
    ("Naturel pur (recommandé)", ""),
    ("Documentaire posé", "Calm, measured, clear French narrator"),
    ("Récit chaleureux", "Warm, sincere storyteller, natural pacing"),
    ("Enquête sérieuse", "Focused, credible investigative narrator"),
    ("Tension retenue", "Low, tense, hushed dramatic delivery"),
    ("Accroche dynamique", "Crisp, engaging, present opening hook"),
];
```

---

## 3. Chaîne Mastering « Chaleur Studio & Humanizer » (`pipeline.rs` + `edge_runner.rs`)

### 3.1 Nouveau type `VoiceMasteringProfile` (`voice_studio/mod.rs`)
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceMasteringProfile {
    DocumentaryWarm,
    PodcastClose,
    CleanBroadcast,
    Raw,
}

impl Default for VoiceMasteringProfile {
    fn default() -> Self {
        Self::DocumentaryWarm
    }
}
```
- Ajouter `#[serde(default)] pub mastering_profile: Option<VoiceMasteringProfile>` sur :
  - `VoiceGenerateRequest` (`pipeline.rs`)
  - `VoiceBatchGenerateRequest` (`queue.rs`)
  - `VoiceSessionOptions` (`pipeline.rs`, champ non-optionnel avec `#[serde(default)]` pour 100 % rétrocompatibilité avec les sessions SQLite existantes)
  - `schemas/voice-studio-generate-request.v1.schema.json` et `schemas/voice-studio-batch-generate-request.v1.schema.json` (enum `["documentary_warm", "podcast_close", "clean_broadcast", "raw"]`).
- Inclure `mastering_profile.as_str()` dans `compute_generation_fingerprint(...)` (`mod.rs`) afin que changer de profil mastering ne renvoie pas à tort une ancienne prise en cache.

### 3.2 Correction des 3 Tueurs de Naturel dans `pipeline.rs`
1. **Raccords sans couture (`concat_wavs_with_gap`) :**
   - Avant concaténation de chaque chunk WAV, appliquer un micro-fondu doux de `15 ms` en entrée et sortie (`afade=t=in:st=0:d=0.015,areverse,afade=t=in:st=0:d=0.015,areverse`) pour supprimer tout clic de raccord.
   - Entre deux chunks, utiliser un silence calibré (`gap_ms`, par défaut `280 ms` au lieu de `320 ms` sur la narration longue) qui sera ensuite habillé par le tapis de *room tone* continu en fin de chaîne (plus aucun vide `-∞ dB`).
2. **Plafonnement intelligent des silences (fin des coupes à 0 ms) :**
   - Dans `post_process_broadcast(...)`, quand `trim_silences_ms > 0` :
     - Au lieu de couper tout silence > 400 ms à 0 ms, conserver **240 ms de respiration naturelle** en utilisant le paramètre FFmpeg `stop_silence` :
       `let keep_sec = ((trim_silences_ms.min(260)) as f64) / 1_000.0;`
       `silenceremove=start_periods=1:start_duration=0.08:start_threshold=-45dB:stop_periods=-1:stop_duration={min_sil}:stop_threshold=-42dB:stop_silence={keep_sec:.3}`
     - Vérifier la compatibilité FFmpeg (si un build FFmpeg ancien rejette `stop_silence`, prévoir un fallback propre sans `stop_silence` plutôt qu'un crash).
3. **Chaîne EQ Studio + De-Esser + Chaleur + Room Tone `-58 dBFS` + Loudnorm 2 passes :**
   - Construire une fonction pure testable `pub fn build_mastering_filter_chain(profile: VoiceMasteringProfile, trim_silences_ms: u64, normalize_lufs: bool) -> Vec<String>` :
     - Si `profile == VoiceMasteringProfile::Raw` ou `!normalize_lufs` : appliquer uniquement `silenceremove` si `trim_silences_ms > 0`.
     - Pour `DocumentaryWarm` (défaut) :
       1. `highpass=f=75`
       2. `equalizer=f=3000:t=q:w=1.6:g=-1.6` *(anti-dureté nasale TTS)*
       3. `equalizer=f=6800:t=q:w=2.0:g=-2.2` *(de-esser doux anti-sifflantes)*
       4. `equalizer=f=155:t=q:w=1.2:g=1.8` *(chaleur micro studio proche)*
       5. `acompressor=threshold=-18dB:ratio=2.2:attack=15:release=180:makeup=1`
     - Pour `PodcastClose` :
       1. `highpass=f=80`
       2. `equalizer=f=320:t=q:w=1.4:g=-1.2`
       3. `equalizer=f=2200:t=q:w=1.5:g=1.0`
       4. `equalizer=f=6800:t=q:w=2.0:g=-2.0`
       5. `equalizer=f=145:t=q:w=1.2:g=2.2`
       6. `acompressor=threshold=-17dB:ratio=2.8:attack=12:release=150:makeup=1.5`
     - Pour `CleanBroadcast` :
       1. `highpass=f=75`
       2. `acompressor=threshold=-18dB:ratio=2.0:attack=15:release=180`
   - **Tapis de *Room Tone* ultra-discret (`-58 dBFS`) :**
     - Lors de la Passe 2 (quand `profile != Raw && normalize_lufs`), mixer un bruit rose filtré (`anoisesrc=c=pink:r=48000:a=0.0012,bandpass=f=600:width_type=h:w=900`) via `filter_complex` (`amix=inputs=2:duration=first:dropout_transition=0:normalize=0`) avant la passe 2 `loudnorm=I=-14.0:TP=-1.5:LRA=11:...:linear=true`.
     - Résultat : plus aucun « vide numérique » artificiel entre phrases ou entre blocs ; la voix respire dans une acoustique de studio cohérente tout en restant à `-14.0 LUFS / <= -1.5 dBTP`.

### 3.3 Anti-Monotonie Edge TTS (`edge_runner.rs`)
Dans `edge_runner.rs::synthesize_edge_to_wav`:
- En mode `VoiceMode::Solo`, si le texte contient plusieurs paragraphes séparés par `\n\n` (ou dépasse `900` caractères), découper par paragraphes (regroupés jusqu'à ~650–900 car. chacun), synthétiser chaque paragraphe en MP3→WAV 48 kHz mono et assembler via `super::pipeline::concat_wavs_with_gap(&para_wavs, 300, work_dir, out_wav_path)`.
- Avantage immédiat : réinitialise la prosodie naturelle de `edge-tts` à chaque paragraphe (fin de la dérive monotone sur 8 minutes), garantit des respirations d'actes propres et évite les timeouts sur les longs scripts.

---

## 4. Skills Globaux Audio & Intégration Planner (`audio_skills.rs`, `niche_forge/compiler.rs`)

1. **Nouveau 6ᵉ Skill Audio Global `human_voice_direction` :**
   - Créer `resources/editing-studio/audio-skills/human_voice_direction.json` (tous les champs `RawSkillJson` requis dont `id`, `name_fr`, `category_fr`, `summary_fr`, `intent_fr`, `use_when_fr`, `not_when_fr`, `entry_command`, `prompt_template_fr`) et `human_voice_direction.md` (guide complet : écriture pour l'oreille 150 mots/min, choix Gemini 3.8 vs Edge TTS, protocole Google 3.8 sans dérive, audition Hook 20 s obligatoire avant narration complète, choix du profil mastering `documentary_warm`/`podcast_close`/`clean_broadcast`, retouche chirurgicale par segment).
   - Enregistrer dans `src/editing_studio/audio_skills.rs` (constantes `include_str!` + entrée dans `embedded`).
   - Mettre à jour les assertions de comptage des skills dans `audio_skills.rs`, `skill_catalog.rs`, `skills_export.rs`, `agent_registry/tests.rs` et `active_planner/tests.rs` si existantes.
2. **Mise à jour des 2 guides existants :**
   - `resources/editing-studio/audio-skills/gemini_tts_voice.{md,json}` : documenter `masteringProfile` (`documentary_warm` défaut), l'audit d'oralité dans `plan`, le style vide par défaut, le Duo multi-parts et la règle « Audition Hook 20 s → Validation humaine → Narration complète ».
   - `resources/editing-studio/skills/audio_expressive_tags.{md,json}` : mettre à jour la liste officielle des 12 balises inline Gemini 3.8, retirer `/IPA/`, préciser que `oralizer.rs` protège automatiquement Edge TTS et Gemini 3.8 contre les balises invalides.
3. **Branchement léger dans `src/niche_forge/compiler.rs` (budget `active-planner next <= 6 000 o`) :**
   - Sur l'étape `06 · voice_generation_or_import` : enrichir l'objectif compilé par défaut pour prescrire l'audition Hook 20 s (`purpose: "audition"`) + vérification `oralAudit` + profil `documentary_warm` avant la narration complète (`purpose: "full_narration"`), et référencer le skill global `human_voice_direction` lorsque la niche n'a pas déjà 4 `extendsGlobalSkills`.
   - Vérifier par test unitaire que le `MissionPacket` généré par `active-planner next` reste `<= 6 000` octets.

---

## 5. Tests Hors-Ligne & Portes de Validation AV1

Ajouter au minimum **10 nouveaux tests unitaires hors-ligne** (0 appel réseau) dans `src/editing_studio/voice_studio/tests.rs` (et `audio_skills.rs` / `niche_forge/tests.rs`) couvrant :
1. `oralizer_strips_markdown_brackets_ipa_and_keeps_official_gemini_tags`
2. `oralizer_converts_pauses_and_strips_all_angle_tags_for_edge_tts`
3. `oral_audit_flags_long_sentences_and_style_drift_risk`
4. `gemini_design_payload_matches_v1beta_voices_nested_schema_for_prompted_and_remixed`
5. `gemini_duo_payload_splits_turns_into_parts_with_speech_metadata_speaker`
6. `style_presets_start_with_empty_natural_default`
7. `mastering_filter_chain_builds_documentary_warm_podcast_close_clean_and_raw`
8. `fingerprint_changes_when_mastering_profile_changes`
9. `audio_skills_catalog_includes_human_voice_direction`
10. `compiled_voice_step_stays_under_6000_byte_mission_packet_budget`

Validation séquentielle obligatoire (à exécuter une seule fois après AV1 + AV2 combinés si l'agent livre les deux lots ensemble) :
- `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **0 warning**
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop voice_studio -- --test-threads=1`
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop audio_skills -- --test-threads=1`
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop niche_forge -- --test-threads=1`
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands` → **7/7 PASS**
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests`
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry`
