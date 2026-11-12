# Spécification — suppression de clip verrouillé

## Tâche et résultat

Depuis **Montage vidéo**, l’utilisateur sélectionne un clip (texte, audio, image ou vidéo) et demande **Supprimer** avec la corbeille ou la touche Suppr. Le clip sélectionné est retiré même si sa piste est verrouillée. Les règles déjà en place pour l’aimant et le raccordement restent appliquées. **Ctrl+Z** restaure le clip et son contexte.

## Comportement à préserver

- Le verrou de piste continue de bloquer déplacement, rognage, coupe et autres transformations.
- Le mode lecture seule continue de bloquer toute écriture.
- La sélection multiple reste une opération groupée et annulable.
- Les suppressions du clip et le nettoyage de ses références restent dans le domaine `TimelineEdit`; aucun chemin parallèle de persistance n’est ajouté.
- Les commandes « Supprimer à gauche/droite » restent soumises aux préconditions de coupe, puisqu’elles scindent le clip avant suppression.

## Contrôle visible

- Réutiliser la corbeille `timeline-delete` existante. Elle est activée lorsqu’un clip valide est sélectionné et que le montage n’est pas en lecture seule, sans condition sur le verrou de piste.
- Son aide précise que la suppression fonctionne aussi sur une piste verrouillée.
- Ne pas déplacer le bouton, changer son icône, ajouter une confirmation ou modifier les dimensions de la barre.

## Critères de revue

1. Un clip sur piste verrouillée peut être supprimé par `remove_selected()` et le bouton est activé.
2. L’annulation restaure le clip et conserve son verrouillage.
3. Les éditions autres que la suppression restent bloquées sur les pistes verrouillées.
4. Aucun clic n’est envoyé au projet utilisateur ouvert pour reproduire le défaut; le scénario est exercé sur une fixture synthétique.
