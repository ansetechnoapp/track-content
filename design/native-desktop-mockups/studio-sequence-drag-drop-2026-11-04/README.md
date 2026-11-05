# Glisser-déposer des clips narratifs — 4 novembre 2026

## Demande et tâche

Dans **Studio de montage → Montage vidéo → Séquences**, l’utilisateur doit pouvoir déplacer un rush avec la souris vers une autre piste ou à une autre place dans l’ordre. Le dépôt doit rester réversible et ne doit pas perdre le lien au récit.

## Éléments observés

- La [capture utilisateur](baseline/user-capture.png) montre **ORDRE NARRATIF**, les flèches haut/bas et une timeline multipiste avec **Piste 1–4**. Sa taille est 1919 × 1029 px; l’identité de son build n’est pas fournie.
- Le premier `agent-control status` a observé la session Desktop et la vue **Montage vidéo**, avec le même projet, lecteur 576 × 1024 et viewport 1920 × 1028. La capture non intrusive demandée ensuite a observé **Texte & audio**, donc elle n’est pas présentée comme capture de référence de cette demande.
- Dans le code, les lignes de **Séquences** ne sont que sélectionnables; les flèches appellent `reorder_sequence_clip`. Sur la timeline, un membre narratif peut être réordonné à la souris seulement en mode Calques et uniquement sur sa piste. En vue Montage vidéo, le déplacement horizontal est renvoyé aux flèches et le changement de piste est refusé.

## Proposition pré-code

La [proposition de glissement](mockup/drag-sequence-to-track.png) conserve la page et ses libellés réels. Elle ajoute seulement un aperçu du dépôt : **Piste 2** est surlignée, un fantôme du clip apparaît sous le pointeur, et le trajet relie le rush sélectionné à sa cible. Les flèches restent disponibles.

Comportement proposé :

- Glisser une ligne de **Séquences** vers une autre ligne de cette liste réordonne le récit; glisser vers la timeline permet de choisir une piste et une position relative.
- Un clip narratif déplacé horizontalement au-dessus d’un autre membre est inséré avant ou après celui-ci. Si le rang ne change pas, le clip atteint l’heure demandée en décalant la séquence contiguë; cela rend aussi une séquence d’un seul clip déplaçable. En dehors de la plage de la séquence, le dépôt déplace celle-ci à l’heure visée.
- Le déplacement vertical change la piste du clip tout en gardant son rang narratif. Un seul dépôt peut donc changer son rang et sa piste.
- Un seul dépôt crée une seule entrée d’annulation. Les clips liés suivent le changement de temps selon leur plan; les pistes libres gardent leur position. Les positions restent alignées sur les images et suivent l’aimantation de la timeline.
- Une piste verrouillée, une collision, une cible absente, une composition en lecture seule, une opération en cours, ou un mode de sélection/assemblage spécial refuse le dépôt et laisse les données intactes. Le fantôme passe en rouge pour les collisions. Une piste masquée ou muette reste éditable et conserve son état.
- Les bords du clip continuent à rogner; le centre sert au déplacement. Un clic sans mouvement continue à sélectionner le clip.

## Référence visuelle

La proposition est une superposition déterministe sur la capture utilisateur, réalisée par `mockup/render_proposal.py`; elle ne prétend pas être une capture post-build. Le visuel sert à fixer la cible de feedback, pas à valider le geste. Le code actuel et les libellés ont été comparés directement à la capture. Aucune donnée produit n’a été modifiée.

## Évaluation et état

La hiérarchie et la disposition existantes restent inchangées. Le retour d’accent sur la rangée et le fantôme rendent la cible visible; les flèches donnent encore une voie précise et réversible. L’interface clavier n’est pas modifiée par cette proposition. La capture utilisateur et la proposition ne prouvent pas encore le fonctionnement du nouveau geste; le build et les interactions réelles restent à qualifier.
