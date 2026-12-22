---
name: tc-human-voice-direction
description: "Préparer une narration orale, choisir Gemini 3.8 ou Edge TTS, valider une audition courte et maîtriser la prise sans dérive. Utiliser quand : Avant une audition, une narration longue, une retouche de segment ou le choix d'un profil de mastering dans Voice Studio."
metadata:
source: track-content-desktop
section: audio
skill_id: human_voice_direction
entry_command: "editing-studio skills show audio human_voice_direction"
---

# Direction de voix humaine

## Intention

Obtenir une voix naturelle, intelligible et cohérente en préservant les faits, le texte et le contrôle humain.

## Quand l'utiliser

Avant une audition, une narration longue, une retouche de segment ou le choix d'un profil de mastering dans Voice Studio.

## Quand ne pas l'utiliser

Ne pas utiliser pour générer une voix clonée, contourner une validation humaine ou déclencher un service vocal payant.

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio skills show audio human_voice_direction
track-content-desktop --compact editing-studio skills show audio human_voice_direction
```

## Consigne agent

Commence par `editing-studio audio voice status` puis `plan` (oralAudit, Hook 15-20 s / 40-45 mots). Si `geminiKeyConfigured: true`, utilise Gemini 3.8 TTS (`gemini-3.8-flash-tts`) en priorité n°1 (chaînes publiques : `permission-explicite`) ; Edge TTS (`Vivienne` FR) est le repli n°2 uniquement. Lis d'abord `channelVoicePrimary` (ou `niche-voices list`) : si la niche a un `#1`, utilise-le sans nouveau casting. Si la niche n'a aucune voix, lance `generate-batch` avec 6 voix Gemini contrastées par défaut (max 10 si demandé) en `purpose: audition`, `style: ""`, `masteringProfile: documentary_warm`, puis fais valider humainement avant `full_narration`. Sinon, 1-2 prises de calibration sur la voix verrouillée.

## Procédure détaillée

# Direction de voix humaine

## Écrire pour l'oreille

Vise environ **150 mots par minute** comme repère de rédaction, pas comme mesure de lecture garantie. Lis les phrases à voix haute : une idée principale par phrase, des noms propres faciles à articuler, des nombres écrits dans leur forme parlée lorsque nécessaire. Les phrases de plus de 32 mots méritent une coupe ou une respiration. Utilise `oralAudit` dans le plan comme diagnostic, puis vérifie le rendu à l'écoute; le score ne remplace jamais le jugement humain.

## Choisir le moteur (hiérarchie officielle)

1. **Gemini 3.8 TTS (`gemini-3.8-flash-tts`) — moteur n°1 par défaut** dès que `editing-studio audio voice status` renvoie `geminiKeyConfigured: true`. Ses voix sont nettement plus naturelles et humaines qu'Edge TTS. Les chaînes publiques Track Content disposent d'une autorisation permanente (`userAuthorization: "permission-explicite"`) sur le Free Tier AI Studio (`0 €`). Ne présume jamais qu'une requête est gratuite si Google indique une facturation ou un Tier 1. Pour un script client confidentiel non publié, avertis l'utilisateur avant envoi.
2. **Edge TTS — moteur n°2 (repli explicite uniquement)** : uniquement si aucune clé Gemini n'est configurée, si le quota Free Tier est épuisé (`HTTP 429` bloquant après `batch-resume`), ou sur demande explicite. Voix par défaut FR : `fr-FR-VivienneMultilingualNeural` (`female`, `isDefault: true`). Attention : `edge-tts-local` est un wrapper local gratuit sans clé API, **pas** une synthèse hors ligne (le texte transite par `speech.platform.bing.com`).
- Le clonage `replicated` reste différé et bloqué. N'utilise jamais `texttospeech.googleapis.com`.

## Top Voix par Niche (≤ 5 Gemini + Secours Edge)

Chaque niche (chaîne) garde son propre casting : au plus **5 recettes Gemini** classées (`#1` = voix par défaut) et **1 secours Edge TTS**, hors plafond. Une recette fige moteur, modèle, mode, voix, style, mastering et traitement des silences.

**Règle avant toute audition** : lire `editing-studio audio voice status` (`activeChannelId`, `channelVoicePrimary`, `channelVoiceFallback`) ou `editing-studio audio voice niche-voices list [--channel-id ID]`. Si `#1` existe, l'utiliser par défaut : **ne pas gaspiller 6 auditions**. Le casting à 6 voix ne sert qu'aux niches vides ou sur demande de l'utilisateur. Vérifie que la niche listée est bien celle du projet : la chaîne active est partagée entre sessions.

- `niche-voices save <request.json>` : saisie directe (`role`, `provider`, `voiceId`, `secondaryVoiceId`, `mode`…) ou `fromSessionId`, avec `channelId`, `makeDefault`, `replacePresetId`.
- `niche-voices rank <preset-id> --rank <1..5>` et `niche-voices delete <preset-id>`.
- Top plein : `channel_voice_limit_reached` ; ne remplacer une entrée qu'avec l'accord de l'utilisateur.
- Les voix Edge Henri, Éloïse, Fabrice et Gérard sont refusées.

## Protocole Gemini 3.8 sans dérive

Commence par le style vide (**Naturel pur**). Si une direction est réellement nécessaire, ajoute une consigne courte et constante de 3 à 6 mots en anglais; évite les consignes longues et les mots comme `quiet`, `flat`, `monotone`, `careful` ou `no rush`. Le protocole du moteur filtre les anciennes didascalies entre crochets et les balises non prises en charge. Pour le Duo, écris les préfixes `Locuteur 1:` / `Locuteur 2:` sur des lignes dédiées : les préfixes sont retirés avant synthèse et les métadonnées identifient le locuteur.

## Audition obligatoire avant narration complète (2 régimes)

1. Vérifie d'abord `editing-studio audio voice status` (`geminiKeyConfigured`, `activeChannelVoiceId`) puis exécute **`plan`** sur un **Hook de 15 à 20 secondes (~40–45 mots parlés en français)** pour examiner `oralAudit` et `estimatedDurationSec`.
2. **Niche sans `#1` (`channelVoicePrimary` vide et `activeChannelVoiceId == null`)** : lance **`generate-batch`** en **`gemini-3.8-flash-tts`**, `purpose: "audition"`, `masteringProfile: "documentary_warm"` (défaut), `style: ""`, `skipDuplicates: true`, avec **6 voix Gemini contrastées par défaut** (extensible jusqu'à **10 voix max** si demandé). Présente un tableau comparatif (voix, genre, registre, durée, `oralAudit`) pour écoute dans **Studio → Audio → Voix**, puis enregistre la prise retenue en `#1` de la niche (`niche-voices save` avec `fromSessionId` et `makeDefault: true`).
3. **Niche avec `#1` (ou `activeChannelVoiceId != null`)** : génère **1 à 2 prises de calibration** sur la voix verrouillée (`Naturel pur` vs 1 consigne courte 3–6 mots en anglais si utile).
4. Écoute / validation humaine obligatoire avant `purpose: "full_narration"` avec la même direction validée. Garde chaque prise candidate en attente d'une validation humaine avant insertion éditoriale.

## Mastering et retouche

Choisis `masteringProfile` explicitement lorsqu'un rendu l'exige; `documentary_warm` est le défaut.

- `documentary_warm` : narration documentaire chaleureuse, présence douce et compression modérée.
- `podcast_close` : voix plus proche et dense, utile pour une conversation ou un récit intime.
- `clean_broadcast` : traitement léger pour une source déjà équilibrée.
- `raw` : aucun EQ, compression, tapis de room tone ni normalisation forcée; seuls les traitements de silence demandés restent actifs.

Après écoute, corrige chirurgicalement le segment qui pose problème, puis compare-le au contexte avant de remplacer la prise. Ne régénère pas toute une narration pour une faute isolée. Les réglages de traitement ne réparent ni une phrase confuse ni une mauvaise prononciation source.

## Dialogue à deux voix

Pour un script Duo (`Locuteur 1:` / `Locuteur 2:`), écrire d'abord le texte avec le skill **`duo_dialogue_script`** (section `text_motion`) : architecture par niche, tours asymétriques et Hook Duo court.
