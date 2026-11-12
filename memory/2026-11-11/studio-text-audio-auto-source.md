# Interprétation initiale rejetée — synchronisation Texte & audio — 11 novembre 2026

> **Correction du 12 novembre :** cette première interprétation était erronée. Elle a confondu le champ **Script** avec la rangée **Passages** et l’a rendu en lecture seule. L’utilisateur a confirmé que les textes doivent rester sur leurs pistes et à leurs timecodes. Le comportement corrigé et actuel est décrit dans [Script modifiable synchronisé aux clips existants](../2026-11-12/studio-text-script-editable-sync.md).

## Capture et constat initiaux

Les captures utilisateur montraient l’onglet **Texte**, le sélecteur **Source du script**, le script vide en mode manuel, cinq passages et des clips texte et voix répartis dans la timeline. Le binaire de la capture n’était pas identifié. Le code savait déjà agréger des clips texte pour créer des `TextPassage`, ce qui a conduit à tort à proposer de déplacer cette agrégation sur la rangée **Passages**.

## Erreur de compréhension

La proposition du 11 novembre retirait le sélecteur, mais associait automatiquement tous les `TextClip` aux `TextPassage` et affichait **Script** en lecture seule. L’utilisateur n’avait demandé ni cette conversion vers les passages, ni un champ non modifiable. La maquette `proposed-screen.png` de cette première version présentait donc un comportement incorrect; elle a été conservée comme exploration rejetée et remplacée par une proposition corrigée.

La cause était d’avoir réutilisé `passage_source_track_id` et `sync_text_audio_from_source_track` comme si le script et les passages représentaient le même état. Ils sont distincts : le script est une projection modifiable des textes de clips; les passages restent leurs propres éléments.

## Leçon

Quand l’utilisateur demande une synchronisation « sur les pistes existantes », conserver l’identité, la piste, le timecode et la durée de chaque élément. Ne pas interpréter cela comme une conversion vers la rangée **Passages**. Les éditions du champ global doivent modifier uniquement le texte du clip correspondant; la modification du nombre ou du minutage des clips appartient à la timeline.

La compilation et la vérification effectuées le 11 novembre concernaient cette implémentation erronée; elles ne valident pas la correction du 12 novembre.
