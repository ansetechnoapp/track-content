# Skill Audio & Texte : Balises Audio Expressives (Audio Tags)

## Intention artistique & fonctionnelle

Ce skill permet de transformer un texte de narration brut, plat ou linéaire en une **partition vocale vivante, incarnée et expressive** prête pour la synthèse vocale (Text-to-Speech / Voix off).

Plutôt qu'une diction monotone de robot, le skill injecte des **balises audio (audio tags)** d'intonation, d'émotion, de respiration et de silences cadencés qui guident le moteur de voix comme un véritable comédien en studio d'enregistrement :
* **Réactions physiologiques et humaines** : rires, sourires dans la voix, soupirs, chuchotements, reprises de souffle.
* **Maîtrise du tempo et des silences** : micro-pauses de réflexion, silences dramatiques, accélérations ou ralentissements.
* **Intentions d'acteur** : passage d'un ton mystérieux à un choc brutal, ironie, confidence ou solennité.

---

## Règle d'or : Adaptabilité totale selon la demande de l'utilisateur

Le skill ne plaque pas une formule rigide ; il **s'adapte dynamiquement** aux indications transmises par l'utilisateur (style, moteur vocal ciblé, langue et niveau d'expressivité).

### 1. Formats de balises pris en charge

| Format cible | Exemples de balises | Usage recommandé |
|---|---|---|
| **Crochets français (défaut)** | `[rires]`, `[soupir]`, `[chuchotement]`, `[pause: 0.8s]`, `[silence]`, `[ton grave]`, `[hésitation]` | Moteurs TTS modernes acceptant les invites audio directes en français. |
| **Crochets anglais (ElevenLabs / Audio Prompt)** | `[laughter]`, `[sigh]`, `[whisper]`, `[clears throat]`, `[gasp]`, `[pause]`, `[applause]` | Voix multilingues ou moteurs nécessitant la convention de tags anglaise. |
| **SSML standard** | `<break time="800ms"/>`, `<emphasis level="strong">`, `<prosody pitch="+5%">` | Moteurs de synthèse vocale stricts basés sur le standard W3C SSML. |
| **Ponctuation expressive (VoiceBooking / TTS sans balises)** | Points de suspension `...`, tirets cadencés `—`, exclamations, découpe en micro-phrases | Moteurs n'acceptant pas de balises dans l'éditeur (ex. consigne *« Effacer les effets »* de VoiceBooking). |

### 2. Niveaux d'intensité et dosage

L'agent adapte le dosage selon la consigne ou le genre du projet :
1. **Subtil / Documentaire (ex. Affaire criminelle, enquête)** :
   * Accent mis sur les silences pesants, les respirations et le ton grave.
   * Pas de rires superflus ; pauses millimétrées aux moments charnières.
2. **Storytelling / Réseaux sociaux (ex. YouTube, TikTok, Reels)** :
   * Relances régulières, sourires vocaux, étonnements, suspensions avant révélation.
3. **Comédie / Sketch / Doublage de personnage** :
   * Déploiement complet des bruitages physiologiques (`[rires]`, `[soupir]`, `[toux]`, `[chuchotement]`).

---

## Exemples concrets Avant / Après

### Exemple 1 : Récit d'enquête (Tension & Faits froids)
* **Texte brut** :
  > « 05/09/2012 15:54. Parking du Martinet. Combe d'Ire, Chevaline. 25 douilles, 4 victimes, arme du crime : Luger P06. »
* **Texte enrichi avec balises expressives** :
  > « 5 septembre 2012... [pause: 0.6s] 15 heures 54. [ton grave] Parking du Martinet, Combe d'Ire, Chevaline. [soupir] Vingt-cinq douilles au sol. [pause: 0.5s] Quatre victimes. [silence] L'arme du crime ? [pause: 0.4s] Un Luger P06. »

### Exemple 2 : Révélation ou confidence (Expressif & Vivant)
* **Texte brut** :
  > « Je vous assure que personne ne s'y attendait vraiment, mais la suite a tout changé. »
* **Texte enrichi avec balises expressives** :
  > « Je vous assure... [rires] absolument personne ne s'y attendait ! [pause: 0.5s] [chuchotement] Mais ce qui est arrivé ensuite... a tout fait basculer. »

---

## Protocole pour l'agent dans Track Content

1. **Identifier le texte cible** :
   * Si un **Passage** est sélectionné dans la timeline : travailler prioritairement sur le texte du passage tout en gardant en tête sa durée impartie (`dur_s`).
   * Si une demande porte sur le **Script source** : analyser la scène globale et enrichir le script sans en altérer la structure factuelle.
2. **Appliquer les instructions de l'utilisateur** :
   * Repérer si l'utilisateur précise un ton particulier (ex. *"rends ça sarcastique"*, *"ajoute des rires et des pauses"*, *"fais un ton mystérieux"*).
   * Adapter la langue des balises si demandé (français ou anglais).
3. **Fournir le texte balisé** :
   * Renvoyer le texte prêt à l'emploi ou l'insérer directement dans le passage de la composition selon le mode d'intervention demandé.
4. **Passerelle vers la voix off** :
   * Préparer la transition vers la génération de voix off (ex. skill `voicebooking_voiceover` ou moteur audio externe).
   * Si le moteur de génération ne tolère pas les balises textuelles brutes, avertir l'utilisateur ou fournir la version balisée ET la version rythmée par ponctuation.
