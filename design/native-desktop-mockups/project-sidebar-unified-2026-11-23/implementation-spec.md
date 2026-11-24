# Spécification — Sidebar Projets unifiée

## Éléments et géométrie

- Panneau global gauche : conserver le sélecteur d’espace, les actions d’en-tête, les vues du Studio et leur ordre actuels.
- Section Projets : actifs triés par ID de dossier, suivis de la section **Archivés (N)** repliable. Le filtre existant s’applique aux deux listes.
- Ligne projet : 28 points de haut, pleine largeur du contenu. Point d’état à `left + 11`, rayon 2,5; ID à `left + 18`, monospace 11 px; titre à `left + 75`, 12 px et tronqué avant la zone réservée au kebab; kebab 22 × 22 points placé à droite.
- État du point : accent cyan `#00C1CD` si `link_status == verified`; orange `#E5A93C` si la liaison est présente mais non vérifiée; gris muet `#9199A1` si archivé ou sans liaison. L’état actif de la ligne garde sa capsule de sélection et son liseré, donc la couleur du point n’est jamais le seul signal.
- Le kebab utilise trois cercles peints à `y = -4, 0, +4`, rayon 1,25. Il apparaît au survol, si la ligne est active ou si le menu est ouvert.

## Interactions

| Déclencheur | Résultat |
|---|---|
| Clic principal sur une ligne active différente | Valide l’identité via `try_activate_project_identity`, puis ouvre le Studio. |
| Clic principal sur le kebab | Ouvre le menu du projet sans activer la ligne. |
| Clic droit sur la ligne | Ouvre le même menu, sans activer la ligne. |
| **Ouvrir dans le Studio** | Active le projet puis ouvre/focalise `Screen::EditingStudio`; l’entrée est désactivée pour le projet déjà actif ou archivé. |
| **Ouvrir le dossier local** | Ouvre `project/<folder_id>` avec `explorer.exe` après validation du dossier numérique canonique. |
| **Médias du projet** | Définit le projet de la galerie globale sans forcer `Screen::Projects`. |
| **Dossier & Prompts** | Affiche le dock droit sur `RightPanelTab::Dossier` et charge le dossier numérique sélectionné. |
| Liaison CapCut / Copier le projectId | État CapCut en lecture seule; copie explicite du `projectId` au presse-papiers. |
| **Archiver / Désarchiver** | Désactivé avec une explication tant qu’aucun coordinateur canonique ne peut modifier `project/`, Studio/D1 et les projections ensemble. |
| Clic sur l’icône Dossier du rail 76 px | Panneau fermé : ouvrir et épingler. Panneau ouvert : fermer. Le centre reste sur son écran courant. L’icône est sélectionnée tant que le panneau est ouvert. |
| **Nouveau projet complet…** | Ouvre la modale existante en deux étapes, disponible depuis n’importe quel écran central. |

## États et erreurs

- Liste vide : garder l’état vide et le champ de recherche actuels.
- Recherche : filtrer dossier et titre, en minuscules comme actuellement; une section archivés sans résultat n’est pas dessinée.
- Activation refusée : préserver le projet actif et exposer l’erreur existante dans la coque.
- Dossier canonique absent, non numérique ou illisible : ne pas lancer Explorer; exposer l’erreur dans la coque.
- Galerie et modale ouvertes globalement; leur fermeture garde les écrans centraux et l’état des autres projets inchangés.
- L’archivage reste bloqué à l’UI et au handler; aucune écriture SQLite de l’identité n’est autorisée.

## Viewports et évaluation

Les propositions sont à 1920 × 1028 points, `pixels_per_point: 1`, sur la capture live de référence. La ligne conserve la même géométrie dans le viewport compact; le défilement appartient à la liste des projets. À revoir post-build à 980 × 680, panneau droit visible puis masqué, avec titres longs et menu ouvert près des bords.

Le code doit garder les cibles de clic séparées : réponse de ligne et réponse kebab distinctes. Le focus clavier, l’ouverture au clic droit, le menu ancré et le rognage du popup restent des propriétés de runtime à vérifier, pas des faits établis par l’image.
