# Skill Audio & Texte : Expressivité adaptée au moteur

## Intention

Préparer une narration vivante et claire sans ajouter au texte des marques que le moteur pourrait prononcer. Cette fiche est un guide de rédaction; les balises ne sont pas automatiquement converties en commandes par Track Content.

## Choisir le format selon le moteur

### Microsoft Edge TTS du Studio

Le bouton TTS du Studio utilise edge-tts. Le paquet échappe le texte et génère son propre SSML avec la voix et une prosodie globale. Il ne prend pas en charge le SSML personnalisé.

- Garder le texte sans balises d’acteur : pas de [rires], [soupir], [chuchotement], [pause: 0.8s], <break> ou <prosody>.
- Régler cadence, tonalité et volume dans le modal. Les graves, la présence et la brillance sont des réglages audio après synthèse.
- Pour le rythme, préférer une ponctuation naturelle, des phrases courtes et des paragraphes. Ces signes suggèrent une prosodie; ils ne fixent pas un silence à la milliseconde.
- Si un nom, un chiffre ou une date est mal prononcé, réécrire le passage dans sa forme orale et l’essayer sur un court extrait. say-as et phoneme appartiennent au SSML Azure Speech, pas à ce chemin Edge TTS.

Microsoft Azure Speech possède une documentation SSML distincte : break pour les pauses, prosody pour cadence/ton/volume, say-as ou phoneme pour la prononciation, et mstts:express-as pour certains styles selon la voix. Ces balises ne sont utilisables que si l’API Azure Speech est réellement sélectionnée.

### Google Gemini TTS 3.8

La modale Gemini du Studio propose Flash et Flash-Lite 3.8. Elle transmet séparément le texte et la consigne de style. Son interface demande la consigne en anglais et la limite à 500 caractères; Google recommande les balises inline anglaises même si le texte est en français.

- Consigne en anglais, 500 caractères maximum dans le modal. Y placer le ton global, l’émotion, la cadence ou une livraison continue : calm, serious, speaking slowly, whispering.
- Pour des événements ponctuels, employer les chevrons et les marqueurs anglais documentés par Google : <sigh>, <laugh>, <cough>, <breath>, <short pause>, <long pause>.
- Le texte est la transcription à prononcer. Les indications scéniques en prose peuvent être lues; n’y mettre que le texte et les balises inline compatibles.
- Les crochets correspondent aux anciens exemples Gemini preview; le chemin 3.8 n’en fait pas la conversion. Ne pas utiliser de SSML.
- Garder style, texte et balises cohérents. Google conseille d’essayer d’abord sans consigne de style, puis d’ajouter une consigne concise si elle apporte un résultat utile. Écouter l’extrait avant de lancer la narration complète.
- La même consigne de style est reprise sur les morceaux automatiques. Pour un changement de ton qui dure, séparer les sections en générations distinctes et vérifier leur raccord.
- Pour insister sur un mot, la ponctuation et une capitalisation modérée sont préférables à une balise inventée. Les balises de bruitages non vocaux ne sont pas recommandées par cette intégration.

### Autres voix

Vérifier la documentation du fournisseur et son skill dédié. Aucun format de balise n’est universel. Ne pas fournir de crochets ou de SSML tant que le moteur ciblé ne les accepte pas explicitement.

## Dosage

- Documentaire ou enquête : voix retenue, phrases faciles à dire, pauses naturelles et accent sur les faits clés. Éviter les soupirs ou rires décoratifs.
- Storytelling : placer les suspensions aux transitions et aux révélations.
- Fiction ou humour : n’ajouter des réactions vocales que si le moteur choisi les produit.

Préserver les faits, les noms et la durée du passage. Une balise ne doit pas remplacer ni déformer le texte.

## Exemple Gemini 3.8

Consigne de style :
~~~text
Calm, serious documentary narration in French, measured pace, clear diction, restrained emphasis.
~~~

Texte :
~~~text
La porte s’ouvre. <short pause> Personne ne répond. <sigh>
~~~

## Sources consultées

- [Google AI — Gemini text-to-speech generation](https://ai.google.dev/gemini-api/docs/speech-generation)
- [edge-tts — limites du SSML personnalisé](https://github.com/rany2/edge-tts#custom-ssml)
- [Microsoft Learn — SSML pour Azure Speech](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/speech-synthesis-markup-structure)
- [Microsoft Learn — phoneme et say-as](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/speech-synthesis-markup-pronunciation)

Le fonctionnement des API et la liste des modèles évoluent; reconsulter la documentation du modèle avant de changer les formats.
