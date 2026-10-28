# Barre de titre — déplacement du bouton « + » — 28 octobre 2026

## Demande et décision

La demande du 28 octobre déplace le bouton « + » depuis la rangée d’espace et d’onglets vers l’emplacement visé par la flèche jaune. La flèche rouge désigne bien le bouton « + ». La flèche jaune aboutit sur l’icône **Contexte actif** de la barre de titre. Le « + » prendra cette position; **Contexte actif** restera disponible et se décalera d’un emplacement vers la gauche.

Cette décision remplace la note du 19 octobre selon laquelle le « + » n’était pas visé par le déplacement des commandes de barre de titre.

## Maquette pré-code

![Capture du bandeau actif et proposition du déplacement](pre-code-proposal-live.png)

La partie **AVANT** est un extrait déterministe de la capture egui de la session Desktop active. La partie **PROPOSITION** reprend le même extrait, retire le bouton de la rangée d’espace, décale les onglets et place « + » dans le titre au slot actuel de **Contexte actif**. Le cercle jaune est une annotation. La proposition n’est pas une capture du code modifié. La première esquisse déterministe reste conservée dans `pre-code-proposal.png`.

La capture utilisateur mesure 1919 × 1034 px et porte l’horodatage local du 28 octobre 2026 à 04:17; ses flèches sont des annotations, pas des commandes produit. Son identité de build n’est pas exposée.

**Capture pré-code de la session active :** `agent-control.mjs snapshot` a enregistré le framebuffer egui à 1280 × 820 points, `pixels_per_point: 1`, sur **Studio de montage → Texte & audio**, dock droit **Navigateur** visible, projet **Expérience avec une bouteille Mirinda**. L’image complète reste dans `Desktop/agent-snapshots`; le fichier lié ici ne garde que les 74 px supérieurs. Le SHA-256 de l’image complète est `b3478919b8193116a56de729711d47d18c2ca126c5eb822b6711c341ce50743b`. Le processus venait de `target/agent-updates/e15f6ec2de198c69a972e381e9a46b055563913faada58b2c8de93c0a41e287e/track-content-desktop.exe`, SHA-256 `19007B2DA1E9449C5068C8EDC5901C0F7D6046FC578116D8FC2C2CF263227CAA`, démarré à 04:23:50. Le `shell_ui.rs` du checkout a une heure de modification de 04:24:50; la capture n’est donc pas déclarée identique à tout le checkout courant. Le bloc `window_titlebar` et `native_titlebar.rs::workspace_action_buttons_ui` sont inchangés dans les modifications présentes et leur ordre visuel correspond à cette capture. L’état live était **Texte & audio**, pas **Timeline**; aucune navigation n’a été faite pour ne pas perturber la session active.

**Comparaison code/capture pré-code :** le checkout place encore `work_panel_add_menu` dans `top_toolbar` sous Windows. La barre de titre rend **Navigateur**, **Contexte actif**, **À droite**, **En bas**. La capture active confirme ces deux emplacements et montre le bouton de projet partagé issu des changements en cours du checkout. La proposition ne redessine pas ce bouton; elle porte seulement sur le « + » et les onglets.

## Spécification d’implémentation

- Sur les écrans Windows qui affichent les commandes globales, l’ordre devient **Navigateur**, **Contexte actif**, **+**, **À droite**, **En bas**, puis les commandes de fenêtre.
- Le « + » occupe le slot actuel de **Contexte actif** dans la capture. Le groupe reste aligné à droite devant les commandes de fenêtre; les commandes qu’il contient restent présentes.
- Retirer le « + » de la rangée supérieure de l’espace sur ces écrans. Les onglets de l’espace utilisent l’espace libéré.
- Garder le menu existant **OUTILS LOCAUX**, ses entrées, ses actions et son info-bulle. Ne pas créer un second menu ni changer les vues ouvertes.
- Garder la barre spécialisée d’**Outils web**, qui possède son propre « + ». Dans **Navigateur**, conserver seulement l’action Navigateur déjà affichée. Sur les plateformes sans barre de titre Windows personnalisée, garder le « + » à sa place actuelle.
- L’ajout d’un bouton de 32 points réduit d’autant la zone de déplacement au centre de la barre de titre; les commandes de fenêtre restent ancrées au bord droit.

## Implémentation et build

`app/native_titlebar.rs::workspace_action_buttons_ui` place le menu « + » après **Contexte actif**. Le groupe reste aligné à droite : le « + » prend donc l’ancien slot de **Contexte actif**, qui se décale à gauche, tandis que **À droite** et **En bas** gardent leur ancrage. `app/shell_ui.rs::window_titlebar` réutilise `work_panel_add_menu` et ses trois actions existantes; la rangée commune ne dessine plus le menu sur Windows. La barre propre à **Outils web** garde son « + », comme les dispositions non-Windows.

Le build `cargo build --locked --offline --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --features gui-diagnostics --bin track-content-desktop` passe en 1 min 04 s. Il produit `native/track-content-desktop/target/debug/track-content-desktop.exe`, SHA-256 `B0832394F1FE67735199BBF5DF43636AC0C38033C537F50F948BACDACFF67E64`, avec 51 avertissements Rust, le même total que le build de référence. `rustfmt --edition 2024 --check` sur les deux fichiers Rust et `git diff --check` passent. Aucun test automatisé n’a été lancé.

## Revue de l’application après build

Le binaire compilé `native/track-content-desktop/target/debug/track-content-desktop.exe` (SHA-256 `B0832394F1FE67735199BBF5DF43636AC0C38033C537F50F948BACDACFF67E64`) a été lancé le 28 octobre dans une fenêtre réelle. `agent-control status` identifie la session `90af57f1-0c70-4703-8530-f96533be531c`, écran **Studio de montage**, **Frame**, dock droit **Navigateur**, aucun projet actif, viewport 1280 × 820 points et `pixels_per_point: 1`. Le profil Desktop est isolé sous `work/native-ui-titlebar-plus-audit-20261028/TrackContent/Desktop`; le registre partagé a toutefois rempli le panneau Projets avec 12 entrées. Les recadrages ci-dessous omettent cette liste.

Les deux images sont des recadrages du framebuffer egui produit par `agent-control snapshot`, sans annotation ni retouche. Le snapshot complet fermé a le SHA-256 `E3561F99F4A2999AB628FBB45EF77F80587B74F751C17715420C59C4B0DC3BAE`; le snapshot complet avec menu ouvert a le SHA-256 `A3B8C80A66C5F9D1F63448FF187F71A340BDD1A2C06D74FAD5B722BDDB7EE213`. Les fichiers recadrés ont respectivement les SHA-256 `1499A487893E2EA3C787535A6F5D8CC604EA82ED04294658F9F4081889422116` et `28A9C195675FAF0BDEB24A4819FB32D5AD28F5BB6180C3DF34405634F1B3893B`. Les originaux restent dans le profil isolé sous `Desktop/agent-snapshots`.

**Barre fermée :** le « + » apparaît après **Contexte actif**, dans son ancien slot; **À droite** et **En bas** restent ancrés au même bord. Le bouton n’apparaît plus dans la rangée Espace/onglets.

![Capture réelle de la barre de titre après build](post-build/application-titlebar-closed-1280x74.png)

**Menu vérifié :** un clic d’audit `agent-control input` à `(1058, 19)` points egui ouvre le menu du « + ». La capture montre **OUTILS LOCAUX**, **Agents**, **Navigateur intégré**, **Terminal**, **Journal**, **Ports**, **Sortie**, **Nouveau terminal** et **Ouvrir une image ou une vidéo…**. Les actions restent reliées aux gestionnaires existants dans `window_titlebar`.

![Capture réelle du menu « + » ouvert](post-build/application-menu-open-330x400.png)

La preuve vient du rendu live de la build dont l’empreinte est indiquée ci-dessus, pas de la maquette pré-code. `agent-control` rapporte `scope: egui_framebuffer`; les pixels du navigateur CEF/WebView2 ne sont pas inclus. **Navigateur** et les variantes non-Windows ont été vérifiés dans le code, pas ouverts pendant cette revue. Le code et la capture ne montrent pas d’erreur sur le déplacement; aucune correction supplémentaire n’a été nécessaire. Après la demande de fermeture normale, le contrôle du document `/tools?tool=reuse` a d’abord tardé; après attente, `agent-control status` a confirmé `running: false`. La fenêtre d’audit s’est donc fermée sans arrêt forcé et son profil Desktop était isolé.

## Critères de revue

1. **Vérifié dans la capture post-build :** le « + » est entre **Contexte actif** et **À droite**, dans le slot marqué par la flèche jaune.
2. **Vérifié dans la capture :** **Contexte actif**, **À droite**, **En bas** et **Navigateur** restent affichés; leur chemin d’action n’a pas été remplacé.
3. **Vérifié dans les deux états capturés :** le « + » a quitté la rangée d’espace et le clic ouvre le même menu local et ses entrées.
4. **Vérifié dans le code seulement :** Outils web conserve son bouton distinct; Navigateur garde son action unique; la disposition non-Windows reste dans `top_toolbar`.

La maquette a été comparée au code et à la capture avant implémentation. La revue visuelle live de la build est terminée à 1280 × 820; les autres plateformes et états responsive ne sont pas qualifiés par cette capture.

## Bundle standard avec la bascule Projets — 28 octobre 2026

Une compilation standard ultérieure intègre aussi le déplacement demandé du bouton **Afficher/Masquer le panneau Projets** : il remplace le repère « e » tout à gauche, avant les menus natifs. L’ordre des commandes dans le groupe droit reste **Navigateur**, **Contexte actif**, « + », **À droite**, **En bas**. Le menu « + » réutilise `work_panel_add_menu` et ses actions existantes; il n’est plus dupliqué dans la rangée commune Windows. Outils web garde son bouton spécialisé et la disposition non-Windows conserve le menu dans sa rangée.

Le bundle standard `53181b83acb098baae2b5a257336ea04def04994755c4c10f40f458ec95c16ab` a réussi avec 55 avertissements Rust; SHA-256 de l’exécutable `81ced5327166c1879d3e5fff2bd79161c3f519f23fa3be10b33ac0da686643aa`. Le raccourci **Track Content Desktop** a été activé pour ce bundle. Le build a utilisé temporairement `TRACK_RESOURCE_MIN_FREE_MIB=7168` pour obtenir le bail de compilation; la valeur persistante du système n’a pas été changée. `git diff --check` passe. `rustfmt --check` ciblé signale seulement le classement de certains imports dans `shell_ui.rs`. Aucun test automatisé n’a été exécuté.

À la publication, la fenêtre Desktop déjà ouverte n’a pas été relancée; il faut la redémarrer pour qu’elle charge le bundle standard. Les images post-build plus haut attestent le menu « + » dans le build diagnostique précédent; l’audit live ultérieur du bundle standard est consigné ci-dessous.

## Audit live du bundle standard — 28 octobre 2026

Une instance réelle du bundle standard combiné a ensuite été lancée avec un profil isolé pour vérifier l’interaction. À `1280 × 820` points (`pixels_per_point: 1`), la capture [barre et panneau ouverts](../global-project-panel-2026-10-28/live-audit-2026-10-28/titlebar-projects-open-1280x820.png) montre la bascule à la place du repère « e »; [panneau masqué](../global-project-panel-2026-10-28/live-audit-2026-10-28/titlebar-projects-hidden-1280x820.png) confirme le reflow; [menu « + » ouvert](../global-project-panel-2026-10-28/live-audit-2026-10-28/titlebar-plus-menu-open-1280x820.png) montre les actions réutilisées. Les interactions ont été envoyées à la fenêtre avec `agent-control input`, puis les captures ont été prises par `agent-control snapshot` depuis la session `1de57b0b-12a8-489c-8c5f-f11b53e99959` et le bundle `53181b83acb098baae2b5a257336ea04def04994755c4c10f40f458ec95c16ab`.

La bascule a masqué et réaffiché Projets dans Studio; le « + » a ouvert **OUTILS LOCAUX**. Aucun défaut sur ces contrôles n’a été constaté, donc aucune correction après audit n’a été nécessaire. La liste de projets du profil isolé ne contenait que les identifiants, et l’instance affichait un message de récupération Outils web; les titres du registre utilisateur et le contenu CEF ne sont pas validés par ces captures. Le snapshot porte sur le framebuffer natif egui, pas sur les pixels enfants WebView2/CEF. Aucun test automatisé n’a été lancé.
