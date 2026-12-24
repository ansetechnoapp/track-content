<!-- source: track-content-desktop · section: text_motion · skill_id: audio_expressive_tags -->

# Balises Audio Expressives

Prépare des narrations expressives avec les formats documentés pour le moteur vocal choisi; n'insère pas de balises universelles.

## Intention

Adapter ponctuation, consigne de style et marqueurs vocaux au parcours TTS réel de Track Content, en préservant le texte et en évitant les syntaxes qui seraient prononcées comme des mots.

## Quand utiliser

Préparation d'une narration pour Edge TTS, Gemini TTS ou un autre moteur identifié; relief vocal, rythme, prononciation ou balises ponctuelles.

## Quand ne pas utiliser

Ne pas utiliser pour le mixage audio ou la normalisation LUFS (utiliser audio_normalization_lufs ou audio_ducking_auto).

## Commande CLI

```text
track-content-desktop --compact editing-studio text-audio
track-content-desktop --compact editing-studio skills show text_motion audio_expressive_tags
```

## Consigne agent

Applique le skill « Balises Audio Expressives » en identifiant d'abord le moteur et le modèle visés. Pour Edge TTS, garde le texte sans balise ni SSML; guide le rythme par la ponctuation et les paragraphes. Pour Gemini TTS 3.8, laisse le style vide par défaut ou utilise une consigne courte séparée; n'utilise que les 12 balises Gemini officielles listées ici. oralizer.rs nettoie les didascalies entre crochets, filtre les balises inconnues et protège les deux moteurs contre les syntaxes incompatibles. N'ajoute pas de transcription phonétique entre barres obliques. Préserve les faits, noms et texte parlé; fais écouter l'audition avant la narration complète.

## Procédure détaillée

# Skill Audio & Texte : Expressivité adaptée au moteur

## Intention

Préparer une narration vivante et claire sans ajouter au texte des marques que le moteur pourrait prononcer. Le `oralizer.rs` du Voice Studio nettoie automatiquement le Markdown, les anciennes didascalies entre crochets et les balises non compatibles avant synthèse. Cette préparation ne remplace pas l'écoute du rendu.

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

- Laisser la consigne de style vide pour **Naturel pur**. Si nécessaire, employer 3 à 6 mots anglais constants; le plan signale les styles de plus de 140 caractères et certains termes qui risquent de figer la voix.
- Pour des événements ponctuels, n'utiliser que les 12 balises inline Gemini officielles : <short pause>, <long pause>, <breath>, <heavy breath>, <exhales>, <sigh>, <laugh>, <chuckle>, <cough>, <gasp>, <pant>, <throat-clearing>.
- Le texte est la transcription à prononcer. Les indications scéniques en prose peuvent être lues; n’y mettre que le texte et les balises inline compatibles.
- Les crochets legacy sont convertis pour les pauses reconnues et les autres didascalies sont supprimées. Les balises inconnues ou SSML sont retirées; ne pas en dépendre.
- Garder style, texte et balises cohérents. Écouter le Hook d'environ 20 secondes et obtenir une validation humaine avant la narration complète.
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

## Prévol d’une narration longue ou à deux voix

Pour une narration complète ou un script marqué à deux voix, la préparation du texte doit aussi prévenir les erreurs de découpage et les relances inutiles :

- Avant le premier appel TTS, produire un aperçu déterministe de la segmentation : nombre de segments, voix de chaque segment, nombre de mots minimum/maximum, fins de phrases et fragments courts. Si le script n’offre pas d’aperçu sans synthèse, l’ajouter avant le prochain long rendu.
- Garder les limites de segment sur des fins de phrase ou des coupures de proposition naturelles. Ne pas découper une longue phrase en tranches fixes de mots sans examiner les morceaux; fusionner un fragment final court avec la proposition voisine si le texte reste naturel et respecte le plafond du moteur.
- Conserver le texte parlé exact pendant le découpage. Inclure la version de la segmentation dans la clé de cache afin que les reçus d’une ancienne segmentation ne soient pas confondus avec la nouvelle.
- En cas d’erreur TTS, appliquer la politique de reprise et de fournisseur définie dans la politique Voix de synthèse; diagnostiquer ensuite le segment précis avant toute reprise, préserver les segments valides en cache et éviter de relancer la piste entière sans correction.
- Pour les WordBoundary partiels, les sous-titres, l’écoute, le statut d’attente et l’insertion dans la timeline, suivre les règles de sortie dans la politique Voix de synthèse. Ne pas déduire une synchronisation mot à mot du seul fait que le MP3 est valide.

Le parcours actif, les propriétaires des règles Edge TTS et les commandes de génération sont documentés dans [la politique Voix de synthèse](../../../../memory/agents/03-video-capcut-medias.md) et [le guide de production audio](../../../../tools/video-production/README.md#generer-une-narration-edge-tts-dans-montage-video). Garder ces sources comme autorité si le parcours du logiciel évolue.

Voir aussi [Microsoft Learn — prononciation, phoneme et say-as](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/speech-synthesis-markup-pronunciation) (Azure Speech uniquement).
