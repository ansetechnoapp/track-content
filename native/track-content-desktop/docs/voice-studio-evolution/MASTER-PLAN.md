# Plan Directeur — Voice Studio Natif 0 € (Google Gemini 3.8 TTS + Edge TTS)

Date : 2026-12-13  
Statut global : **Lot V1 prêt pour implémentation**  
Contrainte budgétaire impérative : **0 € / 0 $ (aucune carte bancaire, Free Tier AI Studio + Edge TTS local uniquement)**.

---

## 1. Vision & Décisions d'Architecture (0 € pour les 3+ prochains mois)

L'onglet `Studio → Audio → Voix` (`AudioVoiceGeneratorTab.svelte`) affichait jusqu'ici `Edge TTS · Indisponible` et `Google Gemini · Indisponible` parce que `src/ui_bridge/studio_audio.rs` retournait `voice.available = false` en dur.

Pour offrir des voix naturelles, expressives et humaines **sans dépenser un centime**, l'architecture retenue repose sur **3 piliers natifs Rust + UI v2** :

1. **Double moteur natif 100 % gratuit dans le même onglet `Voix` :**
   - **Google Gemini 3.8 TTS — Free Tier AI Studio (`generativelanguage.googleapis.com/v1beta`) :** accès gratuit aux modèles stables `gemini-3.8-flash-tts` et `gemini-3.8-flash-lite-tts`, aux **30 voix studio**, à la **bibliothèque étendue (2 000+ voix)**, au contrôle expressif complet (`speechMetadata.style`, multi-parts, balises `<breath>`, `<short pause>`, `<long pause>`, `<sigh>`, `<laugh>`, `<cough>`, phonétique `/IPA/`, mode **Duo multi-locuteurs**) et à la création/retouche de voix sur mesure (**Voice Design & Voice Remix**).
   - **Edge TTS local (100 % gratuit, illimité, zéro clé API) :** exécution directe du moteur local existant (`edge-tts` + catalogue `src/editing_studio/tts_catalog.rs`, avec `Rémy`, `Vivienne`, `Denise`, `Ariane`, `Charline` et blocage strict des voix interdites `Henri`/`Éloïse`/`Fabrice`/`Gérard`) comme moteur illimité et filet de secours instantané si le quota gratuit journalier Gemini est atteint.
2. **Mode « Quota-Safe Free Tier » natif (anti-429 & anti-gaspillage) :**
   - Découpage intelligent par **macro-blocs d'actes/paragraphes** (`1 600–2 200` caractères par défaut, configurable `400–3 500`) pour ne consommer que **4 à 6 requêtes RPD** sur une vidéo complète de 10 minutes tout en évitant la dérive vocale.
   - Espacement automatique entre requêtes (`pacing_ms`, défaut `4 500 ms`), backoff exponentiel sur `HTTP 429`, **reprise sur session par segment** (aucun bloc déjà synthétisé n'est perdu ni regénéré si le quota gratuit expire en cours de route), compteur local quotidien d'appels, et cache SQLite 24h pour la liste des 2 000+ voix.
   - **Verrou strict « Zéro Facturation » :** l'endpoint payant `texttospeech.googleapis.com` est interdit dans tout le code. Toute réponse API exigeant la facturation ou un Tier payant est interceptée proprement (`BILLING_REQUIRED_BLOCKED`).
3. **Chaînage Studio broadcast & garde-fou humain intacts :**
   - Post-traitement optionnel 1-clic via `ffmpeg` (conversion WAV 48 kHz, nettoyage des silences `> 400 ms` en gardant les respirations naturelles, normalisation 2 passes EBU R128 `-14.0 LUFS / <= -1.5 dBTP`).
   - Import officiel dans le dossier d'assets contrôlé de la composition (`assets/{uuid}.wav`) avec métadonnée `VoiceoverCandidateStatus::Candidate` : **aucune insertion silencieuse**, chaque prise reste validée à l'écoute dans l'inspecteur (`À VALIDER → Valider la prise`).

---

## 2. Découpage en 2 Lots Ordonnés

| Lot | Nom | Périmètre & Livrables clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot V1** | **Moteur Natif Gemini 3.8 Free Tier + Edge TTS + Voice Lab Design/Remix + Onglet Voix UI v2** | Coffre clé Gemini dans Windows Keyring (`gemini-api-key:{account_id}` + fallback lecture `GEMINI_API_KEY`), module Rust `src/editing_studio/voice_studio/` (tables SQLite auto-initialisées, client HTTP `v1beta` pur `reqwest`, Edge TTS runner, Voice Design/Remix, cache bibliothèque 2 000+ voix, orchestrateur Quota-Safe + reprise par bloc, post-traitement `ffmpeg` 48 kHz / -14 LUFS), 10 RPC `studio.audio.voice.*` dans `src/ui_bridge/studio_voice.rs`, 10 CLI `editing-studio audio voice ...`, registre SSOT `catalog_cli_voice.rs`, 2 schémas JSON v1, déblocage complet de `AudioVoiceGeneratorTab.svelte` + `VoiceLabModal.svelte` + `voiceStudio.svelte.ts`, mise à jour skills `gemini_tts_voice.{md,json}`. **0 € requis.** | **Prêt pour implémentation (`LOT-V1-SPEC.md`)** |
| **Lot V2** | **Voice Replication (Clonage Vocal avec Consentement FR) & Batch API** | Réservé pour le passage ultérieur éventuel en Tier 1 Payant (après les 3 mois). Clonage vocal `POST /v1beta/voices` (`type: "replicated"`, 30–60 s audio + phrase de consentement FR officielle), gestion `voicekey_...` / `voice_...`, traitement asynchrone Batch API. Le modèle de données V1 (`voice_id` générique) est déjà 100 % compatible. | Planifié (après 3 mois / Tier 1) |

---

## 3. Frontières d'Autorité Humaine Préservées

- **Aucune dépense cachée :** 0 appel vers des endpoints payants ; Voice Replication verrouillé avec message clair tant qu'on est en V1 Free Tier.
- **Consentement confidentialité Free Tier :** la notice UI et le contrat CLI rappellent que le Free Tier Google AI Studio transmet le texte aux serveurs Google ; la génération Gemini exige `user_authorization: "demande-explicite" | "permission-explicite"` côté CLI/agents (l'action directe d'un clic humain dans l'UI UI v2 vaut `demande-explicite`).
- **Validation à l'écoute obligatoire :** toute piste insérée sur la timeline `Voix` porte `VoiceoverCandidateStatus::Candidate` jusqu'à validation humaine explicite (`studio.audio.candidate_action` `validate`).
