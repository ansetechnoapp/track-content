# Spécification — parité Studio CapCut

## Base de comparaison

Source visuelle: capture CapCut fournie par l’utilisateur, 1919 × 1032. Les mesures exactes sont reprises de `studio-capcut-visual-2026-10-28/INVENTORY.md`; les guides officiels servent à comparer l’ordre et les comportements, pas à déduire des dimensions qu’ils ne publient pas.

## Corrections et règles implémentées

### Palette mesurée

| Rôle | Valeur cible |
|---|---|
| Fond général / gouttière | `#141414` |
| Bande d’en-tête | `#303030` |
| Panneau / barre d’outils | `#262626` |
| Cartes et contrôles surélevés | `#3B3B3B` |
| Règle et canvas des pistes | `#292929` |
| Gouttière de piste | `#2A2A2A` |
| Piste sélectionnée | `#2D2D2D` |
| Séparateur | `#404040` |
| Lecteur vide ou vidéo | `#000000` |
| Texte primaire / secondaire / icône | `#E0E5E5` / `#9C9C9C` / `#C9C9C9` |
| Tête de lecture (trait / poignée) | `#939393` / `#FFFFFF` |

Les couleurs mesurées priment sur les valeurs bleutées actuellement rendues. Les clips conservent des couleurs distinctes par type; leurs corps sont ramenés aux hypothèses documentées dans `TOKENS.md` plutôt qu’à une couleur inventée.

### Géométrie et comportement

- Garder l’ordre des panneaux: médias à gauche, aperçu au centre, Inspecteur à droite; timeline en bas; outils au-dessus de la règle.
- Donner au titre du montage une bande continue dans la largeur de son panneau. La bande de l’en-tête Aperçu reste continue et utilise `#303030`.
- Sur les fenêtres larges, dimensionner par défaut les colonnes Médias, Aperçu et Inspecteur à environ 34 %, 34 % et 31 % de la largeur disponible, correspondant aux panneaux mesurés (647, 645 et 594 px sur la capture de 1919 px). Plafonner les panneaux latéraux à 720 px et garder leurs poignées de redimensionnement.
- Conserver les quatre commandes Lecture, Arrêt, image précédente/suivante, le curseur, le timecode et Plein écran. Placer le timecode à gauche, centrer Lecture dans la barre, puis garder le curseur et le plein écran à droite. Mesurer le timecode avec la durée la plus longue et réserver 12 px de sécurité pour éviter le rognage du dernier chiffre.
- Distinguer l’agrandissement de l’aperçu dans le panneau de l’affichage plein écran de toute la fenêtre par des silhouettes d’icône différentes et des infobulles explicites.
- Tracer la tête de lecture sur un pixel logique de large, alignée à la grille de pixels. Garder une poignée blanche distincte; employer le même trait gris dans Timeline, Montage vidéo et Texte & audio.
- Garder des icônes de timeline d’environ 16 px dans des zones cliquables d’environ 28 × 28 px (mesure indicative de la capture, à confirmer dans l’application); les icônes neutres utilisent `#C9C9C9` et les états actifs l’accent `#00C1CD`.
- Reprendre le « + » clair avec son point cyan; donner aux états actifs une surface neutre `#1B1B1C` sur la barre `#262626`, sans teinter leur arrière-plan avec l’accent.
- Dans la barre timeline, séparer « + » et Pointeur, puis le Pointeur et Undo; garder Undo, Redo et Split contigus. Supprimer les contrôles de frame et le champ de secondes de cette barre, puisque le lecteur offre déjà ces actions.
- Regrouper l’ajout de piste/calque dans le menu « + » avec l’ajout de média; retirer le libellé de texte autonome avant le pointeur.
- Garder **Sélection de passages** dans la barre sous forme d’icône 28 × 28 px, avec nom accessible et infobulle; conserver la barre « À partager » conditionnelle à l’activation du mode.
- Dans la vue dédiée **Timeline**, rapprocher la hauteur par défaut des 52 % mesurés dans la capture CapCut (ratio 0,52, plafond 540 points). La timeline reste redimensionnable.
- Dans **Montage vidéo**, utiliser une timeline d’environ 56 % de la hauteur utile, plafonnée à 540 points; cela donne une séparation proche du y=491 mesuré à 1920 × 1032. Garder la disposition compacte à 34 % pour préserver l’espace d’aperçu en faible hauteur.
- Garder les rangées de piste à une hauteur maximale mesurée de 84 points; quand il reste de la hauteur, la laisser sous les pistes dans la surface `PANEL` `#262626`, au lieu d’étirer trois pistes synthétiques jusqu’au bas de la fenêtre. En hauteur compacte, partager l’espace visible et faire défiler les pistes supplémentaires.
- Replier Projets à la première entrée dans le Studio, quelle que soit la largeur, pour réserver la surface aux médias, au lecteur et à l’Inspecteur. Garder le bouton global pour le rouvrir manuellement. Si Projets est rouvert puis que la largeur passe sous 1180 points sans dock droit, ou 1510 points avec un dock de travail à droite (260 + 920 + 330), le replier. Ne pas le rouvrir automatiquement à l’élargissement.
- Sous 1180 points de largeur Studio, remplacer les trois colonnes serrées de Montage vidéo et Timeline par une rangée d’onglets compacts (Aperçu sélectionné par défaut); la timeline reste visible en bas.
- Garder les panneaux du Studio, l’Inspecteur et la timeline accessibles sous les seuils; le repli Projets libère la largeur du Studio sans changer le contenu du montage.

## Comportements documentés par CapCut

- Split coupe à la tête de lecture; `Ctrl+B` est documenté sous Windows.
- Delete left/right retirent la partie à gauche ou à droite de la tête de lecture; le comportement ripple des autres pistes n’est pas établi par les sources consultées.
- Les clips peuvent être ajustés par leurs bords; Add marker est un repère de navigation distinct des points In/Out d’export.
- CapCut expose **Track Magnet** et **Auto Snapping** comme deux outils distincts; la capture montre aussi le lien activé. La documentation décrit le zoom de timeline (`Shift + Scroll`), espace pour lecture/pause et navigation image par image.
- Les guides officiels ne donnent pas de spécification fiable de forme/taille d’icône, de breakpoint responsive ou de périmètre ripple pour Track Magnet. Ne pas présenter ces détails comme mesurés dans CapCut.
- Le modèle de composition possède des marqueurs persistants, Delete Left/Right, Track Magnet et Auto Snapping. Les deux suppressions sont une seule étape d’annulation. L’effet du Track Magnet sur la première piste seulement est une hypothèse Track Content à confirmer; les autres pistes restent en place. Auto Snapping reste indépendant et contrôle les déplacements/trims. Une séquence narrative conserve son reflow contigu.
- Le bouton de liaison reste un outil manuel Track Content. Il n’est pas présenté comme la commande Linkage CapCut, dont l’effet exact n’a pas été confirmé en session directe.
- La liaison de clips et la commande A/B de Track Content sont des fonctions propres au produit dans les sources CapCut consultées; les garder après les groupes de commandes repris de CapCut.

### Geste de zoom — correction appliquée le 11 novembre

- Accepter `Maj + molette` au zoom de timeline, conformément au guide CapCut Desktop, en gardant `Ctrl + molette`.
- Quand le pointeur est sur le canevas, ancrer le temps sous le pointeur avant le zoom. La timeline Audio applique le nouvel offset horizontal pour conserver cette ancre.
- Si un trackpad produit seulement un delta horizontal, utiliser cette composante pour le zoom tant que Maj ou Ctrl est maintenu.
- Garder la molette sans modificateur comme défilement temporel; aucun contrôle visible ne change.
- La proposition pré-code annotée est [la capture annotée](interaction-mockup-shift-scroll.png); les captures post-build et leurs limites figurent dans [`README.md`](README.md#geste-maj--molette--build-courant-du-11-novembre).

## Contrôle post-build — 11 novembre 2026

- Bundle diagnostique initial `85339a61904a5dd331128e14427a9e6325f88c2a9d007c8ca19eef19e5236cd2` : cinq captures de Montage vidéo, Timeline et Texte & audio, en large et en compact. Elles précèdent Delete left/right et Add marker.
- Bundle diagnostique `7cbc5c727fdf091324fae4779caa1e534ad21c98e62e171e5b9f02153c447533`, SHA-256 exécutable `fa8aae1c0178e0791592c74886338e6d626c7a83dfb6d93c8382d98b09a253f9` : capture Montage vidéo 1920 × 1028 inspectée visuellement; la barre rend les actions ajoutées et les commandes séparées. Elle précède le regroupement de l’ajout de piste dans « + » et l’iconification de Sélection de passages; ces écarts sont couverts par les captures de suivi ci-dessous. Liens et manifestes dans [`README.md`](README.md#captures-post-build).
- Build diagnostique isolé après les dernières corrections, exécutable SHA-256 `268878a1313d76f67daf016cab64bf664a609ab29150af4238a99d63f8eccb21`; captures Montage vidéo 1920 × 1028 et 980 × 780 dans [`README.md`](README.md#captures-post-build). La barre reste sur une ligne, le menu « + » et Sélection de passages sont compacts, et les commandes d’image/seconde en doublon ont été retirées de la timeline.
- Inspection visuelle manuelle : palette et surfaces, timecode placé à gauche, Lecture centrée, commandes d’agrandissement, proportions des colonnes, dock Projets, hauteur de timeline, rangées, trait/playhead et nouvelle barre en large/compact. Les manifestes conservent `visualInspectionComplete: false`, valeur non mise à jour par le harnais.
- Le build final a utilisé une copie temporaire du workspace et un shim temporaire de visibilité pour deux types Gemini TTS; le workspace principal n’a pas reçu ce shim. Son `cargo check` reste en attente de la correction de visibilité du refactor concurrent.
- Captures synthétiques uniquement : `fixtureRevisionUnchanged: true`, `actionParityTested: false`, `releasePackageTested: false`. Le framebuffer ne contient pas le rendu WebView2; aucun clic, raccourci, média décodé, DPI ou paquet Release n’est validé.
