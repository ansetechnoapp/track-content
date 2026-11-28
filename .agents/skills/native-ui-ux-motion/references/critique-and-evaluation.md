# Critiquer une proposition et vérifier ses décisions

Lire pour une critique, une revue ou une remise à l'implémentation. Le contrôle de fidélité vérifie si les éléments correspondent à l'existant; cette revue vérifie aussi si leur présentation aide à effectuer le travail.

## Examiner une proposition

Commencer par regarder le rendu à sa taille réelle, puis les détails. Pour chaque constat, relever l'élément visible, expliquer la conséquence probable, proposer une correction et préciser la preuve attendue. Une impression esthétique seule ne suffit pas à établir un problème d'utilisation.

| Axe | Question discriminante | Preuve adaptée |
| --- | --- | --- |
| Tâche | Comprend-on quoi faire, avec quel contexte et où voir le résultat ? | Parcours décrit puis observé si possible |
| Hiérarchie | Le premier regard va-t-il au travail utile et à l'action pertinente ? | Capture entière, comparaison de compositions |
| Lisibilité | Lit-on les aides, valeurs et états à l'échelle cible ? | Rendu à taille réelle, contrastes mesurés |
| Composition | Les axes, espaces, marges périphériques extérieures (symétrie gauche/droite sans widget collé à 0–1 pt ni bande morte) et regroupements expriment-ils les relations ? | Capture entière et valeurs de layout |
| Densité | Le contenu utile tient-il avec les panneaux sans masquer les commandes ? | Fenêtre compacte, dock visible, contenu long |
| Choix en étroit | Retrouve-t-on les actions et la destination active sans décoder une rangée d'icônes ou parcourir un menu confus ? | Mapping des variantes et scénarios de [navigation compacte](compact-navigation-and-actions.md) |
| Écrans et échelle | Les règles tiennent-elles aux seuils, en faible hauteur et après changement de DPI/moniteur ? | Matrice et observations définies dans [responsive-and-displays.md](responsive-and-displays.md) |
| États | Erreur, attente, vide et sélection ont-ils un sens précis ? | États existants rendus et mapping au code |
| Interaction | Peut-on agir au clavier et garder son focus et son contexte ? | Essai en fenêtre; la capture seule est insuffisante |
| Motion | Le mouvement explique-t-il la transition sans retarder l'action ? | Observation temporelle et essais d'interruption |
| Identité | Les pages réutilisent-elles les décisions acceptées du produit ? | Comparaison des composants et tokens communs |

Utiliser des statuts explicites : conforme aux éléments examinés, à corriger, ou non vérifié. Ne pas attribuer un score précis de « professionnalisme » ou une note globale qui masquerait un défaut bloquant. Une commande inaccessible, un texte essentiel illisible ou une perte de saisie ne se compense pas par un beau traitement visuel.

## Corriger avec une hypothèse vérifiable

Exemple : « Le bouton principal et les cinq actions secondaires ont le même fond accentué; ils se concurrencent. Réserver l'accent à la prochaine action et conserver les autres dans un traitement secondaire. Revoir la capture avec les libellés réels. »

Exemple : « La maquette grand écran conserve deux colonnes à 600 points utiles avec le dock ouvert. Le chemin de fichier tronqué ne permet plus d'identifier la source. Proposer une disposition empilée et un accès au chemin complet, puis examiner le même état compact. » Ne pas affirmer que le bug existe dans l'application si seule la maquette a été observée.

Exemple : « Le menu se ferme pendant la traversée du pointeur. Vérifier zone de maintien et focus avant d'allonger la durée du fondu. » Une animation plus longue ne corrige pas automatiquement une zone d'interaction incorrecte.

Après correction, réexaminer les axes touchés et les invariants de contenu. Éviter de produire des variantes à répétition sans hypothèse nouvelle. Si une référence de style est utile, relever le principe transférable — contraste, densité, structure, mouvement — et sa compatibilité avec le contexte réel. Une capture externe ne fournit pas le modèle fonctionnel de Track Content.

## Exercice avant utilisation du skill modifié

Pour évaluer la méthode sans modifier le logiciel, donner à un agent évaluateur un scénario réaliste, le skill et les artefacts bruts disponibles. Demander une analyse ou une spécification documentaire, sans lui communiquer la correction souhaitée. Garder ses conclusions distinctes d'une validation en fenêtre.

Scénarios utiles selon le changement du skill :

- Refonte d'une page de production dense avec dock ouvert, chemins longs et opération en cours : vérifier qu'il traite le parcours, la hiérarchie, les contenus réels et la largeur utile.
- Menu de sélection au survol : vérifier qu'il spécifie les états, le clavier, la sortie, l'interruption, le focus et les contraintes natives.
- Demande de « rendre plus premium » accompagnée d'une vieille capture sans build : vérifier qu'il produit une analyse possible, distingue propositions et faits et respecte la limite de preuve avant une remise validée.

Une évaluation documentaire peut montrer que l'agent applique la méthode et respecte les limites de preuve. Elle ne prouve pas une amélioration esthétique, une animation fluide, une accessibilité native ou la réussite d'un utilisateur. Ces conclusions demandent leurs observations correspondantes.
