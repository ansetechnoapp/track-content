# Retrait du bouton permanent « Ouvrir » — 14 octobre 2026

## Écran et état

- Écran principal : `Screen::Browser`, **Navigateur**.
- Le même en-tête est partagé par le dock **Navigateur** de Sites.
- État de référence : navigateur chargé, commandes Flow visibles, aucun média sélectionné.
- Capture native de référence : `baseline-open-button-1920x1005.png`, 1920 × 1005, prise depuis la fenêtre ouverte par `agent-control snapshot` le 14 octobre 2026. SHA-256 : `982e0c916d5a400b0581aeea10aee068ec4d6db884ebd5c346c5deeb069b1539`.

La capture est le framebuffer egui de la fenêtre. Elle confirme le bouton **Ouvrir** et l’ordre des contrôles dans l’en-tête; elle n’inclut pas les pixels du HWND CEF enfant. La capture fournie par l’utilisateur montre séparément une page Google chargée, mais ne fournit pas l’empreinte du build.

## Proposition

- Supprimer **Ouvrir** de l’en-tête permanent dans les deux usages du composant.
- Conserver **Favoris**, **Sélectionner les médias** et **Importer (N)**. Dans l’état normal, ces contrôles se réalignent vers le bord droit.
- Si le démarrage CEF échoue et qu’aucune vue active ne subsiste, afficher **Réessayer** dans le panneau d’erreur. Le bouton reprend la page demandée ou la page d’accueil via le même `SitesWorkspace`.
- Ne pas afficher la relance pendant le démarrage, la fermeture du processus, ni lorsque le navigateur fonctionne.
- Ne pas modifier les onglets, l’adresse, le profil, le projet, la sélection ou les favoris.

## Maquette et revue

`navigateur-sans-bouton-ouvrir.png` est une composition déterministe fondée sur la capture native. Elle efface uniquement la rangée de commandes concernée, puis replace à droite les trois contrôles conservés. Le reste des pixels est conservé. Le navigateur enfant CEF est absent de la capture egui; l’image ne prétend donc pas valider son rendu.

La proposition a été comparée avec `sites.rs::browser_header_actions_ui`, `browser_error_panel_ui` et le cycle de démarrage de `FlowBrowser`. Après reconstruction, comparer le même état à une nouvelle capture native et vérifier séparément le cas d’échec de démarrage.

## Vérification post-build

Le processus Desktop actif au moment de la capture utilisait le binaire `9e0b377d5e61b6fc5097d1bbdf076758cf7aa65e44e739e5894fe2ab675c339b`. La capture [post-build-header-1280x820.png](post-build-header-1280x820.png), prise sur l’Accueil avec le dock Navigateur ouvert, montre **Favoris** seul dans l’en-tête : le bouton permanent **Ouvrir** n’est plus présent. SHA-256 de l’image : `a02d8b183c58a1d36ef747b863d93da8c663ffc6224388796b07ae7e3876bece`.

Le snapshot confirme le rendu egui du bandeau, mais n’inclut pas les pixels de la fenêtre enfant CEF. Le scénario d’échec terminal n’a pas été provoqué dans la session active; la visibilité conditionnelle de **Réessayer** a été revue dans le code et reste à confirmer par une capture d’erreur dédiée.

## Points d’acceptation

1. En fonctionnement normal, **Ouvrir** n’apparaît ni dans l’écran **Navigateur**, ni dans le dock.
2. En échec terminal de démarrage sans vue active, le panneau d’erreur propose **Réessayer**.
3. Le bouton de relance est absent pendant un démarrage ou une fermeture en cours.
4. La relance utilise l’adresse/page déjà demandée; elle n’ouvre pas de navigateur externe.
5. **Favoris**, les commandes médias, l’onglet et le profil CEF restent utilisables.
