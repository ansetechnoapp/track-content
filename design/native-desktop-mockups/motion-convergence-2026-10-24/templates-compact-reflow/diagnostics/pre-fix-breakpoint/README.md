# Diagnostic — transition compacte trop précoce

Ces captures proviennent d’une vérification intermédiaire du bundle `45c89a2da930cfb67fc3e6404e781d7cb224269bbf71aa83815578667d9dd60f`, avant le correctif du seuil de l’éditeur.

- [Panneau autour de 750 pt](just-below-760-pane-bundle-45c89a.png) : l’éditeur s’empile, mais les contrôles du storyboard gardent très peu de place.
- [Panneau autour de 780 pt](just-above-760-pane-bundle-45c89a.png) : le seuil des contrôles était franchi; le code basculait aussitôt en deux colonnes. La colonne storyboard comprimait ses actions et le recadrage n’était plus visible dans la première ligne.

Cette inspection a conduit à séparer trois contraintes : les contrôles catalogue redeviennent horizontaux à 760 pt, le corps de l’éditeur ne passe en deux colonnes qu’à 1040 pt, et les commandes de slot se replient si leur colonne fait moins de 600 pt. Ces images documentent le défaut intermédiaire; elles ne font pas partie des captures finales.
