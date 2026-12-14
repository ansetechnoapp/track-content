# Plan Directeur — Voice Studio Natif 0 € (Google Gemini 3.8 TTS + Edge TTS)

Date : 2026-12-14  
Statut global : **Lots V1 & V2 VALIDÉS À 100 % (6/6 correctifs d'audit + micro-fix clôture vérifiés · 10/10 portes PASS : `voice_studio` 26/26, `audio_skills` 1/1, `agent_registry` 25/25, `no_unprotected_commands` 7/7, `parity_contract_tests` 3/3, `schemas` 24/24, `0` erreur UI v2, `0` warning Clippy, `Invoke-MaintenanceGate.ps1` PASS) · Lot V3 différé (Tier 1 Payant)**  
Contrainte budgétaire impérative : **0 € / 0 $ (aucune carte bancaire, Free Tier AI Studio + Edge TTS local uniquement)**.

---

## 1. Vision & Décisions d'Architecture (0 € pour les 3+ prochains mois)

L'onglet `Studio → Audio → Voix` (`AudioVoiceGeneratorTab.svelte`) repose sur **3 piliers natifs Rust + UI v2** à 0 € :

1. **Double moteur natif 100 % gratuit dans le même onglet `Voix` :**
   - **Google Gemini 3.8 TTS — Free Tier AI Studio (`generativelanguage.googleapis.com/v1beta`) :** accès gratuit aux modèles stables `gemini-3.8-flash-tts` et `gemini-3.8-flash-lite-tts`, aux **30 voix studio**, à la **bibliothèque étendue (2 000+ voix)**, au contrôle expressif complet (`speechMetadata.style`, multi-parts, balises `<breath>`, `<short pause>`, `<long pause>`, `<sigh>`, `<laugh>`, `<cough>`, phonétique `/IPA/`, mode **Duo multi-locuteurs**) et à la création/retouche de voix sur mesure (**Voice Design & Voice Remix**).
   - **Edge TTS local (100 % gratuit, illimité, zéro clé API) :** exécution directe du moteur local existant (`edge-tts` + catalogue `src/editing_studio/tts_catalog.rs`, avec `Rémy`, `Vivienne`, `Denise`, `Ariane`, `Charline` et blocage strict des voix interdites `Henri`/`Éloïse`/`Fabrice`/`Gérard`) comme moteur illimité et filet de secours instantané.
2. **Mode « Quota-Safe Free Tier » & File Multi-Voix Non-Bloquante (anti-429 & anti-gaspillage) :**
   - Calibration adaptative selon l'usage (`audition` 150–400 car., `full_narration` 1 200–1 800 car. / plafond sûr 2 600 car., `duo` découpé sur les tours de parole).
   - Ordonnancement adapté au fournisseur : **séquentiel strict (1 worker, pacing 4,0 s adaptatif)** sur Gemini Free Tier pour éviter les murs `HTTP 429`, **parallèle borné (2 workers max)** sur Edge TTS local, annulation réelle en < 250 ms (unitaire sans interrompre le reste du lot ou globale), reprise par lot ou par bloc après quota/redémarrage, et déduplication optionnelle par empreinte SHA-256 alignée solo/lot.
   - **Verrou strict « Zéro Facturation » :** l'endpoint payant `texttospeech.googleapis.com` est interdit dans tout le code. Toute réponse API exigeant la facturation ou un Tier payant est interceptée proprement (`BILLING_REQUIRED_BLOCKED`).
3. **Expérience Studio Pro : Chutier Persistant (Take Bin), Multi-Sélection & Nettoyage Configurable :**
   - Aucune prise générée n'est écrasée visuellement ni supprimée automatiquement par défaut : toutes les générations alimentent un **Chutier de prises** filtrable par projet avec multi-sélection, écoute exclusive, comparaison A/B, épinglage `★`, réutilisation complète des paramètres + texte source, insertion groupée en timeline (*à la suite* ou *pistes empilées A/B*) et suppression manuelle contrôlée.
   - Politique de rétention automatique configurable dans l'espace dédié **Nettoyer → Code & Artefacts** (`manual` par défaut, ou `auto` par période 7/14/30/60/90 j et quota max par projet, avec protection des prises épinglées/insérées, garde anti-symlink canonicalisée et simulation Dry-Run exacte).
   - Import officiel dans le dossier d'assets contrôlé de la composition (`assets/{uuid}.wav`) avec métadonnée `VoiceoverCandidateStatus::Candidate` : **aucune insertion silencieuse**, chaque prise reste validée à l'écoute dans l'inspecteur (`À VALIDER → Valider la prise`).

---

## 2. Découpage en 3 Lots Ordonnés

| Lot | Nom | Périmètre & Livrables clés | Statut |
| :--- | :--- | :--- | :--- |
| **Lot V1** | **Moteur Natif Gemini 3.8 Free Tier + Edge TTS + Voice Lab Design/Remix + Onglet Voix UI v2** | Coffre clé Gemini dans Windows Keyring (`gemini-api-key:{account_id}` + fallback lecture `GEMINI_API_KEY`), module Rust `src/editing_studio/voice_studio/`, 10 RPC `studio.audio.voice.*`, 10 CLI `editing-studio audio voice ...`, registre SSOT `catalog_cli_voice.rs`, 2 schémas JSON v1, `AudioVoiceGeneratorTab.svelte`, `VoiceLabModal.svelte`, `voiceStudio.svelte.ts`, import officiel `import_composition_asset`, loudnorm 2 passes réel, polling secours + media root. **0 € requis.** | **Validé (`LOT-V1-REPORT.md`)** |
| **Lot V2** | **UX Pro Audio : Multi-Voix, File d'Attente Non-Bloquante, Chutier Multi-Sélection, Comparaison A/B, Insertion Groupée & Nettoyage Configurable** | Calibration adaptative & estimateur pré-lancement (`plan`), module `queue.rs` (multi-voix, séquentiel 4 s Gemini Free Tier / parallèle ×2 Edge TTS, annulation unitaire ou lot, reprise crash/quota, déduplication SHA-256 solo/lot), module `retention.rs` (manuel par défaut + auto par période dans `Nettoyer → Code & Artefacts`, Dry-Run exact, suppression canonicalisée anti-symlink), aperçu 3 s mis en cache isolé, insertion groupée timeline (`sequential` / `stacked_tracks`), +12 RPC/CLI/SSOT (total 22), +3 schémas JSON v1, refonte UI modulaire (`VoiceMultiSelector.svelte`, `VoiceTakeBinPanel.svelte`, `VoiceRetentionPolicyCard.svelte`), polish `lang="fr"` et barre styles. **0 € requis.** | **Validé — 100 % clôturé (`LOT-V2-REPORT.md` + `LOT-V2-AUDIT.md`)** |
| **Lot V3** | **Voice Replication (Clonage Vocal avec Consentement FR) & Batch API** | Réservé pour le passage ultérieur éventuel en Tier 1 Payant (après les 3 mois). Clonage vocal `POST /v1beta/voices` (`type: "replicated"`, 30–60 s audio + phrase de consentement FR officielle), gestion `voicekey_...` / `voice_...`, traitement asynchrone Batch API et parallélisme Tier 1 borné (2–3 workers). Le modèle de données V1/V2 (`voice_id` générique) est déjà 100 % compatible. | Planifié (après 3 mois / Tier 1) |

---

## 3. Frontières d'Autorité Humaine Préservées

- **Aucune dépense cachée :** 0 appel vers des endpoints payants ; Voice Replication verrouillé (`FEATURE_DEFERRED_TIER1`) tant qu'on est en Free Tier.
- **Zéro suppression surprise :** le nettoyage automatique est désactivé par défaut (`mode = "manual"`). Toute purge disque automatique exige une activation explicite dans `Nettoyer → Code & Artefacts` et respecte la protection des prises épinglées `★` et déjà insérées.
- **Consentement confidentialité Free Tier :** la génération Gemini exige `user_authorization: "demande-explicite" | "permission-explicite"` côté CLI/agents (le clic humain dans UI v2 vaut `demande-explicite`).
- **Validation à l'écoute obligatoire :** toute piste insérée (unitaire ou en lot) porte `VoiceoverCandidateStatus::Candidate` jusqu'à validation humaine explicite (`studio.audio.candidate_action` `validate`).
