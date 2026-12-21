# Plan Directeur — Voice Studio Natif 0 € & Atelier Audio Pro (Gemini 3.8 TTS + Edge TTS)

Date : 2026-12-19  
Statut global : **Lots V1 & V2 VALIDÉS · Lots AV1 (Moteur Voix Humaine v3, Skills & Planner) & AV2 (Refonte Visuelle & Waveforms `Studio → Audio`) PRÊTS POUR EXÉCUTION · Lot V3 (Clonage Tier 1) différé**  
Contrainte budgétaire impérative : **0 € / 0 $ (aucune carte bancaire, Google AI Studio Free Tier + Edge TTS local + DSP FFmpeg natif uniquement)**.

---

## 1. Priorité Produit n° 1 : Une Voix Quasiment Indiscernable d'une Voix Humaine

Sur YouTube (particulièrement en format documentaire *faceless*), la voix porte 70 % de la rétention et de la crédibilité. Un visuel brillant ne sauve jamais une voix synthétique plate, hachée ou métallique.

Notre architecture Audio v3 verrouille **4 piliers complémentaires** (inspirés d'ElevenLabs, Adobe Podcast Enhance, DaVinci Fairlight et Descript, en 100 % natif Rust/FFmpeg à 0 €) :

1. **Protocole Gemini 3.8 TTS 100 % conforme à la spec Google (déc. 2026) :**
   - `POST /v1beta/voices` aligné sur le schéma officiel imbriqué (`{ "store": true, "voice": { "type": "prompted", "display_name", "language_code", "prompted": { "input", "base_voice"? } } }`) + lecture défensive de `id`/`voiceId` et `sample_audio.data` pour créer une **voix signature persistante par chaîne** (zéro dérive de timbre sur 12 minutes).
   - Mode **Duo** conforme : découpage de chaque tour de parole en `part` distinct portant `speechMetadata.speaker` (`"Locuteur 1"` / `"Locuteur 2"`), empêchant Gemini 3.8 de lire les noms de locuteurs à voix haute.
   - Style par défaut **vide** (*« Naturel pur (recommandé) »*) conformément au *Gemini TTS Prompting Guide* officiel (moins de consigne = moins de dérive ; style court 3–6 mots uniquement si nécessaire).
2. **Oraliseur Déterministe (`src/editing_studio/voice_studio/oralizer.rs`) :**
   - Nettoie Markdown, liens, blocs de code, didascalies entre crochets `[...]` et balises invalides.
   - Valide les balises vocales inline Gemini 3.8 officielles (`<short pause>`, `<long pause>`, `<breath>`, `<heavy breath>`, `<exhales>`, `<sigh>`, `<laugh>`, `<chuckle>`, `<cough>`, `<gasp>`, `<pant>`, `<throat-clearing>`), supprime `/IPA/` risqué, et convertit proprement toutes les balises en ponctuation/sauts de paragraphe pour **Edge TTS** (zéro balise lue à voix haute).
   - Calcule un **diagnostic d'oralité (`VoiceOralAudit`)** retourné par `plan` : détection de phrases > 32 mots, densité excessive de balises, mots tueurs d'expressivité dans le style (`quiet`, `flat`, `monotone`, `careful`), et cadence estimée en mots/minute.
3. **Chaîne de Mastering « Chaleur Studio & Humanizer » (`pipeline.rs` + `edge_runner.rs`) :**
   - Fin du `silenceremove` brutal qui coupait les pauses à 0 ms : plafonnement intelligent qui conserve `260–320 ms` de respiration naturelle.
   - Fin des coutures mortes `anullsrc` (`-∞ dB`) entre macro-blocs : transitions fondues (`15 ms`) sur un **tapis de *room tone* studio quasi inaudible (`-58 dBFS`)** continu sur la piste voix.
   - **4 profils de mastering FFmpeg natifs** (`documentary_warm` défaut | `podcast_close` | `clean_broadcast` | `raw`) incluant passe-haut doux, EQ anti-dureté 3 kHz, de-esser doux 6,8 kHz, chaleur micro 155 Hz, compression douce 2.2:1, room tone `-58 dBFS` et `loudnorm` EBU R128 deux passes (`-14.0 LUFS / <= -1.5 dBTP`).
   - Découpage par paragraphes côté **Edge TTS** avec micro-pauses calibrées (`320 ms` entre paragraphes) + passage systématique dans le profil mastering choisi pour gommer le grain sec du MP3 48 kbps.
4. **Skills Globaux, Planner & Atelier Audio UI v2 Irréprochable :**
   - Ajout du 6ᵉ Skill Audio **`human_voice_direction`**, mise à jour de `gemini_tts_voice` et `audio_expressive_tags`, et branchement dans `niche_forge/compiler.rs` (étapes `06` et `08`, budget `active-planner next <= 6 000 o` strictement respecté).
   - Correction de 100 % des défauts visuels repérés sur l'écran `Studio → Audio` (barre d'onglets `AudioLeftPanel`, alignement/contraste `AudioMixerConsole`, barre d'action fixe + profil mastering + audit oral dans `AudioVoiceGeneratorTab`, vraies formes d'onde rapides + vignettes `image_clips` sur `V1 · Frames` dans `AudioTimeline`, durées `mm:ss` + bouton Importer dans `AudioSourcesTab`, troncature propre dans `PreviewHeaderBar`, grille responsive dans `TabSkills`).

---

## 2. Découpage en Lots Ordonnés

| Lot | Nom | Périmètre & Livrables clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot V1** | **Moteur Natif Gemini 3.8 Free Tier + Edge TTS + Voice Lab** | Keyring, `voice_studio/`, 10 RPC/CLI/SSOT, `AudioVoiceGeneratorTab`, `VoiceLabModal`, import officiel. | **Validé (`LOT-V1-REPORT.md`)** |
| **Lot V2** | **Multi-Voix, File Non-Bloquante, Chutier & Rétention** | `plan`, `queue.rs`, `retention.rs`, 22 RPC/CLI/SSOT, `VoiceMultiSelector`, `VoiceTakeBinPanel`, `VoiceRetentionPolicyCard`. | **Validé (`LOT-V2-REPORT.md`)** |
| **Lot AV1** | **Moteur « Voix Humaine Indétectable » v3, Skills & Planner** | `oralizer.rs`, schéma officiel Gemini 3.8 `/v1beta/voices` & Duo multi-parts, 4 profils Mastering DSP + room tone + plafonnement respirations dans `pipeline.rs`, Edge TTS par paragraphes, 6ᵉ skill `human_voice_direction`, mise à jour `gemini_tts_voice` & `audio_expressive_tags`, guidage `niche_forge/compiler.rs`. | **Prêt (`LOT-AV1-SPEC.md`)** |
| **Lot AV2** | **Refonte Visuelle & Ergonomique `Studio → Audio` (UI v2)** | Fix étirement onglets `AudioLeftPanel`, alignement 4 bus + tokens clair/sombre + échelle dB `AudioMixerConsole`, pied fixe + profil mastering + audit oral `AudioVoiceGeneratorTab`, waveforms WAV rapides + `V1 · Frames` (`image_clips` + `video_clips`) dans `AudioTimeline`, `AudioSourcesTab`, `AudioPausesSection`, `AudioCuesTab`, `TabSkills`, `PreviewHeaderBar`. | **Prêt (`LOT-AV2-SPEC.md`)** |
| **Lot V3** | **Voice Replication (Clonage Consentement FR) & Batch API** | Réservé au passage ultérieur éventuel en Tier 1 Payant (`type: "replicated"`, 60 s audio + consentement FR). | Différé (Tier 1) |

---

## 3. Frontières d'Autorité Humaine & Sécurité Préservées

- **0 € garanti :** aucun appel `texttospeech.googleapis.com`, `replicated` bloqué (`FEATURE_DEFERRED_TIER1`), tout retour HTTP facturation intercepté (`BILLING_REQUIRED_BLOCKED`).
- **Zéro commande externe non protégée :** 100 % des appels `ffmpeg` / `ffprobe` / `edge-tts` passent par `system_command::background_command` (`no_unprotected_commands` 7/7 PASS).
- **Validation humaine systématique :** audition obligatoire sur le Hook 20 s avant toute narration complète ; toutes les prises insérées arrivent en `VoiceoverCandidateStatus::Candidate`.
