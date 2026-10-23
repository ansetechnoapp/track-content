# Barre du navigateur Flow responsive

## Portée

Corriger le chevauchement du groupe Projet cible et des commandes de droite dans le dock Navigateur. La capture utilisateur sert de référence visuelle : la flèche pointe le bouton Médias et le cadre rouge signale la zone serrée; les instructions sont celles du message, pas des annotations elles-mêmes.

## Disposition

- Barre large : garder une rangée, réserver 164 px aux quatre commandes de droite (4 × 32 px avec 3 espacements de 12 px), plus un intervalle de 8 px. Limiter le groupe Projet cible à 280 px. Le nom du projet se tronque avant le bouton Médias, dont la largeur de 64 px est réservée explicitement; laisser aussi 8 px libres au bord de la zone rognée.
- Barre étroite : sous 422 px de largeur intérieure (soit environ 462 px de dock avec les marges actuelles), garder le badge FLOW et Projet cible sur la première rangée; placer les quatre commandes alignées à droite sur une seconde rangée. Hauteur de barre : 96 px.
- Le groupe de projet conserve au moins l’espace requis pour son bouton Médias à 320 px de largeur de dock. Le nom reste tronqué et son infobulle conserve le nom complet.
- Les quatre commandes conservent leur taille de 32 px, leur ordre et leurs actions. Les commandes restent utilisables au clavier et gardent leurs libellés d’accessibilité.

## Maquette pré-code

`responsive-layout.png` montre les états à 512, 390 et 320 px. Les pictogrammes sont schématiques; la grille, les espacements, couleurs, libellés et ordre suivent l’interface existante. Cette maquette précède la modification Rust et n’est pas une capture après compilation.

## Long menu sur téléphone

La demande ne désigne pas un menu mobile particulier. Recommandation à réutiliser sur l’écran mobile concerné : afficher un menu d’actions court dans une feuille basse verticale et défilante; pour une longue liste de choix, ouvrir un sélecteur presque plein écran ou plein écran. Garder son titre, le contexte et la recherche/filtres fixes au-dessus de la liste qui défile; regrouper les entrées, rendre le choix actif évident, conserver l’action principale dans une zone fixe au bas de l’écran avec les marges de sécurité du téléphone, et viser des zones tactiles de 44 à 48 px. Cette recommandation ne modifie pas un menu natif dans ce changement du dock Desktop.
