# Spécification — Navigateur Chromium V3

## Statut

Proposition pré-code à faire valider. Cette spécification ne vaut pas approbation d’implémentation. Aucun fichier Rust n’a été changé et aucun test n’a été ajouté ou lancé.

## Écran observé

- Fenêtre Windows Track Content Desktop, `Screen::Browser`, panneau partagé masqué.
- Deux pages Google dans la session **Personnel**, première page active.
- Barre Flow avec cible **Une minute pour commencer**; les actions **Sélectionner les médias** et **Importer (0)** sont désactivées dans cet état.
- **Favoris**, retour, deux avertissements Flow et bouton **Fermer**.
- CEF gère ses commandes Chromium, son adresse, la barre de favoris **Track Content** et le contenu Web.

## Composition proposée à 1280 × 820

| Zone | Taille/proposition | Détail |
|---|---:|---|
| Barre de titre Windows | 34 px | Titre Track Content Desktop et commandes système conservés. |
| Rail gauche | 220 px | Largeur maximale déjà permise par le code; identité, session et onglets. |
| Barre Flow | 66 px | Bande aubergine dans la seule colonne de travail; cible et actions à droite. |
| Surface navigateur | 662 px | Fond pierre avec marge de 12 px; CEF reste une surface rectangulaire bordée. |
| Avertissement | 58 px | Sous toute la fenêtre; deux lignes et **Fermer**. |
| Onglet | 62 px | Deux lignes d’information, icône générique et badge de session. |

À cette largeur, la colonne navigateur vaut 1060 px avant sa marge intérieure, ce qui reste au-dessus des **250 px** minimaux du viewport CEF. La largeur proposée de 220 px reste dans le plafond actuel; la largeur large par défaut actuelle est de 176 px. La maquette ne prétend pas que la V3 respecte déjà les seuils compacts ni le redimensionnement live.

## Direction visuelle

- Rail clair couleur lin, bordure fine, libellés aubergine. L’identité **Navigateur intégré** est déplacée dans le rail pour éviter de répéter le titre dans la barre supérieure.
- Sélecteur **Personnel** au-dessus des pages, avec indicateur de session; le badge `P` reste posé sur les icônes des deux pages.
- Ligne active aubergine avec repère latéral corail; ligne inactive claire et plus discrète. Le titre et le sous-titre restent séparés. Les commandes `…` et `×` apparaissent sur la ligne active selon l’état représenté.
- Bouton `+` et compteur restent dans l’en-tête **ONGLETS**. Aucun bouton texte ou parcours supplémentaire n’est introduit.
- Barre Flow aubergine avec le statut, la cible, les actions désactivées, **Favoris** et le retour.
- Chromium est placé dans une surface encadrée avec marge sur un fond pierre chaud. Le radius ne masque pas l’enfant CEF; la vue Web garde des angles rectangulaires.
- Les deux messages d’avertissement et **Fermer** restent alignés sur toute la fenêtre.

## Mapping code à préserver

| Élément | Propriétaire actuel | Règle de présentation |
|---|---|---|
| Composition Browser et zones CEF | `src/sites.rs` | Laisser la zone CEF recevoir son propre rectangle, avec une marge cadrée autour si approuvée. |
| Rail, titre et actions de page | `src/sites/browser_tab_rail.rs` | Conserver création, activation, fermeture, menus et séparateur. |
| Sessions navigateur | `src/sites/browser_sessions.rs` | Garder sélection, création, renommage et badge existants. |
| En-tête et pied de fenêtre | `src/app/workspace_screens_ui.rs` | Garder états Flow, messages, largeur pleine et action **Fermer**. |
| Page et commandes Web | CEF intégré | Ne pas reconstituer les commandes Chromium dans le chrome Track Content. |

## Revue nécessaire avant implémentation

Cette image montre seulement l’état large, deux pages et un sélecteur de session fermé. Si l’utilisateur valide la direction, l’implémentation devra ensuite être revue à 1280 × 820 et en rail compact; il faudra aussi contrôler menu de session ouvert, menu `…`, fermeture/création d’onglet et largeur CEF après redimensionnement. Ces vérifications ne sont pas faites par ce prototype statique.
