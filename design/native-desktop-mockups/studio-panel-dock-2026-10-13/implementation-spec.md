# Spécification — ancrage du panneau dans les deux studios

## État proposé

- Pages : `Studio de montage` et `HyperFrames Studio`.
- Détail montré : commandes de dock extraites de captures natives 1920 × 1080; la zone droite de 640 × 40 px est agrandie 2× pour la revue.
- Le bouton **Panneau à droite** est sélectionné et disponible lorsque le panneau partagé est visible.
- Le bouton **Panneau inférieur** est désactivé dans ces deux pages.
- L’ancrage est temporaire à ces pages : au retour dans l’Atelier/Outils web, la préférence générale de dock reprend sa valeur mémorisée.
- Aucun contenu ni action de l’éditeur n’est modifié par cette proposition.

## Correspondance contrôle–comportement

| Icône | État demandé | Résultat |
|---|---|---|
| Panneau à droite | Sélectionnée et activable | Affiche/masque le panneau partagé à droite; l’orientation effective de ces pages reste à droite. |
| Panneau inférieur | Désactivée | L’utilisateur ne peut pas basculer le panneau partagé en bas depuis ces pages. |

Les captures proposées sont des zooms ciblés de la barre native. La maquette du Studio de montage utilise la capture utilisateur comme référence d’intention; le code et la capture diagnostique courante sont différents sur le contenu central, qui n’est pas dans le périmètre. HyperFrames utilise l’état natif capturé avant modification. Les images complètes pré-modification et leurs limites sont conservées dans `baseline-pre-change/`.
