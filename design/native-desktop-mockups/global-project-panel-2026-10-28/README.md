# Panneau global Projets — 28 octobre 2026

## Décision

**Mise à jour ultérieure :** le titre actif ne reste plus dans l’en-tête commun. La demande précisée par la flèche le place dans le panneau, entre la recherche et la liste; voir la [fiche actuelle](../project-active-title-sidebar-2026-10-28/README.md). Les descriptions et captures ci-dessous documentent la première implémentation du panneau.

Le sélecteur de projet qui occupait la barre supérieure devient un panneau latéral global, placé à gauche du contenu. Une icône de panneau dans la barre commune l’affiche ou le masque; le titre du projet actif reste visible à côté. Le panneau reprend la recherche par numéro ou titre et la liste canonique des projets actifs. La ligne du projet courant est sélectionnée. Choisir une ligne conserve le routage et la synchronisation d’identité existants.

La largeur de première implémentation est de **260 points egui**. Le panneau est docké et réduit l’espace disponible; il ne flotte pas au-dessus de CEF. Il s’ouvre par défaut au démarrage. L’état fermé laisse le bouton global et le titre actif accessibles. Cette première étape n’implémentait pas de repli automatique; le comportement ajouté ensuite est décrit dans « Reflow responsive du Studio ».

## Sources et comparaison

- **Capture utilisateur** : la capture jointe le 28 octobre montre le Studio de montage, le projet **Expérience avec une bouteille Mirinda**, le menu du sélecteur ouvert, la recherche, les projets `00000009` à `00000013` et le dock Outils web à droite. Le cadre rouge est une annotation de la demande, pas un élément du produit.
- **Capture native avant changement** : `C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/73b70ac7a9feccf993b5ea3a139046e1b8eb17a3e7b013cfa716edda2e96e4a2.png`, 1920 × 1032, projet Mirinda, Studio, build alors ouvert non identifié, SHA-256 `32644841574c5b289a18d6ac344de5a7432cc5ee75325b36e4e01294ff0dc2df`.
- **Correspondance code/capture** : avant le changement, le titre du projet et sa liste venaient du sélecteur commun dans `src/app/shell_ui.rs`; `src/app/project_selector_ui.rs` filtrait le registre canonique par `folder_id` et titre. La capture montre bien le titre actif et ces lignes. Le snapshot live du 28 octobre à 03:16 UTC confirme l’ancienne version dans la fenêtre : le sélecteur est encore dans la barre, la vue Studio est **Timeline** et le dock est masqué. Son SHA-256 est `03d41e642cc36880cda7ac66b45c42f02245c199a1a950c70f00bf5c9f907049`; il ne valide pas le panneau nouvellement compilé.
- **Maquette** : [proposition.svg](proposition.svg), reconstruction déterministe du concept présenté avant le code, avec les libellés attestés par la capture et une seule liste de projets. Le panneau de 260 points prend la place nécessaire dans la surface; la maquette ne prétend pas être une capture native.

![Maquette du panneau global Projets](proposition.png)

**Capture native diagnostique** : [1280 × 820](capture-diagnostic-1280x820.png), SHA-256 `7996b9b1ba828353bb68f3cca94fe993ac01b83741db3ba56872e44eb2dbef27`. Elle montre le panneau ouvert, son champ de recherche, la liste, l’icône d’en-tête et le Studio décalé vers la droite. La capture egui ne contient pas les pixels du dock CEF, qui est masqué dans cet état. La liste est en haut : le projet Mirinda courant ne figure pas dans les lignes visibles, mais son titre reste dans la barre commune. Cette preuve vient du bundle diagnostique compilé et lancé avant la compilation standard; elle valide la disposition rendue, pas le comportement d’un clic de changement de projet.

## Spécification de présentation et d’interaction

- **Contexte global** : rangée supérieure existante inchangée, sauf remplacement du menu déroulant par l’icône d’ouverture/masquage et le nom actif tronqué. Info-bulle : **Afficher le panneau Projets** ou **Masquer le panneau Projets**.
- **Panneau** : fond de panneau du thème courant, filet séparateur, marge interne 12 × 10 points; largeur fixe 260 points. Titre **PROJETS**, champ **Rechercher par numéro ou titre…**, compte de projets/résultats, séparateur et liste défilante.
- **Ligne projet** : identifiant de dossier au-dessus du titre; ligne active avec le style de sélection egui du thème. Le titre long se replie dans la ligne; l’identifiant canonique complet reste disponible en info-bulle.
- **Recherche vide** : **Aucun projet trouvé**. Les projets archivés sont filtrés comme dans le sélecteur précédent.
- **Sélection** : même `try_activate_project_identity`; le projet actif, le brouillon CapCut et les surfaces liées restent synchronisés selon le contrat existant. La recherche s’efface après le changement.
- **Surface embarquée** : le dock egui consomme la largeur avant le viewport; l’état du panneau n’est pas transmis comme occlusion à CEF.
- **Écrans** : contrôle dans la barre commune de Studio, Navigateur et Outils web; panneau partagé également accessible dans les autres vues natives Windows.

## Revue et limites

La hiérarchie place le contexte et la recherche en haut, puis les destinations, ce qui rend la liste consultable sans ouvrir un menu flottant. L’icône garde l’accès au contrôle et le titre évite de perdre le contexte quand le panneau est fermé. La largeur fixe de 260 points est une décision initiale visible dans la capture large; elle peut compresser les outils en fenêtre étroite. Cette étape n’ajoute pas d’adaptation automatique, de raccourci clavier ni de persistance entre redémarrages. La recherche, le clic de sélection, le focus clavier, le défilement et le rendu aux seuils étroits restent à qualifier dans une fenêtre chargée avec ce bundle.

Le bundle de diagnostic `e15f6ec2de198c69a972e381e9a46b055563913faada58b2c8de93c0a41e287e` a été publié à 03:22:27 UTC; SHA-256 de l’exécutable `19007b2da1e9449c5068c8edc5901c0f7d6046fc578116d8fc2c2cf263227caa`. Le bundle standard final `0567a97d1951e8d464462c02fbc9d7b7ac7644e44131d0eab847921e6c671f24` a été publié à 03:39:07 UTC; SHA-256 de l’exécutable `04d7340c1d88e393bbdea627c6920932fc078b07a2f9d24f1c5d7d90b2583c2d`. La compilation standard passe avec 55 avertissements Rust et sans diagnostic GUI. Le raccourci du menu Démarrer pointe vers ce bundle. Lors de l’audit du bouton « + », `agent-control status` ne trouvait plus de session ouverte; la preuve live a été prise dans une instance distincte du binaire `target/debug`, avec un profil Desktop isolé. Elle ne valide pas le raccourci standard ni les actions de recherche/sélection du panneau. `rustfmt --check` et `git diff --check` passent; aucun test automatisé n’a été lancé.

## Déplacer le bouton Projets dans la barre de titre — 28 octobre 2026

**Demande utilisateur :** la flèche rouge désigne le repère décoratif « e » à gauche de la barre de titre native; la flèche jaune désigne le bouton **Afficher/Masquer le panneau Projets** dans la rangée blanche. Déplacer ce bouton à la place du « e » et retirer son ancienne occurrence. Les flèches sont des annotations de la capture; la demande textuelle définit l’action.

**Comparaison code/capture :** `native_titlebar.rs::app_mark` dessine un carré de 18 × 18 points avec la lettre « e » et ne déclenche aucune action. `shell_ui.rs::window_titlebar` le place avant les menus natifs. `project_selector_ui.rs::project_panel_control` dessinait le bouton de 32 × 30 points dans la barre commune et, dans le même contrôle, le titre du projet. La capture montre ces deux positions et les quatre menus. Le bouton peut tenir dans la barre de titre de 38 points; le clic doit rester hors de la zone de glissement de fenêtre.

**Maquette pré-code :** [déplacement du bouton dans l’en-tête](header-toggle-move-proposal.png), dérivé des libellés et contrôles visibles dans la capture fournie. Le bouton vert prend la place du repère « e »; la rangée blanche conserve Espace, le titre du projet, + et les onglets. Les menus Fichier, Modifier, Affichage, Aide et les commandes Windows restent à leur place.

Cette maquette représente uniquement la demande de déplacement de la bascule Projets. Le déplacement du « + » dans la barre de titre a été raccordé ensuite à la demande explicite de l’utilisateur; voir la [fiche du menu « + »](../titlebar-plus-move-2026-10-28/README.md).

![Maquette du bouton Projets déplacé dans la barre de titre](header-toggle-move-proposal.png)

**Spécification :** retirer `app_mark`; rendre au même emplacement le bouton de bascule existant avec son état ouvert/fermé et ses info-bulles; retirer le doublon de la rangée blanche tout en gardant le titre du projet actif. Le bouton conserve le même état global `project_panel_open`, sans modifier la liste, sa recherche ni le changement de projet. Cela enlève uniquement un repère décoratif et ne touche pas aux menus natifs ou aux commandes réduire/agrandir/fermer. La fenêtre ouverte n’est pas relancée automatiquement; la preuve post-build reste à prendre dans le bundle standard.

**Code modifié et preuve post-build :** `src/app/native_titlebar.rs` ne dessine plus le repère « e »; `src/app/shell_ui.rs::window_titlebar` rend la bascule en premier contrôle et met à jour `project_panel_open`; `src/app/project_selector_ui.rs` sépare le bouton du libellé du projet. Les trois en-têtes de la rangée blanche ne gardent que le libellé. Le build diagnostique `target/debug/track-content-desktop.exe` passe avec 51 avertissements et SHA-256 `B0832394F1FE67735199BBF5DF43636AC0C38033C537F50F948BACDACFF67E64`. La capture live recadrée dans la [revue du bouton « + »](../titlebar-plus-move-2026-10-28/README.md) montre aussi l’icône de bascule à gauche et confirme que le même build rend les changements de barre de titre ensemble. `rustfmt --edition 2024 --check` et `git diff --check` passent; la recherche, la sélection et les largeurs étroites du panneau Projets restent à qualifier. Aucun test automatisé n’a été lancé.

**Publication standard intégrant la bascule et le menu « + » — 28 octobre 2026 :** le bundle standard `53181b83acb098baae2b5a257336ea04def04994755c4c10f40f458ec95c16ab` a été compilé et publié; SHA-256 de l’exécutable `81ced5327166c1879d3e5fff2bd79161c3f519f23fa3be10b33ac0da686643aa`. Le build termine sans erreur avec 55 avertissements Rust, dont des imports/variables inutilisés dans plusieurs modules. Le raccourci Windows **Track Content Desktop** est activé vers ce bundle. L’ordonnanceur local attendait un bail mémoire et un build diagnostique; pour le build standard, le seuil local `TRACK_RESOURCE_MIN_FREE_MIB` a été temporairement fixé à 7168 Mio, sans changer la configuration persistante. Le contrôle ciblé `rustfmt --check` relève des différences de classement d’imports dans `shell_ui.rs`; `git diff --check` passe. Aucun test automatisé n’a été lancé. La fenêtre déjà ouverte n’a pas été relancée afin de préserver sa session; elle doit redémarrer pour charger ce bundle. Il n’y a donc pas de capture live post-build standard de cette version; la capture antérieure du menu « + » reste une preuve du bundle précédent.

## Refonte de la liste — 28 octobre 2026

**Demande utilisateur :** reprendre de zéro la présentation de la liste, jugée peu présentable. La portée est le contenu du panneau Projets.

**Maquette pré-code :** [refonte de la liste](list-redesign-proposal.png), rendue à 1280 × 820 sur la capture native diagnostique existante. Elle garde la largeur du panneau à 260 points, aligne les résultats à gauche, regroupe le compte avec le titre, ajoute une loupe décorative au champ et donne au projet actif un fond de sélection lisible. Les titres longs passent à la ligne; les 12 projets conservent l’ordre des captures.

![Proposition de refonte de la liste des projets](list-redesign-proposal.png)

La [spécification](list-redesign-spec.md) sépare les faits observés, le contenu, les comportements conservés et les limites de qualification. La nouvelle maquette conserve l’en-tête préexistant tel que rendu par la capture. Le déplacement du bouton dans la barre de titre reste un changement antérieur distinct, déjà présent dans le code local.

**Revue pré-code :** les 12 identifiants, titres disponibles, le compte, la recherche et la ligne active concordent avec les captures fournies et le code du panneau. Aucun bouton ou état métier n’est ajouté. Le rendu du clic, du focus clavier et de l’info-bulle reste à vérifier dans la fenêtre après compilation.

**Implémentation et contrôle post-build :** `src/app/project_selector_ui.rs::active_project_sidebar` aligne le titre, le compte, la recherche et les lignes sur le même axe; les cartes utilisent l’ID monospace, le titre complet repliable, les couleurs egui de sélection et le repère latéral. Le filtrage, l’ordre, l’identité sélectionnée et le routage existants sont conservés. Un premier snapshot a mis en évidence un défaut de troncature sur les titres multilignes : la seconde ligne disparaissait avec `Button::truncate()`. Le code a été corrigé pour laisser le bouton s’envelopper et grandir avec son texte; le snapshot intermédiaire est gardé dans `list-redesign-post-build-diagnostic-1280x820.png`.

Le premier snapshot corrigé utilisait le bundle `6f3d7b74ac2ad738ff9df997425539801fc4069d074e9f2122d9559b35cc91bb`, SHA-256 exécutable `639ddd047da91fcb1a169bc7b3645f51a23e435f89319be021e895ff1afd6acd`. Après la contre-revue, la validation clavier **Entrée** a été préservée dans le panneau et compilée dans le bundle diagnostique final `872cae5afa7479c7269a5b2123845636c83edbf17a2140b77c1cf0856f255664`; SHA-256 exécutable `86c722ed4dffcabd9dbb5f621833b9e5cd1d952f56b1bbe9ba10258ba550a4d9`. La compilation passe avec 51 avertissements Rust. La capture native finale [1280 × 820](list-redesign-final-bundle-diagnostic-1280x820.png), SHA-256 `82EA2433CE76C34DDCB4424349F246EB4099AA325616010BB0EEB8E52D50E336`, montre le panneau en thème sombre avec trois projets synthétiques du fixture `editing-studio-project-picker`; le texte et l’état actif sont visibles. Le fixture ne charge pas le registre réel de 12 projets; leur densité à 1280 × 820 est montrée seulement dans la maquette [list-redesign-proposal.png](list-redesign-proposal.png). La capture qualifie le rendu du composant, pas le clic, la recherche, le focus, Entrée, le défilement ou le reflow étroit. Le changement de barre de titre préexistant apparaît aussi dans la capture; la maquette de liste n’en modifie pas l’en-tête. `rustfmt --check` et `git diff --check` ciblés passent; aucun test automatisé n’a été lancé.

## Reflow responsive du Studio — 28 octobre 2026

La [fiche et la proposition à 1274 × 819](responsive-1274x819/README.md) traitent l’état où Studio, Projets et Outils web sont simultanément ouverts. Sous 1350 points egui, avec le dock droit visible, Projets se replie à l’entrée en disposition compacte; le nom actif et le bouton dans la barre de titre restent disponibles. Le dock CEF demeure à droite. S’il est rouvert manuellement, le budget retranche les 260 points de Projets et réduit le dock droit jusqu’à 330 points lorsque nécessaire.

Le changement est dans `src/layout.rs`, `src/app/shell_ui.rs`, `src/app/app_state.rs`, `src/app/project_selector_ui.rs` et l’appel responsive avant la barre de titre dans `src/app.rs`. Une revue source indépendante ne relève pas de défaut bloquant. La capture utilisateur mesure 1274 × 819 pixels physiques, sans facteur DPI ni identité de build; elle n’établit pas le comportement de la disposition responsive. Le bundle standard actuel et la bascule de barre de titre sont vérifiés dans l’[audit visuel live](#audit-visuel-de-la-barre-de-titre--bundle-standard--28-octobre-2026). Le dock CEF n’apparaît pas dans les snapshots framebuffer egui.

## Audit visuel de la barre de titre — bundle standard — 28 octobre 2026

L’application visible a été lancée depuis le bundle standard `53181b83acb098baae2b5a257336ea04def04994755c4c10f40f458ec95c16ab` dans un profil isolé sous `work/native-ui-titlebar-final-audit-20261028/TrackContent/Desktop`. `agent-control status` a confirmé le processus `41192`, la session `1de57b0b-12a8-489c-8c5f-f11b53e99959`, l’écran **Studio de montage**, le projet **Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi**, un viewport de `1280 × 820` points et `pixels_per_point: 1`; le runtime du bundle a été validé.

Les trois fichiers sont des captures `agent-control snapshot` prises dans cette instance, portée `egui_framebuffer` :

- [Panneau Projets ouvert](live-audit-2026-10-28/titlebar-projects-open-1280x820.png), SHA-256 `44b3c7811235295a4196680db34e04876655d6de405b554a56cdaf9958c5466f`.
- [Panneau Projets masqué](live-audit-2026-10-28/titlebar-projects-hidden-1280x820.png), SHA-256 `1d16ca0b7f6cf3bc095ebfb4af44ed47f33b4fb9ba3871ab4023d80cd0971be2`.
- [Menu « + » ouvert](live-audit-2026-10-28/titlebar-plus-menu-open-1280x820.png), SHA-256 `1b7727d1b05e767efa4f121c37587f910a956373ce8718c4d72320eab1aa1660`.

L’entrée native à `(16, 19)` masque et réaffiche le panneau depuis **Studio de montage**; le clic à `(1057, 19)` ouvre **OUTILS LOCAUX** avec les entrées existantes. La bascule, son état et le menu ont donc été vérifiés dans le bundle standard; aucune correction de code supplémentaire n’a été nécessaire. Le profil isolé affiche les identifiants de projets sans leurs titres dans la liste et un message de récupération de **Outils web**; ces données ne valident pas le contenu du registre du profil utilisateur. Les captures egui n’incluent pas les pixels enfants CEF/WebView2. Aucun test automatisé n’a été lancé.

## Audit live final de la liste — bundle `605ddf…` — 28 octobre 2026

![Capture native du panneau Projets après correction](live-audit-2026-10-28/project-list-after-final-bundle-1280x820.png)

La capture [1280 × 820](live-audit-2026-10-28/project-list-after-final-bundle-1280x820.png) provient de la fenêtre réelle lancée depuis le bundle standard `605ddf26405899eca847abbdca335dc7585278bcc363d8729a2a22a2dfc4d6fb`; SHA-256 de l’exécutable `1bf832a8c5e8b3a4d16b8a47b2505c7c788c23e2a85f3e280c82ccd2d138ffd8`. Le viewport fait 1280 × 820 points, à 1 pixel par point. Le SHA-256 du PNG est `790d73e5d2c9b2b34c05ff079886ed62327ecf4ce3a5c4a59a0ccac86f4ae04e`.

L’audit de cette fenêtre a révélé que `.frame(true)` ne rendait pas de cadre aux boutons `Button::selectable(false)` inactifs. `.frame_when_inactive(true)` a été ajouté. La capture confirme maintenant les cartes et leurs contours, la sélection de `00000012`, les 12 projets actifs dans l’ordre du registre et le dernier résultat `00000013` entièrement visible. L’archivé reste exclu. Le panneau a été ouvert dans le Studio; le dock droit est masqué à cette largeur compacte.

Pour préserver le profil réel pendant la relance, l’instance de preuve utilise un profil Desktop temporaire. Le dossier canonique `project/` a été lu sans modification; la base SQLite du profil utilisateur a été ouverte en lecture seule, puis seules les lignes `project_registry` ont été copiées vers la base temporaire. L’application peut exécuter sa synchronisation automatique au démarrage dans ce profil; aucune commande de synchronisation métier n’a été lancée manuellement. La base temporaire n’avait pas de montage enregistré, donc la zone centrale du Studio est vide; cette limite ne touche pas le rendu du panneau. Le build standard `Build-AgentUpdate.mjs --diagnostics` termine sans erreur avec 53 avertissements Rust. La revue visuelle confirme les lignes et la sélection; la recherche, la sélection par clic sur une ligne, Entrée, l’infobulle et les autres largeurs restent à qualifier. Aucun test automatisé n’a été lancé.
