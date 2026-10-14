# Spécification — barre allégée de l’écran Navigateur

## État et preuves avant modification

- Page concernée : `Screen::Browser`, écran natif **Navigateur**.
- Capture de référence : `user-capture-red-boxes-1920x1024.png`, fournie par l’utilisateur. Elle montre l’écran Navigateur ouvert sur Google avec les zones à retirer encadrées en rouge.
- Le code actuel place ces éléments dans `TrackContentApp::menu_bar` (`src/app/shell_ui.rs`) : menus **Fichier**, **Modifier**, **Affichage**, **Aide**; bande d’onglets d’espace; commandes d’ancrage inférieur et droit. Ils sont visibles alors que le panneau commun ne l’est pas.
- `agent-control.mjs status` rapporte `running: false`; la capture source ne fournit pas l’empreinte du binaire. Le code et la capture utilisateur sont donc comparés, mais cette capture ne prouve pas le rendu d’un build précis.

## Comportement retenu

Sur `Screen::Browser` seulement, masquer :

- les menus **Fichier**, **Modifier**, **Affichage** et **Aide**;
- les onglets d’espace **Accueil agents**, **Projets**, **Nouvelle production**, **Navigateur** et leurs boutons de fermeture;
- l’icône **Contexte actif**;
- les commandes d’ancrage **En bas** et **À droite**.

Garder visibles : la barre de titre Windows, le sélecteur de section **Navigateur**, l’icône **Navigateur**, et le contenu de l’écran Navigateur. Le sélecteur permet toujours de quitter cette destination. Les éléments masqués réapparaissent sur les autres écrans. Aucune préférence, session, page CEF ou état d’onglet n’est modifié.

## Revue de l’image

`navigateur-entete-epuree.png` est une composition déterministe basée sur la capture fournie. Elle retire les pixels des deux zones encadrées, y compris leur marquage rouge; les autres pixels restent identiques. Les contrôles qui restent visibles correspondent aux contrôles hors cadres dans la capture et au code de `menu_bar`. L’image est une proposition de contenu, pas une capture post-build ni une preuve de repositionnement exact après suppression.

## Vérification post-build

- Le build `gui-diagnostics` après correction a réussi avec le binaire SHA-256 `9e0b377d5e61b6fc5097d1bbdf076758cf7aa65e44e739e5894fe2ab675c339b`.
- L’audit de la première capture post-build a révélé une erreur d’interprétation : l’icône **Contexte actif** était dans le cadre rouge de droite mais restait visible. Elle est maintenant masquée sur `Screen::Browser`.
- `post-audit-browser-minimal-shell-1280x820.png` confirme que les menus, onglets d’espace, icône **Contexte actif** et commandes d’ancrage sont absents; le sélecteur de section et l’icône **Navigateur** restent accessibles.
- `post-audit-shell-restored-home-1280x820.png` confirme le retour des menus, onglets, icône de contexte et commandes d’ancrage sur **Accueil**.
- L’état capturé par `agent-control` est `screen: browser`, `destination: browser`, `panel.visible: false`. Les snapshots contiennent seulement le framebuffer egui; l’enfant CEF est capturé séparément et n’a pas été inspecté pour cette tâche.
- Aucun test automatisé n’a été lancé.
- Aucun test automatisé n’a été lancé.

## Points d’acceptation

1. Dans `Screen::Browser`, aucun des menus, onglets d’espace, de l’icône **Contexte actif** ou des deux contrôles d’ancrage n’est rendu.
2. Le sélecteur **Navigateur** et l’icône **Navigateur** restent disponibles.
3. En quittant `Screen::Browser`, les menus et onglets d’espace retrouvent leur comportement actuel.
4. Le corps de l’écran et l’état du navigateur partagé restent inchangés.
