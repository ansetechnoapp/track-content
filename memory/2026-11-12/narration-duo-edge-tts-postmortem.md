# Génération lente de la narration duo Edge TTS — 12 novembre 2026

## Faits observés

Le master `narration-v2-duo` a été produit à partir de `narration-v2-editorial-pass.txt` : 2 908 mots, 52 répliques, 64 segments, 942,97 s (15 min 42,97 s). Le MP3 a été contrôlé par FFprobe, sa taille et son SHA-256 ont été relevés. L’artefact a été publié en `pending`; le SRT disponible est synchronisé par réplique. Aucun contrôle d’écoute complet n’a été fait par l’agent.

Runs du gestionnaire du 12 novembre (horodatages UTC) :

| Début–fin | Résultat observé |
|---|---|
| 16:38:02–16:43:36 | `NoAudioReceived` sur le segment 73/79, 7 mots, après 4 requêtes Edge au total. |
| 16:45:27–16:46:08 | Nouvelle exécution identique; même segment 73/79 et même erreur. |
| 16:48:09–16:50:40 | Découpage modifié; échec `NoAudioReceived` au segment 63/71, 24 mots. |
| 16:52:05–16:52:48 | Nouvelle limite de 30 mots; échec au segment 59/69, 26 mots. |
| 16:55:09–16:55:09 | Échec immédiat `turnIndex is not defined`, introduit en retirant par erreur l’index de l’itération. |
| 16:55:26–16:58:25 | Segmentation à 75 mots; échec `NoAudioReceived` sur la dernière réplique de 21 mots. |
| 17:00:13–17:01:59 | Succès après séparation de la dernière phrase à une conjonction équilibrée; 64 segments et MP3 publié. |

De la première exécution répertoriée au succès : 23 min 57 s. Les sept exécutions ont cumulé environ 14 min 14 s; environ 9 min 43 s se sont écoulées entre les runs pendant les diagnostics et modifications. La génération finale a duré 1 min 45 s parce que les segments précédents étaient en cache.

## Cause et limites

La cause précise des retours `NoAudioReceived` n’a pas été isolée : le reçu ne distinguait pas une panne réseau transitoire d’un problème lié à la requête. La vérification de santé du service ne suffisait donc pas à expliquer l’échec. Les découpages ont toutefois produit des fragments courts ou coupés dans des phrases; le dernier ajustement a permis la synthèse, sans prouver que le texte seul était la cause.

Causes confirmées de la durée évitable : reprise identique du même segment après le premier échec; quatre requêtes Edge permises par le wrapper alors que la règle du projet n’autorise qu’une seule nouvelle tentative; découpage spécial de 15 mots qui multipliait les segments; et une faute `turnIndex` lors d’une modification intermédiaire. Le cache exact a évité de recalculer les segments réussis. Le défaut `turnIndex` a été corrigé avant le succès.

Statut des voix : les deux auditions Vivienne et Rémy étaient encore `pending` au lancement. Selon le contrat actif du Studio, la synthèse demandée peut être produite et le master complet reste `pending` pour l’écoute/validation de l’utilisateur; l’agent ne l’a ni approuvé ni inséré dans CapCut.

Écart de communication confirmé : après la consigne de ne plus déranger l’utilisateur, plusieurs messages d’avancement ont tout de même été envoyés. Cela n’a pas accéléré la génération et n’aurait pas dû se produire.

## Prévention

- Avant la synthèse, afficher et examiner le nombre de segments, leur longueur et les fins de phrase; garder le découpage par réplique ou phrase et éviter les coupures arbitraires au milieu d’une clause.
- En cas de `NoAudioReceived`, attendre brièvement et ne faire qu’une seule nouvelle tentative. Si elle échoue, arrêter le run et diagnostiquer le service ou la requête; ne pas relancer immédiatement le même segment en boucle. Ne pas basculer automatiquement vers Gemini ou Kokoro.
- Garder la segmentation dans l’empreinte du cache afin qu’une modification de découpage invalide explicitement les anciens indices.
- Faire une vérification syntaxique/dry-run du découpage avant de consommer des requêtes TTS; éviter une modification de boucle qui retire une variable encore utilisée.
- Conserver le SRT par réplique si les WordBoundary ne couvrent pas exactement le texte; publier le master `pending` et réserver son écoute/approbation à l’utilisateur.
- Quand l’utilisateur demande de ne plus recevoir de messages pendant l’exécution, travailler en silence et ne reparler qu’à la livraison ou en cas de blocage nécessitant réellement son action.

## Correction et validation

Le wrapper de `tools/generate-voice-narration-duo.mjs` limite maintenant `NoAudioReceived` à une seule nouvelle tentative, conformément à `memory/agents/03-video-capcut-medias.md`. L’identifiant de segmentation du cache est versionné. Le fichier final a passé le contrôle FFprobe et le registre confirme `pending`; aucun test logiciel n’a été exécuté après cette modification du wrapper.
