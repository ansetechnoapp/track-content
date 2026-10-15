# Spécification — actions Flow à icône seule

## Portée et preuve existante

Une seule page est concernée : le bandeau Flow de **Navigateur intégré** (`Screen::Browser`), dans l’état et la fenêtre 1920 × 1039 montrés par la capture utilisateur du 15 octobre. La version du build de cette capture n’est pas identifiée. La comparaison code/capture confirme les trois commandes, leurs libellés, leur ordre et leur apparence désactivée. Aucun comportement de sélection ou d’import n’est observé dans la capture.

La source propriétaire des deux actions Flow est `src/sites/flow_browser/ui.rs`; leur disposition grand écran et **Favoris** sont dans `src/sites.rs::navigator_toolbar_ui`. `src/shell_icons.rs` possède le dessin vectoriel des icônes natives.

## Présentation demandée

| Position gauche à droite | Icône | Nom accessible et infobulle | Action et état conservés |
|---|---|---|---|
| Sélection média | Vignette avec repère de sélection | **Sélectionner les médias**; en sélection active, **Mettre en pause la sélection** et rappeler le nombre retenu | Démarre ou met en pause le picker Flow; sélection active marquée par le contour corail; désactivé pendant la reprise et lorsque ses gardes ne sont pas satisfaites |
| Import | Flèche vers la zone de dépôt; icône Actualiser pendant une reprise | **Importer les médias** avec le nombre sélectionné dans l’infobulle; pendant une reprise, **Reprendre la vérification de l’import** | Lance l’import courant ou reprend la vérification du même identifiant; garde d’activation inchangée |
| Favoris | Signet | **Ouvrir les favoris gérés par le navigateur** | Ouvre `chrome://bookmarks/`; garde de navigation inchangée |
| Retour | Flèche gauche, inchangée | **Revenir à l’écran précédent** | Même navigation qu’avant |

Chaque bouton transformé mesure 32 × 32 px, garde un rayon de 7 px et conserve les fonds et bordures du bandeau. Un espacement de 12 px sépare les icônes. Le trio se compacte vers le bord droit; la cible du projet et le reste du bandeau ne bougent pas. Les labels restent présents comme information d’accessibilité (`WidgetInfo`) et dans les infobulles, mais aucun texte n’est dessiné dans le bouton. Le compte exact reste disponible dans l’infobulle Import; il n’est pas affiché dans le bouton.

Le changement est limité au plein écran Navigateur représenté par les flèches. Les contrôles Flow du dock compact et du panneau Sites gardent leurs libellés actuels.

## Revue de maquette

La [proposition rendue](proposition-visuelle.png), créée depuis le [SVG source](proposition-visuelle.svg), reprend la capture utilisateur et remplace les trois boutons désignés. Les labels existants dans le code concordent avec la capture; l’ordre du dessin correspond aux appels RTL de `navigator_toolbar_ui` et `media_buttons_ui`. Le bouton Retour et le contenu de page sont laissés tels qu’ils apparaissent dans la capture. L’état proposé garde les deux actions Flow désactivées comme dans la capture; le signet reste actif. L’image ne représente pas une mesure post-build.

## État post-implémentation

Les boutons du plein écran Navigateur utilisent maintenant `Icon::SelectMedia`, `Icon::Download` (ou `Icon::Refresh` pendant la reprise) et `Icon::Bookmark`, chacun dans un contrôle 32 × 32 à infobulle et nom accessible. Les commandes et gardes métier restent inchangées. Les variantes dock et panneau conservent les contrôles texte existants.

La capture [egui post-build, 1280 × 820](post-build-a3cb-egui-1280x820.png) est issue de la build diagnostique SHA-256 `a3cb5d306651e7675f849fde96b70417d45be2702acf92f2d47f6be9bf31def6`. Elle confirme les trois icônes, leur alignement, le bouton Retour inchangé et l’absence de texte dans les boutons modifiés. Le framebuffer ne comprend pas CEF; les états hover, sélection active et reprise ne sont pas visuellement capturés.
