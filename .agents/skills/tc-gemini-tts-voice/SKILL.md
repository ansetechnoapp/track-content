---
name: tc-gemini-tts-voice
description: "Générer des voix off multi-voix via Gemini 3.8 TTS Free Tier (file séquentielle 4 s) ou Edge TTS (parallèle ×2), avec chutier multi-sélection, insertion séquentielle ou pistes A/B et rétention manuelle par défaut. Utiliser quand : Lorsque le projet nécessite une voix off ou une audition multi-voix sans coût API, ave..."
metadata:
source: track-content-desktop
section: audio
skill_id: gemini_tts_voice
entry_command: "editing-studio text-audio"
---

# Voix Google Gemini 3.8 TTS (Free Tier 0 €)

## Intention

Produire, comparer et insérer des prises de voix off en français dans le Voice Studio 0 € (Lot V1 + Lot V2).

## Quand l'utiliser

Lorsque le projet nécessite une voix off ou une audition multi-voix sans coût API, avec contrôle de rétention manuelle et insertion directe sur la timeline.

## Quand ne pas l'utiliser

Ne pas utiliser pour baliser le texte avant génération sans appeler le moteur vocal (utiliser audio_expressive_tags).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio text-audio
track-content-desktop --compact editing-studio skills show audio gemini_tts_voice
```

## Consigne agent

Moteur n°1 prioritaire si `geminiKeyConfigured: true` (`gemini-3.8-flash-tts`, Free Tier 0 €). Lancer `status` (ou `niche-voices list`) : si la niche a un `#1`, l'utiliser sans nouveau casting. Puis `plan` (oralAudit, Hook 15-20 s). Si la niche n'a aucune voix : `generate-batch` avec 6 voix Gemini contrastées par défaut (jusqu'à 10 sur demande), `purpose: audition`, `style: ""`, `masteringProfile: documentary_warm`, `skipDuplicates: true`. Si verrouillée : 1-2 prises de calibration avant `full_narration`.

## Procédure détaillée

# Voix Google Gemini 3.8 TTS (Free Tier 0 €)

Moteur natif intégré dans **Studio → Audio → Voix** et en CLI (`track-content-desktop editing-studio audio voice ...`).

## Modèles autorisés (0 € / Free Tier AI Studio — moteur n°1 prioritaire)
- `gemini-3.8-flash-tts` (**défaut auditions ET narration finale** pour garantir le même timbre)
- `gemini-3.8-flash-lite-tts` (option rapide & économie de quota si besoin)

Dès que `editing-studio audio voice status` renvoie `geminiKeyConfigured: true`, Gemini 3.8 TTS est **prioritaire sur Edge TTS** (qualité humaine supérieure). Les chaînes publiques Track Content disposent d'une autorisation permanente `permission-explicite` ; un script client confidentiel exige un accord préalable.

Les anciens modèles `gemini-2.5-*` et `gemini-3.1-*` sont rejetés. Le clonage `replicated` reste
bloqué (`FEATURE_DEFERRED_TIER1`). Aucun appel vers `texttospeech.googleapis.com`.

## Top Voix par Niche (≤ 5 Gemini + Secours Edge)

Chaque niche (chaîne) garde son propre casting : au plus **5 recettes Gemini** classées (`#1` = voix par défaut) et **1 secours Edge TTS**, hors plafond. Une recette fige moteur, modèle, mode, voix, style, mastering et traitement des silences.

**Règle avant toute audition** : lire `editing-studio audio voice status` (`activeChannelId`, `channelVoicePrimary`, `channelVoiceFallback`) ou `editing-studio audio voice niche-voices list [--channel-id ID]`. Si `#1` existe, l'utiliser par défaut : **ne pas gaspiller 6 auditions**. Le casting à 6 voix ne sert qu'aux niches vides ou sur demande de l'utilisateur. Vérifie que la niche listée est bien celle du projet : la chaîne active est partagée entre sessions.

- `niche-voices save <request.json>` : saisie directe (`role`, `provider`, `voiceId`, `secondaryVoiceId`, `mode`…) ou `fromSessionId`, avec `channelId`, `makeDefault`, `replacePresetId`.
- `niche-voices rank <preset-id> --rank <1..5>` et `niche-voices delete <preset-id>`.
- Top plein : `channel_voice_limit_reached` ; ne remplacer une entrée qu'avec l'accord de l'utilisateur.
- Les voix Edge Henri, Éloïse, Fabrice et Gérard sont refusées.

## Fonctionnalités Lot V1
- **Voice Design & Remix** (`POST /v1beta/voices`, `prompted` / `remixed`)
- **Bibliothèque 2 000+ voix** (`GET /v1beta/voices`, cache SQLite 24h)
- **30 voix studio intégrées** (`Kore`, `Leda`, `Zephyr`, `Charon`, `Puck`, etc.)
- **Mode Quota-Safe** : découpage en macro-blocs, pacing, reprise bloc par bloc sur HTTP 429,
  normalisation `-14.0 LUFS`.

## Workflow Lot V2 (multi-voix, chutier, rétention)

### 1. `plan <request.json>` — estimer avant d'appeler
`studio.audio.voice.plan` calcule sans requête réseau : caractères, mots, durée estimée, blocs par
voix, requêtes totales, concurrence, pacing et attente prévue. Il renvoie aussi les avertissements
(audition > 600 caractères, plus de 6 voix en Gemini) et `oralAudit` (`score`,
`longSentenceCount`, `inlineTagCount`, `strippedIncompatibleTags`, `styleDriftRisk`, `warnings`).
`oralAudit` est un diagnostic avant génération, jamais une validation automatique. Schéma :
`voice-studio-batch-generate-request.v1`.

### 2. `generate-batch <request.json> [--dry-run]` — file d'attente non bloquante
- **Gemini Free Tier** : séquentiel, 1 voix à la fois, `4 000 ms` entre deux voix.
- **Edge TTS** : pool borné à `2` threads, `350 ms` de décalage entre tâches.
- `voiceIds` : 1 à 10 voix (dédoublonnées, ordre conservé).
- `skipDuplicates: true` réutilise une prise identique déjà terminée : **0 requête API**.
- Sur `HTTP 429`, la voix courante et toutes les voix suivantes passent en `paused_quota` ; les
  prises déjà terminées restent écoutables.
- Annulation réelle : jetons d'annulation partagés, sommeil interruptible par tranches de `200 ms`.

### Direction naturelle, mastering et validation

- Le style Gemini est **vide par défaut** (`Naturel pur`). Si utile, choisis une consigne courte,
  constante de 3 à 6 mots en anglais; évite les consignes longues ou les mots qui figent la voix.
- En Duo, les lignes `Locuteur 1:` / `Locuteur 2:` deviennent des parts séparées avec
  `speechMetadata.speaker`; le préfixe n'est pas lu à haute voix.
- `masteringProfile` accepte `documentary_warm` (défaut), `podcast_close`, `clean_broadcast` ou
  `raw`. Le profil modifie l'empreinte de génération et ne réutilise donc pas une prise traitée
  avec un autre mastering.
- Workflow obligatoire : auditionner le Hook d'environ 20 secondes avec `purpose: "audition"`,
  écouter la prise et la valider humainement, puis seulement lancer
  `purpose: "full_narration"`. Retoucher un segment précis plutôt que régénérer toute la narration.

### 3. `batch-resume <batch-id>` — reprendre un lot
Repasse uniquement les voix `paused_quota` ou `interrupted` en file. Les prises terminées ne sont
jamais régénérées.

### 4. `cancel <session-or-batch-id>` — annuler prise ou lot
`vs_*` annule une prise. `vb_*` annule la voix en cours et marque immédiatement les voix encore en
file comme `cancelled`.

### 5. `sessions`, `pin`, `delete` — chutier persistant
- `sessions [--project-id ID] [--provider P] [--pinned] [--uninserted] [--limit N]`
- `pin <session-id> [--unpin]` : une prise épinglée est protégée du nettoyage.
- `delete <request.json>` : refuse les prises `running`/`queued`, supprime la ligne et
  `voice-studio-work/{sessionId}/`. Les assets déjà copiés dans la composition restent intacts.

### 6. `insert-batch <request.json>` — insertion groupée
`layout: "sequential"` place les prises bout à bout (`gapUs` par défaut `350 000`). 
`layout: "stacked_tracks"` empile les voix au même timecode : piste `voiceover` audible, puis
`voiceover_alt_1..N` mutées pour une comparaison A/B sur la timeline. Une seule validation
`composition.validate()` et une seule sauvegarde atomique.

### 7. `preview <provider> <voice-id>` — aperçu 3 s
Cache permanent dans `voice-previews/`. Un fichier de plus de 1 024 octets est relu tel quel :
**0 requête API**. Aucun quota consommé pour un aperçu déjà généré.

### 8. `retention-get` / `retention-set` / `retention-cleanup` — nettoyage configurable
- Mode par défaut : `manual` — **aucune suppression automatique**.
- Mode `auto` : au plus une fois toutes les 6 heures.
- Protections par défaut : prises épinglées ★ et prises déjà insérées.
- `retention-cleanup` sans `--apply` est un dry-run. Les suppressions restent strictement
  confinées à `voice-studio-work/vs_*` : jamais `voice-previews/`, jamais `voice-samples/`, jamais
  les assets d'une composition.

## Garde-fous
- `userAuthorization` (`demande-explicite` / `permission-explicite`) requis pour Gemini.
- Aucune commande externe non protégée : tout passe par `system_command::background_command`.
- 27 routes RPC `studio.audio.voice.*` ont chacune une commande CLI 1:1 dans le registre SSOT.

## Préparation expressive du script (lien `audio_expressive_tags`)

Avant de lancer la génération vocale Gemini TTS, préparer le texte de narration avec le skill **`audio_expressive_tags`** (section `text_motion`) afin d'adapter la ponctuation, les pauses et les balises expressives au moteur choisi.

## Script Duo

Pour un dialogue à deux voix (`mode: duo`, `voiceId` et `secondaryVoiceId`), rédiger le texte avec le skill **`duo_dialogue_script`** (section `text_motion`) avant `voice plan` : ses avertissements `oralAudit` signalent les tours trop longs et le ping-pong monotone.
