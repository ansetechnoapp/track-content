# Concevoir une interface native utilisable et soignée

Lire pour concevoir une page ou analyser sa qualité. Ces repères complètent le contrat de fidélité du skill. Ils ne constituent ni un nouvel inventaire produit ni un thème déjà accepté.

## Partir de la tâche et de la structure

Écrire un scénario concret avec le vocabulaire du logiciel : « depuis tel écran et tel contexte, effectuer telle action, constater tel résultat, puis reprendre en cas d'échec ». Établir ce qui vient du code, de l'observation et d'une hypothèse. Sans observation utilisateur, parler d'hypothèse de friction et non de résultat de recherche UX.

Analyser où l'utilisateur doit choisir, chercher, ressaisir ou attendre. Le nombre de clics seul ne décrit pas l'effort : une commande permanente peut être plus facile à retrouver qu'une action cachée dans un menu. Pour décider quoi montrer, comparer fréquence, importance, risque d'erreur et espace disponible. Conserver un accès identifiable aux commandes secondaires.

Choisir la structure selon le travail :

| Situation | Composition à examiner | Risque à contrôler |
| --- | --- | --- |
| Retrouver puis modifier un élément | Liste et détail, avec sélection persistante si déjà disponible | Perte de sélection ou détail sans contexte |
| Comparer des sources | Zones parallèles alignées sur les mêmes propriétés | Colonnes trop étroites ou valeurs non comparables |
| Produire en étapes dépendantes | Étapes avec état et sortie visibles | Assistant qui masque une erreur ou empêche de revenir |
| Consulter beaucoup de données répétées | Liste ou tableau à colonnes stables | Cartes volumineuses qui réduisent le balayage |
| Gérer des réglages rarement utilisés | Divulgation progressive par groupes nommés | Commandes introuvables ou changement silencieux des valeurs |

Une nouvelle structure d'interaction reste une proposition si elle change le comportement. Pour une refonte ample, comparer quelques structures avec les mêmes contenus avant de travailler les détails graphiques. Expliquer pourquoi une variante sert mieux la tâche; ne pas choisir uniquement celle qui paraît la plus moderne.

## Composer la page

Définir un ordre de lecture : contexte utile, travail principal, prochaine action, résultat. Le contexte global déjà affiché par le shell ne doit pas concurrencer le contenu par répétition inutile. Pour une suppression ou un déplacement, vérifier auparavant les dépendances et l'accès restant.

Créer la hiérarchie par la taille, le poids, le contraste et l'espace. Des éléments proches paraissent liés : laisser davantage d'espace entre deux groupes qu'entre un libellé et sa valeur. Aligner les titres, champs et actions sur des axes communs. Ne pas ajouter une carte, une bordure et une ombre à chaque sous-groupe : tester d'abord si l'espacement suffit à exprimer la relation.

Dans une même zone de décision, donner une priorité claire à l'action suivante; des zones indépendantes peuvent chacune avoir leur action. Réserver l'accent visuel aux éléments qui le justifient. Une sélection, un bouton principal et une erreur ont des rôles différents; ne pas leur donner un traitement ambigu. Examiner le visuel en niveaux de gris pour repérer une hiérarchie qui dépend exclusivement de la couleur.

## Définir un système visuel implémentable

Lire d'abord les thèmes, styles et composants Rust existants. Dans la spécification de la maquette, nommer les valeurs réutilisées et les modifications proposées :

| Famille | Décisions à rendre explicites |
| --- | --- |
| Typographie | Rôles titre/section/corps/aide, taille logique, poids, interligne, police réellement chargée et glyphes français |
| Espacement | Marges périphériques de coque symétriques (`ui_theme::SHELL_OUTER_MARGIN_X` = 12 pt gauche/droite, `shell_workspace_margin()` / `studio_workspace_margin()`), marges de page, groupes, champs et actions; échelle cohérente plutôt que valeurs isolées |
| Couleurs | Fond, surface, texte principal/secondaire, bordure, accent, sélection, focus et statuts |
| Composants | Hauteurs, zones de clic, rayon, icônes, états normal/survol/focus/actif/désactivé |
| Contenu long | Retour à la ligne, troncature avec accès au texte complet, défilement et largeur minimale |

Une base d'espacements de 4 unités et une petite échelle typographique peuvent servir de point de départ, à adapter au thème accepté. **Respecter la gouttière périphérique extérieure de la fenêtre** (repère standard des applications Electron / IDE bureau : `12 pt` symétriques à gauche et à droite via `ui_theme::SHELL_OUTER_MARGIN_X`, avec barre de titre, barre d'onglets, sidebar, `CentralPanel` et dock alignés sur le même axe vertical) : aucun contrôle ni panneau ne doit toucher le bord physique à `0–1 pt`, et aucune vue Studio ne doit compenser une marge nulle à gauche par un retrait codé en dur à droite. Distinguer cette marge périphérique extérieure (obligatoire sur *tous* les écrans, y compris les timelines pleine largeur) d'un éventuel conteneur centré à largeur maximale réservé aux pages de lecture ou formulaires. Les unités logiques egui ne sont pas les pixels du PNG : relever `pixels_per_point`, la taille de fenêtre et le facteur Windows. Ne pas convertir une valeur Fluent Web en points egui sans examiner l'échelle et le rendu.

Préférer les icônes du système déjà présent. Une icône ambiguë nécessite un nom accessible et un accès au sens; une info-bulle seule ne remplace pas toujours un libellé visible. Vérifier accents, métriques, alignement optique et lisibilité à la taille réelle, sans supposer qu'une police installée est automatiquement chargée par egui.

## Interaction, densité et adaptation

Pour les décisions de layout, suivre [Responsivité, dimensions et plusieurs écrans](responsive-and-displays.md), qui possède la méthode de mesure, de repli des groupes, de couverture des dimensions/DPI et de transitions entre moniteurs.

Utiliser les cas difficiles pertinents : titre français long, chemin Windows long, liste vide/chargée, erreur réelle, champ actif et opération en cours. Un cas synthétique doit être étiqueté et ne vaut pas observation du produit. Garder les actions et erreurs proches du contenu concerné; ne pas déplacer une cible en cours de clic ou de saisie.

Pour les formulaires, rendre les libellés et contraintes compréhensibles avant validation. Distinguer champ requis, option avancée et donnée calculée. Conserver la saisie après une erreur lorsque le comportement le permet; ne pas dessiner Annuler, Réessayer ou une sauvegarde automatique si aucune action correspondante n'existe. Proposer séparément ces améliorations lorsqu'elles sont nécessaires.

Pour un menu, spécifier focus, activation clavier, fermeture, sélection et retour au contrôle d'origine. Le hover doit permettre de rejoindre la surface ouverte; inspecter les petits espaces qui la ferment accidentellement. Le clavier et le pointeur doivent accéder aux mêmes fonctions. Ne pas annoncer une correction d'accessibilité à partir de son seul dessin.

## Accessibilité comme critère de conception

Les repères WCAG ci-dessous sont issus du Web et servent ici de critères de conception mesurables. Ils ne certifient ni l'application native ni son arbre d'accessibilité.

- Viser au moins 4,5:1 pour le texte courant. Le seuil 3:1 vise le texte large selon la définition WCAG; ne pas supposer qu'un titre de petite interface le remplit. Les composants inactifs relèvent d'exceptions, mais leur rôle doit rester compréhensible.
- Les indices visuels nécessaires pour reconnaître un contrôle ou son état ont un repère de contraste de 3:1 avec les couleurs adjacentes, selon le périmètre de SC 1.4.11. Cela ne signifie pas que toute bordure décorative exige ce contraste.
- Prévoir un focus visible et non masqué, un ordre clavier cohérent et un sens accessible aux icônes. Ne pas utiliser la couleur seule pour distinguer succès, erreur et sélection.
- Examiner la surface réellement cliquable et la séparation des cibles. SC 2.5.8 prend 24 × 24 pixels CSS comme repère avec des exceptions; ce n'est pas une taille native universelle. Justifier la cible en points logiques selon densité, dispositif et échelle.

Calculer les contrastes à partir des couleurs effectivement composées, y compris transparence et fond. Si aucune mesure n'a été faite, le noter. Une inspection de PNG ne prouve ni l'ordre Tab, ni les annonces de lecteur d'écran, ni la gestion du focus.

## Sources primaires

Consultées le 24 octobre 2026. Elles expliquent les principes; les décisions Track Content restent dans la référence canonique et les briefs.

- [Fluent 2 — Layout](https://fluent2.microsoft.design/layout) : proximité, espaces et adaptation.
- [Fluent 2 — Typography](https://fluent2.microsoft.design/typography) : rôles de texte et hiérarchie.
- [W3C — Contraste du texte](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) et [contraste non textuel](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html).
- [W3C — Contenu au survol ou au focus](https://www.w3.org/WAI/WCAG22/Understanding/content-on-hover-or-focus.html) et [taille des cibles](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html).
