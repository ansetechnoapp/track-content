# Pistes automatiques au dépôt — proposition et implémentation

## État et fichiers

La proposition visuelle est basée sur la capture utilisateur et comparée au code source. La capture utilisateur est accessible, copiée ici, et mesure 1919 × 1010. Son identifiant de build reste inconnu. Le snapshot live joint montre l’onglet **Timeline**, pas la vue **Montage vidéo** de la capture; son build est lui aussi inconnu. Le panneau ciblé n’a donc pas pu être comparé à une capture live du build exact.

- [État pendant le glisser](drag-state.png) : la rangée de création sous les pistes est ciblée; le clip fantôme reprend le feedback déjà utilisé sur une rangée existante.
- [État après dépôt](proposal.png) : la nouvelle piste générique et le clip sont persistés.
- [Spécification](implementation-spec.md) : faits source, écarts capture/code et seul comportement à ajouter.
- [Capture utilisateur](user-capture.png) et [snapshot live complémentaire](live-timeline-view.png).

`render-proposal.mjs` régénère les deux SVG. Les PNG sont ensuite obtenus avec `magick -density 96 proposal.svg proposal.png` et `magick -density 96 drag-state.svg drag-state.png`.

Les deux images d’état gardent le contexte de la capture utilisateur et remplacent les commandes d’en-tête de cette capture par l’état courant du code. Le bouton **＋ Piste** montré dans l’en-tête et dans la barre de timeline est déjà présent dans la source; il est conservé. La maquette n’ajoute aucun bouton. Elle représente seulement la nouvelle rangée de dépôt, le clip fantôme et l’état commis.

![État après dépôt : une piste et son clip ont été créés](proposal.png)

![État pendant le glisser : rangée de création ciblée et aperçu du clip](drag-state.png)

## Lecture rapide

Le code possède déjà le modèle multi-pistes, le rendu des rangées `Composition.tracks`, le glisser de cartes Médias, leur surlignage quand le pointeur est au-dessus d’une rangée, le clip fantôme et le dépôt sur une rangée existante. Le comportement ajouté reconnaît une cible sous la dernière rangée, y affiche le même aperçu, puis crée une piste et y insère le clip correspondant à l’asset comme une opération undo unique. La vidéo démarre à l’instant du pointeur, calé à l’image, sans décalage dû aux clips d’autres pistes.

Le modèle limite déjà la composition à 32 pistes. Si la rangée ajoutée sort de la zone verticale, la timeline doit la faire défiler à l’écran et la garder visible après le dépôt.

Le code actuel affiche un **＋ Piste** dans l’en-tête et dans la barre timeline; la capture utilisateur affiche plutôt **+ Texte**, **+ Audio** et **+ Vidéo…** dans son en-tête. L’identité du build de la capture ne permet pas de trancher cet écart. La maquette montre les commandes existantes du code et conserve le reste de la capture comme contexte provisoire.

## Implémentation — 26 octobre 2026

La maquette montre un dépôt vidéo, comme dans la capture utilisateur. Le code ajoute une rangée de dépôt pour les médias de **Médias** (vidéo, image ou audio), avec fantôme sous le pointeur et piste+clip créés dans un seul snapshot undo. Les rangées défilent verticalement quand leur hauteur minimale dépasse le viewport; garder le pointeur au bord inférieur pendant le glisser révèle la rangée de création. La règle reste fixe et le zoom garde le temps du pointeur et l’étendue visible si le média prolonge la composition. Le placement vidéo sur une piste existante ne tient compte que des collisions de cette piste; les chevauchements entre pistes sont conservés pour l’aperçu et le rendu, où la piste de plus grand index est visible au premier plan.

La limite préexistante du modèle reste de 32 pistes. Aucun bouton supplémentaire n’est ajouté. L’audit runtime corrige le déplacement cumulatif au relâchement, aligne l’export sur le schéma v3, conserve les collisions vidéo par piste et fait respecter l’ordre des pistes dans l’aperçu/rendu. Les vérifications du 27 octobre ajoutent le refus des transferts sans place, les contrôles de groupe vidéo, la garde de piste obsolète et une durée minimale d’une image au rognage. Le build courant et les tests ciblés passent. La [preuve native](audit-evidence/README.md) montre sur le build courant un texte glissé sur la rangée vidéo, puis l’état restauré par annulation.

## Vérification visuelle et limites

Les PNG `proposal.png` et `drag-state.png` ont été rendus depuis les SVG autonomes et inspectés visuellement à 1919 × 1010. Leur contexte est comparé à la capture utilisateur. Les captures r46–r48 du [dossier de preuve](audit-evidence/README.md) proviennent du même build final et de la composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, à 1280 × 820 points. Elles prouvent le déplacement d’un texte vers une rangée déjà occupée par une vidéo, puis l’annulation qui restaure la rangée d’origine.

Le dépôt d’un média depuis **Médias** vers une nouvelle rangée, le scroll automatique et la transaction undo qui crée une piste n’ont pas été exercés en fenêtre. Le code traite les médias vidéo, image et audio; l’essai live couvre vidéo et texte. Le lecteur vidéo reste noir dans cette session, donc le décodage média n’est pas validé. Les 23 tests Rust ciblés et 5 tests Node passent; le build natif courant réussit.
