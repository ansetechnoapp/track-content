# Assembler A/B dans Montage vidéo — proposition visuelle

**Date : 2 novembre 2026**  
**Périmètre : Studio de montage natif, vue Montage vidéo seulement**  
**Statut : concept de discussion, non implémenté et non validé sur une capture live actuelle**

## Différence entre Montage vidéo et Timeline

Les deux vues affichent la même composition, mais elles ne servent pas au même travail. **Montage vidéo** organise des séquences narratives : ordre des plans et raccords, avec propagation temporelle. **Timeline** sert au placement libre par calques, aux superpositions et aux propriétés ou images clés. C'est pourquoi l'action A/B doit être dans **Montage vidéo**, comme demandé, plutôt que dans la vue **Timeline**.

## Direction proposée

1. Depuis **Montage vidéo**, activer **Assembler A/B** dans la barre d'outils de la Timeline intégrée.
2. Cliquer deux clips vidéo déjà présents dans cette Timeline : le premier prend le rôle **A**, le second **B**.
3. Confirmer avec **Créer la séquence A/B**.
4. Ajouter le résultat comme nouvelle séquence narrative visible dans le panneau **Séquences**. Garder la séquence et les clips d'origine.
5. Lire la séquence dans l'aperçu central existant. Le moniteur suit la tête de lecture et montre un seul clip à la fois.
6. Après le rendu final, retrouver la vidéo dans **Bibliothèque → Rendus**, puis l'ouvrir dans **Lecteur vidéo**.

La commande et le choix des clips restent dans **Montage vidéo**; il n'y a ni écran **Sources**, ni passage par CapCut, ni lecteur côte à côte. Les segments de 3 secondes visibles ci-dessous illustrent une alternance A/B; leur durée et la règle de découpage ne sont pas décidées.

## Maquettes

- [État de sélection A/B dans Montage vidéo](mockup/montage-selection.png)
- [Nouvelle séquence A/B dans Montage vidéo](mockup/montage-result.png)
- Script déterministe : [render-mockup.mjs](render-mockup.mjs)

Les noms et médias représentés sont fictifs. Le libellé IMAGE FICTIVE dans l'aperçu appartient à la maquette, pas au montage produit.

## Base observée et limites

La capture native de référence du 30 octobre est issue du build diagnostique et de la fixture synthétique documentés dans [Deux éditeurs synchronisés](../studio-dual-editors-2026-10-30/README.md). Elle montre **Montage vidéo** actif, le panneau **Séquences**, le moniteur et l'inspecteur au-dessus de sa Timeline intégrée. La capture sert de base visuelle datée, pas de preuve du rendu actuel. Le 2 novembre, agent-control status a répondu running: false; aucune capture live actuelle n'a donc pu être comparée à la proposition. La maquette est une direction de discussion, pas une maquette approuvée pour implémentation.

Le code actuel confirme la différence fonctionnelle : la liste Séquences s'affiche en mode Montage vidéo, qui présente ses commandes de piste et d'ordre narratif; la vue Timeline expose les calques et les contrôles de composition. Les deux vues partagent le même document. Aucune commande de création A/B n'existe encore; la sélection guidée, la création d'une séquence A/B et ses états sont proposés.

## Spécification courte

| État | Contrôle / information | Comportement proposé |
|---|---|---|
| Repos | **Assembler A/B** dans Montage vidéo | Active le choix de deux clips depuis la Timeline intégrée |
| Sélection | Emplacements **A** et **B** dans le bandeau de Timeline | Premier clip vidéo cliqué = A; deuxième = B |
| Sélection incomplète | Message demandant deux clips vidéo; création désactivée | La composition reste inchangée |
| Prêt | **Créer la séquence A/B** | Produit les éléments A/B alternés et une nouvelle séquence narrative |
| Résultat | Nouvelle entrée **Comparaison A/B** dans **Séquences** | Séquence modifiable; séquence initiale conservée |
| Lecture | Aperçu central de Montage vidéo | Affiche le clip sous la tête de lecture; lecture enchaîne A puis B |
| Export relu | Bibliothèque → Rendus → Lecteur vidéo | Réutilise le parcours existant de revue du rendu final |

La sélection A/B, le traitement des bornes, l'alternance et la création d'une séquence sont des changements fonctionnels proposés, pas des comportements actuels. Avant l'implémentation, confirmer la règle de découpage, le traitement de clips de durées inégales et l'ordre exact des segments.

## Critères de revue

- L'action est visible uniquement dans la vue **Montage vidéo**.
- Les deux clips se choisissent depuis la Timeline intégrée, sans écran de sources ni raccourci clavier caché.
- La nouvelle séquence apparaît dans **Séquences** et utilise l'ordre narratif de Montage vidéo.
- L'aperçu existant montre le segment sous le curseur, puis la lecture enchaîne les segments.
- La composition de départ reste disponible pour revenir à l'état initial.
