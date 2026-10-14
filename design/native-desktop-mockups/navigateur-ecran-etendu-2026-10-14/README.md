# Navigateur sur toute la surface — 14 octobre 2026

## Périmètre

Ajouter l’écran natif **Navigateur** au sélecteur de section, puis un raccourci icône dans la barre supérieure, à côté de **Contexte actif**. L’écran réutilise le navigateur déjà présent dans le panneau droit et lui donne toute la surface de travail de l’application. Il ne crée pas un second navigateur ni une nouvelle session CEF.

La capture jointe à la demande (fenêtre 1919 × 1026) montre le navigateur en cours dans le panneau droit et son onglet Meta AI. La nouvelle vue remplace le contenu de travail par ce même navigateur.

## Comparaison du code et de la capture actuelle

Avant l’implémentation, une capture native fraîche a été prise avec le build `b490b9d32f8ce7af7b9f03db082a9e3e853bff8a0129324392fe696d0c92e1bf`. `baseline-native-1280x820.png` montre l’Accueil agents avec le panneau droit **Navigateur** ouvert. La capture ne contient pas les pixels des fenêtres enfants CEF/WebView2.

Cette capture de référence montre l’état vide de la session : commandes du navigateur, champ d’adresse, état des favoris, texte « WebView2 n’est pas encore initialisé. », message de sélection de projet et état « Aucune page ouverte ». Le document vide affiche « ESPACE CHROMIUM » et « Prêt à explorer ». Ces éléments correspondent à `src/app/work_panel_ui.rs::work_panel_contents`, `src/sites.rs::compact_browser_ui`, `browser_panel_header_ui`, `browser_empty_state_ui` et `src/sites/browser_tab_rail.rs`. Les actions « Favoris », « Ouvrir », « Aller » et « + » sont dessinées selon les contrôles du code.

La capture jointe montre Meta AI alors que le lancement frais affiche l’état sans page. C’est une différence de session, pas une preuve que cette session fraîche a chargé Meta AI. Après compilation, une page HTTP de démonstration a été ouverte temporairement dans le nouvel écran. `post-build-cef-example-domain-1920x1005.png` est sa capture CDP; `window.innerWidth/innerHeight` vaut **1744 × 615** dans une fenêtre de 1920 × 1005. À 1280 × 820, la mesure était **1104 × 430** (`post-build-cef-example-domain.png`). Le navigateur utilise bien son rectangle de page agrandi. La capture CEF est séparée du framebuffer egui; la saisie, le collage et la session Meta AI de la capture utilisateur ne sont pas qualifiés.

## Maquette et revue

- `navigateur-ecran-etendu.png` est une maquette déterministe de 1919 × 1026, au format de la capture utilisateur. Elle ajoute une barre de fenêtre Windows de 30 px; le reste est la surface applicative. Les textes du navigateur reprennent l’état vide observé dans la capture native de 1280 × 820.
- `implementation-spec.md` fixe les libellés, les contrôles, les règles de navigation, le comportement de la surface CEF et les points d’acceptation.
- La première proposition, revue avec la capture fraîche et le code, masquait le rail, la bibliothèque et le panneau partagé, mais conservait les menus, les onglets d’espace et les icônes d’ancrage désactivées. Cette décision visuelle est remplacée par la correction utilisateur décrite ci-dessous; les autres contrats de l’écran restent valides.
- `post-build-browser-1920x1005-egui-active-example.png` montre la composition native avec une page ouverte; `post-build-cef-example-domain-1920x1005.png` montre séparément son viewport CEF.
- Les onglets de site, l’adresse, les favoris, les pages et le profil persistent dans l’instance existante de `SitesWorkspace`. La maquette n’invente aucun site ni projet.

## Correction de l’en-tête — demande du 14 octobre 2026

La demande utilisateur sur la capture [du Navigateur avec les zones encadrées](user-capture-red-boxes-1920x1024.png) remplace, pour `Screen::Browser`, le choix précédent de conserver le chrome d’application. L’en-tête masque les menus **Fichier**, **Modifier**, **Affichage**, **Aide**, tous les onglets d’espace, l’icône **Contexte actif** et les commandes d’ancrage **En bas / À droite**. Le sélecteur de section, l’icône **Navigateur** et le contenu du Navigateur restent disponibles. En quittant cet écran, les contrôles masqués réapparaissent.

La [maquette corrigée](navigateur-entete-epuree.png) et la [spécification ciblée](minimal-shell-implementation-spec.md) sont une composition pré-code basée sur la capture utilisateur de 1920 × 1024 et le code de `TrackContentApp::menu_bar`. L’image source ne fournit pas de SHA de build; elle sert de référence visuelle, pas de preuve d’une version précise.

**Audit post-build et correction finale :** la première vérification avec le binaire `8a16dbba51b2fa99ed3dede0fb95d95fd7e5432c5dbd5c39248053260fdde535` avait omis l’icône **Contexte actif**, pourtant dans le cadre rouge de droite. Le binaire reconstruit `9e0b377d5e61b6fc5097d1bbdf076758cf7aa65e44e739e5894fe2ab675c339b` masque maintenant tous les éléments encadrés. La capture [Navigateur après audit, 1280 × 820](post-audit-browser-minimal-shell-1280x820.png) confirme qu’il ne reste que le sélecteur et l’icône **Navigateur** dans la barre. La capture [Accueil après retour, 1280 × 820](post-audit-shell-restored-home-1280x820.png) confirme le retour des menus, onglets, icône de contexte et commandes d’ancrage. `agent-control` rapporte `screen: browser`, `destination: browser`, `panel.visible: false`. Ces snapshots ne contiennent que le framebuffer egui; ils n’incluent pas les pixels de la fenêtre enfant CEF. Aucun test automatisé n’a été lancé.

## État

**Implémenté et capturé après build.** Le binaire `ef0f71a6b753149fe442e88dea123c56f3923e004059772cd2ccdf60a8f90e8d` compile et ouvre `Screen::Browser`. `post-build-browser-1280x820.png` confirme l’état vide, le sélecteur **Navigateur**, la nouvelle icône, l’absence du rail et du panneau partagé. Les captures egui et CDP à 1920 × 1005 documentent séparément une page ouverte; le viewport CEF mesuré est de 1744 × 615. L’instance de référence est laissée dans l’écran Navigateur vide avec la préférence de restauration des onglets rétablie. La saisie et le collage dans une page restent à qualifier.

## Retrait du bouton « Ouvrir » — 14 octobre 2026

La capture native [baseline-open-button-1920x1005.png](baseline-open-button-1920x1005.png) montre le bouton dans le framebuffer actuel; les pixels du HWND CEF enfant ne sont pas inclus. La [maquette déterministe](navigateur-sans-bouton-ouvrir.png) retire **Ouvrir** et réaligne les contrôles conservés. La [spécification](open-button-removal-spec.md) fixe aussi l’état de reprise : **Réessayer** apparaît dans le bandeau d’erreur seulement après l’arrêt d’un démarrage CEF en échec, sans vue active.

Le build `9e0b377d5e61b6fc5097d1bbdf076758cf7aa65e44e739e5894fe2ab675c339b` est actif dans la fenêtre capturée. La capture [post-build du dock Navigateur, 1280 × 820](post-build-header-1280x820.png) confirme que **Favoris** reste dans l’en-tête et que **Ouvrir** a disparu. Le framebuffer egui ne contient pas les pixels CEF; le scénario d’erreur **Réessayer** n’a pas été forcé dans la session.

## Bascule vers le Navigateur et retour — demande du 14 octobre 2026

La [maquette et la spécification ciblée](toggle-retour-2026-10-14/README.md) remplacent la décision précédente de conserver le sélecteur sur `Screen::Browser`. Le sélecteur est masqué sur cet écran; l’icône Browser ouvre celui-ci puis revient à l’onglet qui était actif avant son ouverture. Le sélecteur des autres écrans reste intact pour les autres destinations.

Le build `9f832865a87a6f6ab252cd8dde6197457b9e326681fee37eb37ffd7916041dd8` compile. Les captures post-build à 1280 × 820, le retour de Browser vers Accueil par clic sur la même icône et les limites du framebuffer egui sont consignés dans la fiche de bascule.
