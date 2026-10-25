# Fenêtres très étroites : actions, icônes et navigation

Lire lorsqu'une barre déborde, qu'un menu devient une longue liste ou que la zone utile ressemble à celle d'un téléphone. Appliquer les mesures de [responsive-and-displays.md](responsive-and-displays.md). Une largeur de type mobile ne prouve ni un appareil tactile ni une version mobile du logiciel. Vérifier les bornes du produit; une variante en dessous du minimum actuel est une proposition de conception, sans autoriser à modifier ce minimum ou à annoncer sa prise en charge.

## Réduire les choix simultanés avec une priorité explicite

Avant de compacter, dresser la liste des commandes et destinations de la zone. Pour chacune, noter sa fonction, le contexte où elle sert, fréquence supposée ou observée, importance pour la tâche, risque d'erreur et accès proposé en étroit. Sans données d'usage, présenter le classement comme une hypothèse à vérifier. Chaque action doit garder une destination identifiable dans la variante.

| Rôle | Présentation à examiner | Compromis à vérifier |
| --- | --- | --- |
| Prochaine action de la tâche | Libellé visible et priorité claire dans sa zone | L'action prioritaire peut changer avec l'état, sans réordonner la barre arbitrairement |
| Commande fréquente | Accès direct si elle tient avec une cible lisible | Un clic supplémentaire peut coûter cher dans une tâche répétée |
| Action secondaire occasionnelle | Menu de débordement nommé, regroupé par tâche | Visibilité moindre; vérifier que l'utilisateur sait où chercher |
| Action propre à un élément | Menu de cet élément avec son contexte identifiable | Ne pas confondre portée locale et action globale |
| Paramètres avancés | Section dédiée ou groupe repliable, résumé des réglages actifs | Éviter qu'un réglage caché influence le résultat à l'insu de l'utilisateur |
| Action urgente dans l'état courant | Accès perceptible et direct si nécessaire, par exemple arrêter une opération | Ne pas l'enfouir par simple manque de largeur |
| Action destructive | Séparée des commandes fréquentes et clairement nommée | Proximité et ambiguïté peuvent provoquer une activation involontaire |

Évaluer l'effort de recherche et la compréhension, pas seulement le nombre de boutons ou de clics. Aucun nombre universel de choix ne garantit une bonne ergonomie. Conserver des positions et catégories stables; éviter la réorganisation automatique selon les derniers clics.

## Une rangée d'icônes qui ne tient plus

Réserver d'abord la place du déclencheur de débordement, puis calculer ce qui tient avec les libellés et cibles réels. Fixer des priorités explicites par commande; déplacer les moins utiles en premier sans casser les groupes sémantiques. Une seule commande doit normalement avoir un emplacement actif principal par variante; toute duplication utile doit rester synchronisée et justifiée.

Un menu de débordement doit présenter les noms des actions, leur état et leurs regroupements. Un bouton à points de suspension a aussi besoin d'un nom accessible contextualisé, par exemple « Actions du document » dans un scénario approprié. Le texte de ces exemples ne constitue pas un nouveau libellé accepté du produit. Distinguer l'ouverture du menu de l'exécution d'une action.

Ne pas transformer toute la barre en petites icônes identiques pour gagner de la place. Une icône comprise dans son contexte peut rester seule; une commande spécialisée ou ambiguë bénéficie d'un libellé. Une info-bulle au survol n'est pas un moyen suffisant pour une entrée tactile. Séparer la taille du dessin et la surface activable : réduire le glyphe n'autorise pas à réduire la cible.

Décider si une barre reste sur une ligne avec débordement ou si un petit groupe étiqueté peut passer sur une seconde ligne. Plusieurs rangées sans organisation consomment la hauteur et rendent les positions instables. La toolbar Fluent Web adopte une ligne et un overflow; ce comportement est un modèle possible à adapter, pas une interdiction générale de reflow pour tous les composants Rust.

Le défilement horizontal d'une barre de commandes masque des actions et demande de découvrir le débordement : le réserver à un cas justifié avec indice visible et accès clavier. Pour une navigation d'onglets, il peut être pertinent de préserver l'onglet actif et un accès à la liste complète. Ne pas l'appliquer automatiquement à toutes les commandes. Ne pas cacher une erreur ou une opération active avec les boutons déplacés.

## Choisir une navigation compacte

Séparer destinations globales, vues sœurs d'une section et actions sur le contenu. Un menu unique qui mélange ces trois niveaux oblige l'utilisateur à deviner la portée de chaque entrée.

| Situation | Proposition à examiner | Condition et risque |
| --- | --- | --- |
| Quelques destinations de même niveau, souvent utilisées | Navigation compacte avec icônes et libellés | Doit tenir sans cibles minuscules; une barre basse consomme de la hauteur |
| Nombreuses destinations | Déclencheur nommé et panneau de navigation structuré | Conserver l'emplacement courant visible; coût d'ouverture supplémentaire |
| Vues sœurs d'une section | Onglets si les noms tiennent, sinon sélecteur nommé | Afficher la vue courante; ne pas confondre avec la navigation globale |
| Liste et détail trop étroits ensemble | Une vue à la fois avec retour et contexte | Préserver sélection, recherche et position de liste au retour |
| Liste de menus devenue trop longue | Groupes cohérents ou page de réglages dédiée | Éviter une cascade de sous-menus et les catégories vagues |

Android propose trois à cinq destinations de même niveau pour sa barre de navigation. C'est un repère propre à ce composant, pas un quota à imposer à Track Content ni une autorisation d'ajouter une barre basse. Choisir le modèle d'après la tâche, le dispositif et les destinations réelles. Un tiroir n'est pas automatiquement supérieur : il masque les choix et son déclencheur doit être identifiable.

Une longue liste d'actions dans « Plus » ne résout pas à elle seule la surcharge. Donner des groupes compréhensibles, séparer les opérations dangereuses, limiter les niveaux imbriqués et choisir un panneau/page dédiée si les contrôles forment un vrai travail de configuration. Une recherche de commandes peut aider les utilisateurs experts, mais reste une proposition de fonctionnalité si elle n'existe pas; elle ne remplace pas l'accès aux tâches courantes.

## Présenter seulement les options utiles au moment utile

Les options contextuelles apparaissent avec la sélection ou l'étape qui les rend utiles. Une barre de sélection peut remplacer les actions de la zone, avec quantité sélectionnée et sortie du mode visibles, au lieu d'ajouter une barre permanente. Le changement de présentation ne doit pas faire perdre sélection ou saisie ni déplacer une cible pendant son activation.

Replier les réglages avancés sans masquer leurs conséquences : montrer un résumé des valeurs non standard quand cela aide à comprendre le résultat. Conserver l'accès aux erreurs dans une section repliée et permettre de retrouver le champ concerné. Ne pas inventer une valeur par défaut, une sauvegarde ou une désélection automatique pour simplifier le dessin.

Dans une liste répétitive, éviter de réafficher toute la toolbar sur chaque ligne. Donner à chaque ligne son identité, son état utile et son accès contextuel, puis ouvrir le détail pour les informations longues si ce parcours est autorisé. Les gestes cachés et actions accessibles uniquement au hover ne constituent pas un remplacement suffisant.

## Clavier, tactile et faible hauteur

Définir ouverture, navigation, fermeture et retour du focus des menus/panneaux. Le bouton de menu doit être identifiable et activable au clavier, à la souris et au toucher si ce dernier est pris en charge. Dans egui, vérifier les sémantiques accessibles et le comportement du widget réel; appliquer littéralement des attributs ARIA ne rend pas un contrôle natif accessible.

Pour un usage tactile, examiner des surfaces de contact généreuses et espacées. Le repère WCAG 2.5.5 de niveau AAA est 44 × 44 pixels CSS avec exceptions; le traduire avec discernement vers l'unité native, sans le présenter comme un minimum officiel du logiciel. La largeur seule ne permet pas d'inférer le dispositif de pointage.

Limiter la hauteur du menu à l'espace disponible, rendre toutes les entrées atteignables et préserver l'accès à sa fermeture. Si un vrai clavier virtuel est présent, vérifier le champ actif, les messages et l'action de validation avec la zone réellement occultée; ne pas supposer que cette gestion existe déjà. Un panneau modal doit avoir une sortie explicite et ne pas masquer durablement l'état métier. Sa superposition à CEF/WebView2 exige les contrôles natifs du contrat Desktop.

## Exemple et vérification

Scénario fictif, sans nouvelle fonction produit : une barre contient une action principale, deux actions fréquentes, six options occasionnelles et un arrêt pertinent seulement pendant un traitement. En étroit, proposer l'action principale lisible, les accès fréquents que la largeur permet et un déclencheur pour les options occasionnelles regroupées; garder l'arrêt accessible pendant le traitement. Ne pas fixer arbitrairement « trois boutons visibles » : mesurer texte, espacement, cibles et hauteur. Le menu ouvert fait partie de la maquette, pas seulement le bouton fermé.

Dans le brief existant, consigner pour chaque commande son emplacement large/étroit, son libellé et son action inchangés ou proposés, l'état désactivé, le traitement du focus et la preuve à obtenir. Vérifier les compositions pertinentes, par exemple 320, 360 ou 390 points utiles si elles sont dans la portée de conception; ce ne sont ni des breakpoints officiels ni des tailles actuellement prises en charge. Inclure textes français longs, menu ouvert, sélection et opération en cours.

Pour juger l'ergonomie, demander de retrouver l'action courante et une action secondaire, reconnaître la destination active, revenir du détail, fermer un menu et reprendre après redimensionnement. Observer hésitations et erreurs lorsque possible; sans observation, conserver le statut d'hypothèse. Contrôler la correspondance complète des commandes entre variantes pour qu'aucune ne disparaisse silencieusement. Une capture calme ne prouve pas qu'un utilisateur retrouve ce qu'il cherche.

## Sources primaires

Consultées le 24 octobre 2026. Les modèles Web/Android éclairent la conception; ils ne prescrivent pas une migration du logiciel Rust.

- [Fluent 2 — Toolbar](https://fluent2.microsoft.design/components/web/react/core/toolbar/usage) : commandes fréquentes, groupes, overflow et labels.
- [Android — Layouts and navigation patterns](https://developer.android.com/design/ui/mobile/guides/layout-and-content/layout-and-nav-patterns) : destinations, actions principales et navigation compacte.
- [W3C — Target Size Enhanced](https://www.w3.org/WAI/WCAG22/Understanding/target-size-enhanced.html) : cibles et usage tactile.
- [W3C APG — Menu button](https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/) : ouverture clavier et sémantique d'un déclencheur de menu Web, à adapter aux widgets natifs.
