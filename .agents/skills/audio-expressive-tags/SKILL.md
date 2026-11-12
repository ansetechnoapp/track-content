---
name: audio-expressive-tags
description: Préparer des textes de narration expressifs en adaptant ponctuation, balises et consignes au moteur TTS réellement choisi. Distingue Microsoft Edge TTS et Gemini 3.8 TTS dans Track Content.
---

# Skill Texte & Voix : Expressivité adaptée au moteur

Ce skill prépare une partition vocale pour le panneau Studio de montage → Texte → Skills → Texte & Voix. Il conseille sur le texte et les effets vocaux; il ne convertit pas une syntaxe en effets dans le moteur.

## Principe : identifier le moteur avant de baliser

Les crochets, le SSML et les chevrons ne sont pas des formats universels. Vérifier le moteur et, pour Gemini, le modèle. Si le moteur n’est pas connu, conserver un texte parlé simple et donner les intentions en notes séparées plutôt que d’insérer des marqueurs qui risquent d’être lus.

### Microsoft Edge TTS dans Track Content

Le bouton TTS de Track Content utilise le paquet Python edge-tts. Celui-ci échappe le texte puis construit son propre SSML avec une seule voix et une prosodie globale. Il ne laisse pas passer du SSML personnalisé.

- Ne pas insérer [soupir], [rires], [chuchotement], [pause: 0.8s], <break>, <emphasis> ou d’autres balises dans le texte Edge TTS : Track Content et edge-tts ne les convertissent pas en actions vocales.
- Le modal règle la cadence, la tonalité et le volume; il applique aussi des corrections audio de graves, présence et brillance. Ces réglages pilotent le rendu, pas chaque phrase séparément.
- Pour le rythme, utiliser une ponctuation naturelle, des phrases courtes et des paragraphes. Les points de suspension, virgules, tirets et questions suggèrent une prosodie; ils ne garantissent pas une durée de silence exacte.
- Pour un nom, une date, un chiffre ou un sigle mal prononcé, écrire une version facile à dire à voix haute et vérifier sur un extrait. Le chemin Edge actuel n’offre pas les balises Azure say-as ou phoneme.

Microsoft Learn documente SSML, notamment break, prosody, say-as, phoneme et mstts:express-as, pour Azure Speech. La disponibilité varie selon la voix. Azure Speech est un autre chemin que le paquet edge-tts utilisé par le bouton de Track Content; ne pas appliquer ses balises à Edge TTS.

### Google Gemini TTS 3.8 dans Track Content

La modale native propose Gemini 3.8 Flash et Flash-Lite. Elle envoie le texte et une consigne de style distincte; son interface demande une consigne en anglais et la limite à 500 caractères. Google recommande les balises inline anglaises même pour une transcription dans une autre langue.

- Placer le ton, l’émotion, la cadence générale et une livraison continue (calme, lente, chuchotée, sarcastique) dans la consigne de style.
- Réserver les balises inline aux événements vocaux ou pauses ponctuels. Pour les modèles 3.8, employer des chevrons et des balises anglaises, par exemple <sigh>, <laugh>, <cough>, <breath>, <short pause> et <long pause>.
- Le texte est traité comme la transcription à prononcer. Ne pas écrire des indications scéniques ordinaires dans le texte; elles pourraient être prononcées.
- N’utiliser ni les crochets des anciens modèles Gemini preview, ni le SSML dans le parcours Gemini 3.8. Le code actuel transmet le texte tel qu’il est écrit; il ne convertit pas les crochets en chevrons.
- Aligner le texte, la consigne de style et les balises. Google conseille d’essayer d’abord avec un style vide, puis d’ajouter une consigne courte seulement si elle améliore l’interprétation. Écouter un extrait avant la narration complète.
- Une seule consigne de style est appliquée à toute la demande et répétée sur les morceaux automatiques. Pour un changement durable de ton entre deux sections, préparer des générations distinctes et contrôler leur raccord.
- Pour l’emphase, privilégier la ponctuation et la capitalisation modérée du mot important. Les balises de bruitages non vocaux ne sont pas la cible de cette intégration.

### Tout autre moteur

Lire sa documentation et son skill dédié avant de choisir une syntaxe. Utiliser le SSML seulement si l’API effectivement sélectionnée attend du SSML; utiliser des crochets seulement si son modèle les documente. Ne jamais transformer une convention d’un fournisseur en règle générale.

## Dosage artistique

- Enquête ou documentaire : privilégier la diction claire, les pauses naturelles, une retenue stable et une emphase sur les faits clés. Ne pas ajouter de rires ou soupirs sans intention justifiée.
- Storytelling : préparer les relances et suspensions aux transitions importantes; garder les phrases faciles à prononcer.
- Fiction ou humour : utiliser les réactions vocales ponctuelles uniquement dans un moteur qui les prend en charge.

Conserver le sens, les faits, les noms propres et la durée prévue du passage. Une balise ou une consigne ne doit pas masquer le texte ni être prise pour une parole.

## Procédure

1. Repérer le texte cible : passage sélectionné ou script source. Noter sa durée et le moteur réellement visé.
2. Préparer d’abord la version prononçable et rythmiquement claire.
3. Appliquer uniquement les commandes documentées pour ce moteur : texte et réglages Edge; consigne anglaise et balises ponctuelles en chevrons pour Gemini 3.8.
4. Si la syntaxe ou le rendu n’a pas encore été éprouvé, proposer un extrait d’essai et écouter le résultat avant de l’étendre.
5. Renvoyer le texte prêt à l’emploi avec la consigne de style séparée quand le moteur la fournit. Si le moteur est Edge, ne pas insérer de balises non prises en charge.

### Prévol d’une narration longue ou à deux voix

Pour une narration complète ou un script marqué à deux voix, la préparation du texte doit aussi prévenir les erreurs de découpage et les relances inutiles :

- Avant le premier appel TTS, produire un aperçu déterministe de la segmentation : nombre de segments, voix de chaque segment, nombre de mots minimum/maximum, fins de phrases et fragments courts. Si le script n’offre pas d’aperçu sans synthèse, l’ajouter avant le prochain long rendu.
- Garder les limites de segment sur des fins de phrase ou des coupures de proposition naturelles. Ne pas découper une longue phrase en tranches fixes de mots sans examiner les morceaux; fusionner un fragment final court avec la proposition voisine si le texte reste naturel et respecte le plafond du moteur.
- Conserver le texte parlé exact pendant le découpage. Inclure la version de la segmentation dans la clé de cache afin que les reçus d’une ancienne segmentation ne soient pas confondus avec la nouvelle.
- En cas d’erreur TTS, appliquer la politique de reprise et de fournisseur définie dans la politique Voix de synthèse; diagnostiquer ensuite le segment précis avant toute reprise, préserver les segments valides en cache et éviter de relancer la piste entière sans correction.
- Pour les WordBoundary partiels, les sous-titres, l’écoute, le statut d’attente et l’insertion dans la timeline, suivre les règles de sortie dans la politique Voix de synthèse. Ne pas déduire une synchronisation mot à mot du seul fait que le MP3 est valide.

Le parcours actif, les propriétaires des règles Edge TTS et les commandes de génération sont documentés dans [la politique Voix de synthèse](../../../memory/agents/03-video-capcut-medias.md) et [le guide de production audio](../../../tools/video-production/README.md#generer-une-narration-edge-tts-dans-montage-video). Garder ces sources comme autorité si le parcours du logiciel évolue.

## Références

- [Google AI — Gemini text-to-speech generation](https://ai.google.dev/gemini-api/docs/speech-generation)
- [edge-tts — limites du SSML personnalisé et réglages de prosodie](https://github.com/rany2/edge-tts#custom-ssml)
- [Microsoft Learn — SSML pour Azure Speech](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/speech-synthesis-markup-structure)
- [Microsoft Learn — prononciation, phoneme et say-as](https://learn.microsoft.com/en-us/azure/ai-services/speech-service/speech-synthesis-markup-pronunciation)
