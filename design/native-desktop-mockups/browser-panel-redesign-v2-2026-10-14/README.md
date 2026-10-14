# Navigateur intégré — proposition visuelle V2 — 14 octobre 2026

**Statut : la direction Atelier de repérage est retenue comme base; sa déclinaison en onglets verticaux attend la revue visuelle.** Aucune source Rust ni comportement de l’application n’a été modifié.

## Directions proposées

### Atelier de repérage

![Atelier de repérage — disposition orientée Flow](atelier-de-reperage.png)

Une surface claire et éditoriale, avec le contexte du projet puis les actions Flow au-dessus du navigateur. Les pages prennent une rangée horizontale. Cette disposition rend le parcours de sélection et d’import immédiat.

### Navigation immersive

![Navigation immersive — disposition orientée Web](navigation-immersive.png)

Une barre supérieure sombre ancre le dock; la page web occupe le centre, les pages restent dans un rail compact à gauche et les actions Flow passent dans un tiroir inférieur. **Choisir un projet** devient l’action principale quand aucun projet n’est associé.

Les deux directions gardent les mêmes fonctions et le même état projectless : **Favoris**, **Ouvrir**, **Choisir un projet**, **Sélectionner les médias** et **Importer (0)**. Les actions média restent désactivées sans projet. Les onglets **Accueil / Navigateur**, **+**, agrandir, fermer, ajouter une page et fermer une page restent présents.

## Portée et fidélité

- Le dock ciblé est le panneau partagé à droite, ouvert sur **Navigateur** depuis **Sites et médias**.
- Les captures de cette fiche sont des maquettes de conception, pas des captures de l’application. La zone interne montre un état web vide pour juger la hiérarchie et les espaces.
- La barre d’adresse, l’étoile, les favoris et le menu dessinés dans la surface Web sont une intention visuelle pour le chrome CEF. À l’implémentation, ces commandes doivent appartenir à l’hébergement CEF; elles ne doivent pas être dupliquées dans egui.
- La capture de référence disponible [right-compact.png](../cef-native-bookmark-bar-2026-10-13/validation/right-compact.png) vient d’un autre binaire. La fenêtre Desktop n’était pas ouverte pendant cette revue; ces concepts ne valident donc pas les pixels de la build courante.
- Les deux dispositions ont été relues à 320 px de largeur de viewport. Le dock s’empile sans défilement horizontal; les libellés secondaires peuvent être tronqués dans le gabarit le plus étroit.

## Revue

La direction **Atelier de repérage** est retenue comme base. La revue porte maintenant sur sa déclinaison à rail vertical et sur les états compact, resserré et large. L’implémentation reste en attente de validation visuelle.
