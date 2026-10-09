# Storyboard — recréation de la référence

## Format et méthode

57,733 s, 30 i/s, 16:9. La composition de sortie est déterministe en TypeScript et Canvas 2D; WebCodecs encode H.264 dans Chrome Headless Shell. Les temps sont indexés par numéro de frame. Les formes, interfaces et mascottes sont redessinées; aucune image de la source n’est intégrée dans le rendu.

## Séquence

1. **0–9,2 s — Bonjour et symbole.** Le mot « hello » devient le champ Fable 5.1 et son bouton d’envoi. Le symbole radial orange grandit, accompagne « Hello! », puis se pose à côté de lignes grises.
2. **8,8–18,3 s — Outils et voix.** Les lignes se transforment en graphique, vignettes Docs/Slides/Design, champ de recherche, schéma radial, onde vocale, point orange et téléphone Claude.
3. **17,9–24,7 s — Claude Code.** Une fenêtre terminal présente « fix the flaky checkout test », l’état de mise à jour, un diff puis des tâches cochées; un carré orange prépare la suite.
4. **24,25–29,25 s — Mascotte et page produit.** La pieuvre cubique apparaît avec une ligne et un pointeur près d’une capsule « Claude », puis la page navigateur est sélectionnée.
5. **28,85–38,35 s — Interfaces de travail.** La page passe à la feuille de calcul, à une diapositive « +31% », au message de Maya, au panneau saumon, au fragment JSON, au réseau de nœuds et au sélecteur de modèles.
6. **38–49,4 s — Mascottes et signe.** Sélecteur, trio puis grille de pieuvres avec coches, mascotte rapprochée, icône carrée et rayons colorés.
7. **49–57,733 s — Conclusion.** « Give people a thinking partner. », puis « And they’ll solve remarkable problems. », puis le symbole orange et le wordmark Claude.

Ces plages sont les repères de la composition. Les observations source image par image sont consignées dans ../source-review.md; les transitions et animations restent une interprétation.

## Flux d’images

Pas de génération directe d’une image et pas de génération de douze images par scène. Le contenu de chaque frame est dessiné en Canvas depuis ses coordonnées temporelles; les extraits à la seconde près sont réservés à la comparaison de référence.