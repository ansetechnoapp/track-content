# Spécification — séparer les commandes de la barre de timeline

## Écran et référence

- Écran : Studio natif, barre au-dessus des pistes de la timeline.
- Référence de départ : framebuffer egui réel `actual-native-selection-a-b.png`, 1280 × 820, sur le projet Mirinda. Voir son reçu et son empreinte dans `../agent-context-share-2026-10-28/live-proof/README.md`.
- Proposition : `proposal-native-compact-1280x820.png`. Elle déplace le groupe de droite dans la même capture et n’est pas une preuve d’exécution.

## Répartition

| À gauche | À droite |
|---|---|
| Ajouter, ajouter une piste ou un calque; pointeur; annuler et rétablir; couper; supprimer; supprimer et raccorder; image précédente; position du curseur; image suivante. | Enregistrement micro; aimantation; liaison; réduire le zoom; curseur de zoom; agrandir le zoom; ajuster la durée; partager la sélection. |

Un séparateur vertical marque le début du groupe droit. Les contrôles restent dans le même ordre visuel et de création que dans le code actuel. Le regroupement ne modifie ni les identifiants, les infobulles, les conditions d’activation, les raccourcis, les actions ni l’état du modèle.

## Règle de largeur

La barre garde un seul rang quand il reste au moins 442 points après le groupe gauche : un emplacement de 418 points pour le groupe droit et une séparation minimale de 24 points. Si ce seuil manque, le groupe droit commence sur le rang suivant et se cale au bord droit de la zone disponible. Si la zone elle-même mesure moins de 418 points, les contrôles gardent leur ordre et utilisent le retour à la ligne existant de la barre.

Le seuil est évalué dans la largeur egui réellement disponible; il ne dépend ni de la taille de l’écran ni d’un breakpoint global de fenêtre.

## Invariants visuels et fonctionnels

- Le temps saisi et les pas d’image restent associés au groupe gauche.
- Micro, aimantation, liaison, zoom, ajustement et partage gardent les gestionnaires déjà branchés.
- Le curseur de zoom reste un curseur horizontal et les icônes continuent de suivre les états activé/désactivé/enregistrement.
- La barre ne réduit et ne masque aucune commande pour obtenir la séparation.
- La vérification finale doit comparer l’écran natif après build à la proposition; la maquette seule ne valide pas le rendu, le clavier ou les clics.
