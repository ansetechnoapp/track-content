# Masquer et réafficher le panneau des espaces — 24 octobre 2026

## Intention

La capture utilisateur place une petite commande de masquage au bas du panneau gauche de **Navigateur**. La même commande doit fonctionner dans **Outils web** et **HyperFrames Studio**, avec une façon évidente de réafficher le panneau.

## Comparaison du code et des captures avant changement

Le navigateur rend son panneau par `BrowserTabRail::show_navigator` dans `src/sites/browser_tab_rail.rs`; le rectangle du navigateur CEF est calculé à partir du rail dans `src/sites.rs`, puis transmis au cycle de synchronisation. Outils web et HyperFrames Studio partagent `TrackContentApp::browser_workspace_screen` dans `src/app/shell_ui.rs`, qui réserve actuellement 168 à 204 points au rail. Le sélecteur de surface, les actions des onglets et les deux surfaces locales restent dans leurs modules actuels.

Les trois captures de référence viennent du binaire diagnostique `gui-diagnostics` du 24 octobre 2026, empreinte `1CCCD1A0A647FF116926460F42F903EA8D0EB9F05A282236BB951CDA47AA42E9`, à `1920 × 1032`. Elles montrent les rails tels qu’ils sont dessinés par le code courant. Les états Navigateur/Outils/HyperFrames sont des fixtures sans projet réel; le framebuffer egui ne contient pas les pixels de la fenêtre enfant CEF. Le contrôle d’état indique qu’aucune fenêtre Desktop n’est ouverte pendant cette conception. La capture utilisateur reste la référence de placement; son build n’est pas identifié.

## Maquettes pré-code

Ces six images déterministes reprennent les captures de référence. Dans l’état visible, le bouton icône apparaît au bas du panneau, à l’emplacement entouré dans la capture utilisateur. Dans l’état replié, le contenu du panneau disparaît et une bande de 40 points conserve la commande de réaffichage. La surface web est décalée vers la gauche; la carte vide centrée d’HyperFrames est recentrée. Le bouton reste dans le rail et ne recouvre donc pas les pixels CEF.

| Surface | Panneau visible | Panneau replié |
|---|---|---|
| Navigateur | ![Navigateur avec panneau visible](navigator-panel-visible-proposal.png) | ![Navigateur avec panneau replié](navigator-panel-collapsed-proposal.png) |
| Outils web | ![Outils web avec panneau visible](tools-panel-visible-proposal.png) | ![Outils web avec panneau replié](tools-panel-collapsed-proposal.png) |
| HyperFrames Studio | ![HyperFrames Studio avec panneau visible](hyperframes-panel-visible-proposal.png) | ![HyperFrames Studio avec panneau replié](hyperframes-panel-collapsed-proposal.png) |

Le contrôle fait 28 × 28 points avec un pictogramme de 16 × 16 points. Les infobulles et noms accessibles sont **Masquer le panneau** et **Afficher le panneau**. Son état est partagé entre les trois vues durant la session; il démarre déplié à la prochaine ouverture du logiciel. Il n’ajoute pas d’animation.

Le script `render-panel-toggle-mockups.mjs` reproduit ces images à partir des PNG de référence du dossier précédent. Les PNG représentent une composition de proposition et ne qualifient ni l’interaction réelle ni les pixels CEF.

**Revue des images pré-code :** les six compositions ont été examinées directement. Les trois états ouverts conservent les libellés, la sélection, les messages et les commandes des captures sources et ajoutent seulement l’icône. Dans les états repliés, le sélecteur Outils/HyperFrames et les contrôles Session/Onglets de Navigateur réapparaissent à l’identique dès le réaffichage; les barres du haut et le pied restent inchangés. Le contenu centré vide d’HyperFrames est recentré dans la largeur disponible. Aucune maquette ne crée de texte métier ou de faux contenu CEF. Ces états restent des propositions déterministes, pas une observation du bouton fonctionnel.

## Implémentation et revue post-build

Le bouton commun est rendu par `shell_icons::workspace_rail_toggle_button`: cible de 28 × 28 points, pictogramme discret, infobulle et nom accessible selon l’action. Dans **Navigateur**, `BrowserTabRail` réserve le bas du rail et réduit sa largeur à 40 points. **Outils web** et **HyperFrames Studio** utilisent la même largeur compacte dans `browser_workspace_screen`. L’état partagé vit dans `SitesWorkspace`; le rectangle CEF est recalculé après chaque changement de largeur.

Les captures diagnostiques proviennent du bundle `f6d3556c6ea38e480a1ee3be1ac6d0293b77326935caa9feb98cb6f0587fea23`, SHA-256 exécutable `d50cd374bde4bfc12e8e1991195a720529e0399281cac12849ec7883c10a81f9`. `Build-AgentUpdate.mjs --diagnostics` a réussi avec 47 avertissements Rust. Après la revue, le bundle standard compilé sans `gui-diagnostics` a été activé pour le prochain lancement : `ff880aea8ea6ebba66014f7c8a504fe28f3b260f5a1e440cfe4d47c4306a5dd9`, SHA-256 exécutable `967915a145faea5616730b8489f98dfadec784b91d610d09bfa91f6a312a1814`. `latest.json` et le raccourci Windows pointent sur ce bundle standard; un lancement est nécessaire pour charger le code. Cette compilation a réussi avec 51 avertissements Rust. Rustfmt ciblé et `git diff --check` passent; aucun test automatisé n’a été exécuté.

Les captures post-build proviennent du binaire diagnostique à `1920 × 1032`. Elles montrent le bouton au bas du panneau ouvert et dans le rail de 40 points quand il est replié. Dans HyperFrames, la carte vide se recentre avec la largeur disponible.

| Écran | Panneau ouvert | Panneau replié |
|---|---|---|
| Navigateur | [PNG 1920 × 1032](post-build/navigator-expanded.png) | [PNG 1920 × 1032](post-build/navigator-panel-collapsed.png) |
| Outils web | [PNG 1920 × 1032](post-build/tools-expanded.png) | [PNG 1920 × 1032](post-build/tools-panel-collapsed.png) |
| HyperFrames Studio | [PNG 1920 × 1032](post-build/hyperframes-studio-expanded.png) | [PNG 1920 × 1032](post-build/hyperframes-studio-panel-collapsed.png) |

**Revue visuelle :** les six PNG ont une signature et une fin PNG complètes, mesurent `1920 × 1032`, et ont été examinés. Les commandes restent visibles aux deux états; le contenu de chaque panneau réapparaît à sa largeur normale lorsque le panneau est ouvert. Le clic, Entrée et Espace n’ont pas été simulés. Le statut `agent-control` indiquait `running: false`; les captures sont des fixtures synthétiques sans projet réel et le framebuffer egui n’inclut pas les pixels de l’enfant CEF. Le raccourci activé lancera le bundle standard au prochain démarrage. La nouvelle géométrie CEF est calculée par le code, mais son rendu réel dans une fenêtre active reste à confirmer.
