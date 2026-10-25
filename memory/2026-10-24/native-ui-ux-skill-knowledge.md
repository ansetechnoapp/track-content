# Renforcement des connaissances du skill UI/UX natif

## Demande et constat

L'utilisateur signale un niveau insuffisant de l'expert UI/UX et motion design. La lecture du skill `native-ui-ux-motion` confirme un déséquilibre documentaire : le workflow précise les inventaires, comparaisons code/capture et contrôles de fidélité, mais développe peu les décisions de composition, les parcours, les états responsive et l'interruption des animations. Un audit complémentaire en lecture seule retrouve ces lacunes. Cela ne constitue pas une évaluation des résultats artistiques existants.

## Changement

Le skill conserve ses exigences de fidélité et référence trois nouveaux documents de méthode : conception et système visuel; motion d'interface Rust; critique et évaluation. Les sources primaires Fluent 2, Windows, W3C et egui 0.33.3 ont été consultées le 24 octobre 2026. Les propositions de dimensions et de durées sont distinguées des décisions produit acceptées et des performances mesurées.

Les méthodes réutilisables appartiennent au skill; les faits produit restent dans l'inventaire UI canonique et les décisions par écran dans les briefs existants. Aucun code d'application, écran, donnée utilisateur ou maquette n'a été modifié dans cette intervention.

## Validation et limites

Le validateur `skill-creator/scripts/quick_validate.py` réussit. Les cinq liens locaux des quatre fichiers Markdown du skill existent; le contrôle de whitespace du diff suivi réussit. Les liens externes cités ont été consultés lors de la recherche.

Une évaluation documentaire distincte a appliqué le skill à un scénario de sélecteur en fenêtre étroite avec panneau droit ouvert. Le retour distingue hypothèse de friction, proposition de mouvement et preuves à obtenir; il couvre largeur logique, clavier, focus et maintien du menu. Il a également identifié une ambiguïté corrigée : une analyse ou spécification provisoire reste possible sans capture actuelle, sans valoir validation ou autorisation d'implémenter; la présence d'une API ne qualifie pas la composition native en runtime.

Aucune fenêtre, animation, accessibilité native ou qualité esthétique d'une nouvelle interface n'est validée par ces contrôles documentaires. Le retour de l'évaluateur ne vaut pas audit fonctionnel de ce sélecteur et n'a entraîné aucune correction de son code.

## Approfondissement responsivité et différents écrans

À la demande suivante de l'utilisateur, ajout d'une référence dédiée `responsive-and-displays.md`, reliée à l'entrée du skill, à la méthode de conception et à la grille de critique. Elle traite largeur et hauteur utiles, transformations par contenu, seuils, panneaux, tailles extrêmes, DPI/zoom et changements de moniteurs. Les sources Windows et egui 0.33.3 sont consultées; les exemples de configurations restent des propositions et non une liste de supports qualifiés.

Un audit statique complémentaire relève les besoins de contrôle autour des seuils existants, de conservation de l'état et de couverture de hauteur. Vérification directe : `workspace_screens_ui.rs` mesure `ui.available_width()` pour les compositions et `main.rs` déclare des dimensions minimales; ces constats ne valident pas le runtime. Le validateur du skill réussit à nouveau; huit liens locaux sur cinq fichiers Markdown existent, sans espace de fin de ligne détecté. Aucun changement de code applicatif ni essai sur moniteur physique n'est réalisé.

Application documentaire par un second agent au scénario 4K/200 % vers Full HD/100 %, dock ouvert et champ actif : distinction correcte entre espace logique théorique et rectangle local mesuré, conservation de saisie/focus et preuves runtime manquantes explicitées. Aucune contradiction documentaire signalée; aucun essai physique effectué.

## Ergonomie des fenêtres de largeur comparable au mobile

Nouvelle demande : approfondir le traitement des icônes alignées et menus trop chargés en très petite largeur. Ajout de `compact-navigation-and-actions.md`, relié au skill, à la référence responsive et à la critique. La méthode distingue priorités d'action, navigation et commandes contextuelles; elle développe les compromis de visibilité, menus de débordement, listes structurées, réglages progressifs et cibles tactiles. Sources primaires Fluent, Android et W3C consultées. Une largeur étroite ne vaut pas prise en charge mobile ni autorisation de changer le minimum natif.

Le validateur du skill réussit; douze liens locaux vérifiés sur six fichiers Markdown, sans espace de fin de ligne détecté. Le contrôle de whitespace du diff suivi réussit. Aucun code applicatif, minimum de fenêtre, fonction ou maquette modifié par cette intervention; aucune ergonomie en fenêtre déclarée validée.

Mise en situation documentaire par un autre agent : 360 points utiles, douze icônes, neuf destinations, traitement et champ actif. La proposition sépare navigation et commandes, explicite le coût des accès cachés, préserve saisie et focus et conditionne l'accès à l'arrêt à l'existence de cette commande. Les données de priorisation et observations restent manquantes; aucune contradiction documentaire signalée, aucun support à 360 points revendiqué.
