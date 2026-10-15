# Navigateur — marges adaptatives et relance conditionnelle — 14 octobre 2026

## Écran et état

Écran ciblé : `Screen::Browser`, avec deux onglets Google et une page CEF active. La capture jointe montre le bouton isolé **Réessayer** alors que le profil de favoris n’a pas encore créé son fichier. Le cadre vert et la flèche rouge sont des annotations utilisateur, pas des éléments de l’interface. Le PNG de départ est archivé dans `baseline-user-annotated.png`; son build n’est pas identifié.

## Comparaison code–capture

La capture correspond au rendu déclaré par le code : `app.rs` donne une marge nulle à `CentralPanel` sur `Screen::Browser`; `browser_tab_rail.rs` réserve 4 px de chaque côté du rail; `sites.rs::browser_bookmark_status_ui` affiche **Réessayer** pour les états `stale` et `unavailable`. Le worker des favoris utilise pourtant `unavailable` quand le profil CEF n’a pas encore de fichier `Default/Bookmarks`, et relit ensuite automatiquement ce fichier toutes les trois secondes. Le bouton seul apparaît parce que le texte et l’erreur sont déplacés dans le bandeau inférieur sur cet écran.

## Proposition et contrat

- Poser des marges de page adaptatives autour du Navigateur : 16 points horizontal / 12 points vertical à partir de 1200 points de largeur, 10 / 8 points entre 640 et 1199, puis 6 / 6 sous 640. Eguis mesure ces bornes en points; les images de la maquette sont rendues à l’échelle 1.
- Dans le rail titré, laisser 8 px de retrait horizontal et 10 px en haut et en bas; conserver 4 px autour du rail compact de 44 px pour que les icônes et le bouton `+` restent utilisables.
- Conserver le repli du rail sous 560 px, les titres selon la largeur utile et la poignée de redimensionnement existante. Le bouton de relance n’est visible qu’après une erreur de lecture récupérable; il se masque pendant une tentative active et revient si elle échoue. L’absence attendue du fichier pendant l’initialisation du profil n’est pas une relance utile; l’interrogation automatique continue. Le lecteur distingue ces situations par un type d’erreur, pas par le texte affiché.
- Ne pas changer l’ordre ni les actions du navigateur, les libellés de page ou le chrome CEF. Les avertissements existants restent dans le bandeau inférieur.

`proposal-wide-normal.png` réutilise le contenu Google de la capture utilisateur, retire ses annotations de la maquette, puis montre les retraits extérieurs et intérieurs proposés sans **Réessayer** en état d’initialisation. `responsive-rail-states.png` compare un rail titré et le rail compact à icônes; le contenu CEF y est laissé neutre. Les textes de page « Google » reprennent la capture utilisateur.

## Revue

La maquette a été comparée au rendu et aux conditions du code cités ci-dessus. Le bouton est retenu pour un échec de lecture récupérable, y compris si le dernier état valide reste affiché (`stale`). Il disparaît lorsque les favoris sont synchronisés, pendant les états de lecture et tant que le profil n’a pas encore créé le fichier de favoris, même si un cache est conservé. La capture fournie est un état réel mais sans identité de build.

L’audit de suivi a corrigé deux écarts : le retrait vertical suivait la hauteur mais ignorait le palier de largeur 640–1199 points; le code applique maintenant 8 points dans cette plage, 6 sous 640 et 12 à partir de 1200, avec réduction à 6 dans une fenêtre basse. Le padding intérieur du rail est aussi borné à la moitié de l’espace disponible afin qu’une fenêtre très basse ou étroite ne produise pas de rectangle inversé.

La capture [post-audit egui à 1280 × 820](post-audit-final-egui-1280x820.png) vient du build diagnostic `ccdf0d5516ae7f5b3320c991aac6fd15606311210c303d7ca1a5e7223585d829`, compilé et activé après ces corrections. Elle montre l’écran Navigateur, les deux onglets Google restaurés, les nouveaux retraits du rail et du contenu principal, sans **Réessayer** dans l’état courant. Son SHA-256 est `bf9842f2cb50b80ae4af6e8376394fc07168a511f3bed3ffb27612bee1785154`. Le framebuffer ne contient pas le HWND enfant CEF; la page web n’est donc pas évaluée par cette capture. L’échec récupérable n’a pas été forcé. Les largeurs intermédiaires et compactes restent illustrées par la planche responsive et les seuils du code, sans capture native redimensionnée.

`rustfmt --check` ciblé sur les quatre sources Rust modifiées et `git diff --check` passent. Le contrôle global `cargo fmt --check` signale aussi une ligne préexistante dans `src/app/work_panel_ui.rs`, non modifiée pour cette tâche. Aucun test automatisé n’a été lancé.
