# Navigateur Chromium — proposition V2

**Statut : remplacée par la V3 avant validation; ne pas implémenter cette version.** Aucun code de l’application n’a été modifié.

![Proposition visuelle V2 du Navigateur Chromium](proposition-visuelle-v2.png)

## Comparaison directe

La critique de la V1 est fondée. La capture actuelle et la première génération gardent la même charpente : en-tête horizontal sur toute la fenêtre, rail sous l’en-tête, commandes aux mêmes endroits et même page Google. La V1 avait surtout remplacé le vert pâle par du graphite et du vert forêt. Cela ne répondait pas à une refonte totale.

| Zone | Écran réel | Première proposition (V1) | Nouvelle proposition (V2) |
|---|---|---|---|
| Identité de l’écran | Titre dans l’en-tête horizontal global | Même position, surtout recolorée | Identité dans un rail vertical pleine hauteur, sous la barre Windows |
| Contexte Flow et actions | Tous regroupés dans l’en-tête global | Même disposition | Barre compacte au-dessus du navigateur, dans la seule zone principale |
| Onglets | Rail étroit sous l’en-tête; titres serrés | Même emplacement et même densité | Rail plus large; cartes séparées, titres et hôtes lisibles |
| État actif | Fond vert pâle et accent vert | Fond vert forêt dans un rail sombre | Carte cobalt, repère corail et texte blanc; ligne inactive distincte |
| Avertissements | Bandeau sous toute la fenêtre | Même position | Bandeau ambre limité à la zone de navigation |
| Direction visuelle | Vert sauge clair | Graphite et vert forêt | Bleu encre, cobalt, porcelaine et accent corail |

Le changement V2 porte donc sur l’organisation de l’écran, la hiérarchie et la forme des onglets, en plus des couleurs. L’identité de l’écran est attachée à la liste verticale des pages; le contexte de travail reste visible au-dessus de la page active.

Images comparées : [écran réel](../browser-chromium-redesign-2026-10-14/baseline-full-window-live.png), [première génération V1](../browser-chromium-redesign-2026-10-14/proposition-visuelle.png) et [proposition V2](proposition-visuelle-v2.png).

## Ce qui a guidé les onglets

- Firefox documente une vue verticale réduite et une vue développée qui montre les titres, ainsi qu’une option pour masquer le rail et gagner de la place ([documentation Firefox](https://support.mozilla.org/en-US/kb/use-sidebar-access-tools-and-vertical-tabs)).
- Vivaldi permet d’ajuster la largeur de son rail latéral jusqu’à afficher les titres complets ou seulement les icônes ([documentation Vivaldi](https://help.vivaldi.com/desktop/tabs/tab-bar/)).
- Microsoft Edge présente aussi le rail vertical comme une façon de lire les titres, avec un panneau que l’on peut réduire ou développer ([présentation officielle Edge](https://blogs.windows.com/msedgedev/2024/09/25/tame-your-workday-with-microsoft-edge-for-business/)).

La V2 reprend les principes de lisibilité, d’état actif évident et de largeur adaptable. Elle ne copie pas les fonctions qui ne sont pas présentes dans Track Content : pas de groupes, d’onglets épinglés, de recherche de pages, de favicons par site ou de profils. Le code actuel fournit le titre et l’adresse de chaque page et dessine une icône générique; la maquette respecte cela.

## État conservé

La proposition reprend le profil réel observé dans [la capture complète](../browser-chromium-redesign-2026-10-14/baseline-full-window-live.png) : deux pages Google, la première active, cible Flow « Une minute pour commencer », actions média désactivées et les deux avertissements existants. Les contrôles Chromium et la page Web restent dans la surface CEF; le mockup ne leur attribue pas de nouvelles fonctions.

L’image est un rendu imagegen de l’état de référence, pas une capture d’une application modifiée. Le contenu de la page Google est une approximation visuelle générée; il devra rester rendu par CEF dans toute implémentation. L’image mesure 1540 × 1021 pixels.

## Contrôles et comportement à préserver

| Élément | Comportement actuel |
|---|---|
| Bouton + Nouvel onglet | Ouvre une page d’accueil |
| Carte de page | Active la page correspondante |
| × de la carte active | Ferme cette page |
| Séparateur vertical | Redimensionne le rail dans les limites existantes |
| Barre Chromium | Reste la propriété de CEF |
| Favoris et bouton de retour | Gardent leurs actions actuelles |
| Sélectionner les médias / Importer (0) | Restent désactivés dans l’état montré |
| Fermer | Ferme le message d’avertissement selon son comportement actuel |

La largeur dessinée du rail est une cible visuelle, pas une valeur validée à l’échelle native. Les états sans page, étroits et en interaction n’ont pas encore été remockés.

## Revue de la V2

- Le rail pleine hauteur et la position de l’identité « Navigateur ».
- La largeur des cartes d’onglet et le contraste cobalt/bleu encre.
- Le placement du contexte Flow et des avertissements.

Ces points ont conduit à préparer la [V3](../browser-chromium-redesign-v3-2026-10-14/README.md), qui rétablit le sélecteur de session et la largeur complète du bandeau d’avertissement, puis ramène le rail à 220 px. Le prompt de génération et les corrections de cette ancienne image restent dans [prompt.txt](prompt.txt); sa spécification est dans [implementation-spec.md](implementation-spec.md).
