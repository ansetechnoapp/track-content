---
name: audio-expressive-tags
description: Enrichir, formater et adapter les textes de narration avec des balises audio expressives ([rires], [soupir], [chuchotement], [pause], etc.) selon la demande utilisateur pour rendre les voix off vivantes et incarnées dans Track Content.
---

# Skill Texte & Voix : Balises Audio Expressives (Audio Tags)

Skill de direction d'acteur et d'expressivité vocale pour le logiciel Track Content, accessible dans **Studio de montage → Texte → Skills → Texte & Voix**. Ce skill appartient au panneau **Texte**.

## Rôle et intention artistique

Ce skill transforme les textes bruts ou descriptifs en **partitions vocales expressives** avant leur passage dans les moteurs de voix off (ex. VoiceBooking, ElevenLabs ou tout autre générateur TTS) :
* Donner du relief, de la personnalité et de l'émotion à une réplique ou une narration.
* Injecter des réactions humaines naturelles : rires, respirations, soupirs, chuchotements, silences dramatiques.
* Maîtriser le rythme et les micro-pauses sans altérer le sens factuel du script.

---

## Règle fondamentale : Adaptabilité à la demande de l'utilisateur

L'agent adapte les balises et leur dosage **en fonction stricte de la demande formulée par l'utilisateur** :

### 1. Formats de syntaxe selon le moteur ou l'usage

1. **Crochets français directs (défaut)** :
   * Exemples : `[rires]`, `[soupir]`, `[chuchotement]`, `[silence]`, `[pause: 0.8s]`, `[ton grave]`, `[hésitation]`, `[sourire]`.
   * Usage : Moteurs de synthèse modernes capables d'interpréter des audio tags en langage naturel.
2. **Crochets anglais (ElevenLabs / Audio Prompt)** :
   * Exemples : `[laughter]`, `[sigh]`, `[whisper]`, `[clears throat]`, `[gasp]`, `[pause: 1s]`, `[applause]`.
   * Usage : Moteurs internationaux ou modèles d'invite vocale réclamant les tags en anglais.
3. **Format SSML standard** :
   * Exemples : `<break time="750ms"/>`, `<emphasis level="strong">`, `<prosody rate="medium">`.
   * Usage : Moteurs basés sur le standard W3C SSML.
4. **Ponctuation expressive (TTS stricts sans balises, ex. VoiceBooking)** :
   * Exemples : Points de suspension `...`, tirets `—`, points d'exclamation, découpe cadencée en phrases courtes.
   * Usage : Moteurs gratuits ou stricts (comme VoiceBooking avec consigne *« Effacer les effets »*) où les balises textuelles risquent d'être lues littéralement ou de générer une erreur.

### 2. Dosage émotionnel selon l'intention dramatique

* **Ambiance sobre / Enquête / Faits froids** (ex. affaire criminelle Chevaline) : privilégier les respirations, les silences pesants et le ton grave.
* **Storytelling / Réseaux sociaux** : dynamiser avec des relances, des sourires vocaux et des suspensions.
* **Humour / Sketch / Fiction** : assumer les rires francs, les exclamations et les hésitations complices.

---

## Procédure opératoire pour l'agent

1. **Localisation du texte cible** :
   * Extraire le texte du **Passage sélectionné** dans la timeline (`passage.text`) ou du script source global.
   * Noter les repères temporels (`start_us` → `end_us`) pour calibrer le nombre de pauses dans la durée allouée.
2. **Génération du texte balisé** :
   * Conserver l'intégrité de l'information et des noms propres.
   * Insérer les balises aux articulations naturelles du discours (respirations avant une révélation, pauses après un chiffre clé).
3. **Livraison et intégration** :
   * Proposer le texte balisé à l'utilisateur ou l'injecter dans la composition active selon la consigne.
   * Si l'utilisateur demande aussi une génération vocale, poursuivre dans la fenêtre propriétaire du moteur choisi et suivre son skill dédié.
