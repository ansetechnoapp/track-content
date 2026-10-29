# Revue de la proposition V3

Revue du 29 octobre 2026. Sources : Rust courant, captures utilisateur Track Content/CapCut, captures natives diagnostiques b95/ca98 et PNG/SVG V3. Le contrôle porte sur le contenu et la composition graphique; aucune interaction native n’a été exercée dans cette tâche.

## Décision

La V3 est retenue comme proposition de présentation à examiner. Elle remplace la V2 : panneaux latéraux réduits, contexte regroupé, davantage de hauteur de timeline et aperçu portrait de 370 px. Le centre très large laisse un fond autour du portrait : ce choix concentre l’édition visuelle, mais n’utilise pas toute la largeur pour agrandir une image dont la hauteur fixe la taille.

La capture CapCut n’a pas le même contenu ni la même sélection. Sa grille de transitions et ses Détails de projet ne servent pas d’inventaire des fonctions Track Content.

## Itérations et corrections

1. La première exploration ImageGen a montré une direction d’en-tête regroupé, mais ses proportions, icônes et valeurs n’étaient pas assez fidèles.
2. L’affinage ImageGen (1711 × 919) affichait les bons temps numériques, mais plaçait le playhead vers 10,2 s au lieu de 10,8 s. Le bouton de visibilité et plusieurs glyphes étaient aussi altérés. Ces pixels sont archivés, pas utilisés comme spécification.
3. Le premier rendu déterministe présentait des trous de filmstrip et des titres de clips masqués par le clipping. Les images de chaque clip sont désormais regroupées dans un espace de clip partagé; les bandeaux sont visibles et les thumbnails commencent au bord.
4. L’export de l’état vide, la section Médias, la miniature portrait entière, le nom compact sur deux lignes et la coque compacte ont été corrigés. Les contrôles de fenêtre restent visibles à 1280 px.
5. Le dernier repère temporel dépassait à droite. Il est maintenant aligné par son bord droit; les repères intermédiaires sont centrés et le premier reste aligné à gauche.
6. Les libellés des champs sont à 12 px; les valeurs restent lisibles. Les couleurs reprennent le thème actuel. Annuler/Rétablir sont désactivés pour l’historique vide représenté.

Un premier rapport de revue avait signalé à tort l’absence du transport et demandé quatre pistes d’après l’ancienne capture. La vérification directe a rejeté ces constats : le transport était visible, et le code courant élague les pistes vides. La règle retenue est de vérifier le fait discriminant dans les pixels et dans le code.

## Contrôle des maquettes finales

| Critère | Résultat observé |
| --- | --- |
| Contexte et navigation | Projet exact, quatre vues du diagnostic et sélecteur de composition présent une seule fois. Déplacement du sélecteur explicitement proposé. |
| Actions principales | Enregistrer, état, visibilité, Importer des médias, Bibliothèque et Exporter conservés; deux menus d’import préservent leurs options distinctes. |
| Média | Un fichier réel, nom complet en largeur et sur deux lignes en compact; durée source 155.367 s. |
| Aperçu | Portrait de la capture utilisateur, ratio conservé; transport avec lecture, arrêt, seek, temps courant et durée totale. |
| Inspecteur | Position et entrée 8.96667 s, durée 11.03333 s; Partager et Appliquer les bornes présents. |
| Timeline large | Départ ~x169, coupe ~x949, tête ~x1108. Deux clips totalisent 20 s; tête à 54 % de la règle, coupe à 44,83335 %. |
| Timeline compacte | Départ ~x156, coupe ~x655, tête ~x757. Les mêmes rapports temporels sont conservés. |
| Pistes | Une piste correspondant à l’état courant retenu; ajouter une piste reste accessible. Les icônes de piste ne sont pas présentées comme déjà opérationnelles. |
| État vide | Aucun faux média ou clip; aperçu vide, temps nul, règle minimale 10 s; Exporter et Partager désactivés, microphone disponible car une composition est active. |
| Fenêtre 1280 × 820 | Deux rangées de contexte, trois panneaux et transport visibles; nom de média sur deux lignes; contrôles de fenêtre présents. |
| Derniers repères | 00:20.000 sélection et 00:10.000 vide contenus dans le bord droit après correction. |
| Densité | Timeline 429 px, contre environ 364 px en V2 et 463 px dans la capture CapCut; côtés 420/375 px. |
| Fonctions proposées | Aucun champ de recherche, filtre, transition ou réglage couleur dessiné comme existant. |

## Validation réalisée et limites

Le renderer Sharp a été exécuté avec succès. L’orchestrateur a inspecté les trois états et la comparaison, et un agent distinct a revu les PNG ainsi que les éléments de code nécessaires. La revue indépendante a confirmé les valeurs et géométries, puis relevé le dernier repère tronqué, corrigé et réinspecté. Le contrôle de whitespace des documents suivis est passé; Git signale seulement sa conversion habituelle LF/CRLF.

Aucun code applicatif, build ou test n’a été ajouté ou exécuté par cette tâche. Les clichés diagnostiques utilisent une fixture synthétique et un aperçu sans média réel. Le photogramme utilisateur est un extrait de capture, donc sa résolution n’évalue pas la qualité réelle du lecteur. Le clavier, les infobulles, le glisser-déposer, les menus ouverts, le focus, le DPI et WebView2 restent non vérifiés.

Avant une implémentation, il faudra conserver les gardes d’export, la saisie des bornes, la visibilité conditionnelle des vues, les scopes de composition et l’accès aux messages de rendu. La proposition de consolidation de ces messages reste distincte de la maquette normale.

