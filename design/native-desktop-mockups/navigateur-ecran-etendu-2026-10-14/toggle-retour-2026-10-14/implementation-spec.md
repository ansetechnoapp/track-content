# Spécification — bascule de l’écran Navigateur

## Page, état et sources

- Page : écran natif `Screen::Browser`, **Navigateur**.
- Viewport de maquette : 1920 × 1005 points (1 pixel par point), cadrage egui sans barre de titre Windows.
- Référence : [snapshot du Navigateur](baseline-browser-1920x1005.png), pris depuis l’application ouverte le 14 octobre 2026; empreinte d’image `91148e981c08992bbd05b75efd94fd86be600463d38208ceda7aad99b7ad0f83`.
- Source d’implémentation : `native/track-content-desktop/src/app/shell_ui.rs::TrackContentApp::menu_bar`; état d’onglets : `native/track-content-desktop/src/app/app_state.rs::ShellUiState`; types d’onglets : `native/track-content-desktop/src/app.rs::WorkspaceTab`.
- Le SHA du pointeur de build était `57e62c818e39b498460a6c0bbf2494bd564c83e995986136239c4485f428f76f`, mais `agent-control` n’expose pas le chemin ou le SHA du processus chargé. La capture est fraîche et provient du Desktop ouvert; une correspondance binaire exacte n’est pas affirmée.

## Modification visuelle

Sur `Screen::Browser` seulement :

1. Ne pas rendre le `ComboBox` **Navigateur**. Les menus, onglets d’espace, l’icône **Contexte actif** et les contrôles d’ancrage restent masqués, comme aujourd’hui.
2. Garder l’icône de navigateur active et la déplacer à l’extrémité droite avec la marge habituelle de la barre supérieure.
3. Donner au bouton l’infobulle **Revenir à l’écran précédent** tant que `Screen::Browser` est actif.

Sur les autres écrans, garder le sélecteur et ses destinations actuelles; quand l’icône s’y trouve, son infobulle est **Ouvrir le navigateur intégré**. Le bouton reste la même icône et le même contrôle.

## Comportement

- Depuis n’importe quel écran, cliquer l’icône mémorise l’onglet actuellement actif, puis ouvre ou active l’onglet Navigateur existant.
- Dans `Screen::Browser`, cliquer de nouveau active l’onglet mémorisé. Les écrans Module et Ressource Stickman reviennent avec leurs identifiants sélectionnés.
- Si l’onglet mémorisé a été fermé pendant que le Navigateur était ouvert, le recréer à partir de son `WorkspaceTab` mémorisé et l’activer. Si aucune cible n’existe (par exemple, navigation directe vers Browser sans passage par le bouton), revenir au dernier écran natif valide, puis à Accueil.
- Après le retour, effacer la cible mémorisée. Le clic suivant depuis cet écran mémorisera la nouvelle cible.
- Conserver l’onglet CEF, sa session, les préférences de disposition, les données et l’état des autres surfaces. Le trajet depuis Outils web garde le mécanisme existant de préparation asynchrone avant le départ de sa WebView.

## Comparaison et points d’acceptation

- La référence montre le sélecteur et l’icône active. La maquette [PNG](mockup-browser-sans-selecteur-1920x1005.png) montre seulement la suppression du sélecteur et le repositionnement de l’icône; toutes les autres régions du framebuffer sont conservées.
- Le snapshot egui n’inclut pas la fenêtre enfant CEF. L’absence de page dans le PNG n’est pas une proposition de changer le contenu du Navigateur.

## Revue après implémentation

- Le build `gui-diagnostics` a compilé et a été activé sous le SHA-256 `9f832865a87a6f6ab252cd8dde6197457b9e326681fee37eb37ffd7916041dd8`. Les avertissements de compilation concernent la cible `main.rs` partagée et des membres CEF déjà signalés; aucune erreur de compilation.
- [Capture Navigateur 1280 × 820](post-build-browser-1280x820.png), SHA-256 `a1b6cb0b7762c7f276a331b717e3d51ee2059718203cf3ee264b9e8b009aaa62` : l’icône active est seule à droite; le sélecteur est absent. Le titre, Flow, le projet, les commandes médias, Favoris, le rail de pages et le bandeau restent visibles selon l’état et le code. Les pixels de la page CEF ne sont pas dans le framebuffer.
- [Capture Accueil 1280 × 820](post-build-home-1280x820.png), SHA-256 `a4643f2f468192f43963ad772720fe69b1fddd0291c549ee0101e28711db1c44` : le sélecteur **Atelier natif** et le groupe d’icônes réapparaissent hors du Navigateur.
- Dans la fenêtre relancée, un clic réel sur l’icône depuis Accueil a ouvert Navigateur; un second clic a réactivé l’onglet Accueil et le dock Navigateur précédent. Les reçus `agent-control` rapportent successivement `screen: browser` puis `screen: home`.
- Le code audit confirme que le shell mémorise le `WorkspaceTab` actif avant toute activation de Browser, puis réactive cette cible au retour; les ID Module/Ressource sont inclus, et une cible absente est recréée. Le code de l’infobulle est présent, mais son affichage au survol n’a pas été capturé. `rustfmt --check` et le `git diff --check` ciblé passent. Aucun test automatisé n’a été lancé.
- L’audit complémentaire a corrigé l’ordre de garde pendant une sortie asynchrone d’Outils web : une activation refusée pendant qu’une destination est déjà en attente ne peut plus remplacer la cible de retour du Navigateur. `rustfmt --check` et `git diff --check` passent après cette correction. La recompilation correspondante est en attente du budget mémoire partagé (8,2 Gio libres pour environ 11 Gio requis); le SHA ci-dessus et les captures attestent le build de l’implémentation visuelle avant ce garde supplémentaire.
