# Réduction du menu « Espace » — 24 octobre 2026

**État :** changement source appliqué; build et capture post-changement non réalisés.

## Demande et périmètre

La capture utilisateur montre le menu Windows « Espace » ouvert. Les traits rouges marquent **Outils web** et **HyperFrames Studio** comme choix à retirer. Le menu garde **Atelier natif**, **Studio de montage** et **Navigateur**.

Cette modification concerne le sélecteur principal de la barre supérieure. Le sélecteur interne de Navigateur qui donne accès à **Navigateur**, **Outils web** et **HyperFrames Studio** reste distinct et inchangé; les écrans et leurs routes ne sont pas supprimés.

## Comparaison avec l’existant

- [Capture utilisateur, menu ouvert](./reference-user-menu-open.png), `1280 × 824` : cinq choix visibles; les deux choix à retirer sont explicitement barrés.
- [Capture live, menu fermé](./reference-live-menu-closed.png), `1920 × 1032` : la barre supérieure affiche **Espace** et le sélecteur de projet sur l’écran Navigateur. La capture ne montre pas le contenu du menu.
- L’identité complète du build des captures n’est pas exposée. Avant le changement, `app/shell_ui.rs::primary_section_selector` proposait les cinq libellés vus dans la capture utilisateur.

## Proposition pré-code

![Menu « Espace » réduit aux trois destinations conservées](./proposed-menu.png)

La proposition reprend la capture utilisateur et remplace seulement le contenu du menu. La sélection **Navigateur** reste mise en évidence. Le menu se rétracte autour des trois lignes restantes.

Les libellés exacts, actions et contrôles de portée sont consignés dans la [spécification](./implementation-spec.md). Aucun comportement de navigation ou de sauvegarde n’est ajouté.

## Implémentation source

`primary_section_selector` ne déclare plus que **Atelier natif**, **Studio de montage** et **Navigateur**. Les écrans Outils web et HyperFrames Studio restent accessibles par le sélecteur interne de Navigateur. La revue du diff est statique; la session live s’est terminée avant une capture du menu ouvert, et le rendu du nouveau binaire reste à qualifier.

## Choix actif dans le bandeau — demande du 24 octobre 2026

La demande de suivi veut que le bouton **Espace** indique le choix actif et que le menu rende cette sélection explicite. Dans la capture utilisateur, **Navigateur** est le choix parent actif; **HyperFrames Studio** est la surface interne affichée. Le sélecteur de projet voisin garde le titre du projet actif.

### Comparaison code–capture avant modification

La capture diagnostique [menu ouvert avant](./source-baseline-selected-space/browser-workspace-hyperframes-studio-primary-section-open.png) provient du build Debug `gui-diagnostics`, compilé depuis la source locale le 24 octobre 2026. SHA-256 de l’exécutable : `6E5B6B20701225D405C497FCFDD1A5400B01A9512A907846CAF657AFB128EDF5`; image PNG `1920 × 1028`, SHA-256 `55343768867794E62480E8B2516D9C4F3B4B7F84ADA06A7C561732FBF3AA969F`. L’état synthétique place HyperFrames Studio dans sa carte de préparation, sans projet chargé ni pixels CEF; ce n’est pas la session utilisateur montrée dans l’image jointe.

`src/app/shell_ui.rs::primary_section_selector` concorde avec la capture : sur **Navigateur**, `primary_section_label` vaut `Navigateur`, le bouton Windows affiche encore le texte fixe **Espace**, et la ligne **Navigateur** utilise déjà l’état sélectionné du thème. Les autres lignes sont **Atelier natif** et **Studio de montage**. Le champ de projet reste séparé.

La capture a été écrite par `test-gui-snapshots.mjs`, mais son processus Node est resté actif après la sauvegarde du PNG; après avoir confirmé qu’aucun processus Desktop de diagnostic ne restait, j’ai arrêté le runner. La comparaison ci-dessus porte donc sur l’image vérifiée et le code source, pas sur une validation du cycle de fermeture du harnais.

### Maquette de suivi pré-code

![Choix actif visible dans le bouton et dans le menu Espace](./active-state-proposal.png)

La proposition affiche **Espace · Navigateur** dans le bouton et **Navigateur · ACTIF** dans la ligne courante, en conservant les trois choix et leur ordre. Le bouton passe à 210 points; le projet actif reste dans le sélecteur voisin. Cette vue conserve le contexte HyperFrames de la capture diagnostique et n’invente aucune donnée projet. La première capture post-build a révélé que la police remplaçait la coche proposée par un carré vide; la version finale s’appuie sur le texte **ACTIF** et le fond de sélection. La spécification de suivi complète le contrat initial ci-dessus.

## Implémentation et captures après changement

`native/track-content-desktop/src/app/shell_ui.rs::primary_section_selector` affiche maintenant **Espace · Navigateur** dans le déclencheur Windows et ajoute **· ACTIF** à l’option sélectionnée. Les écrans Outils web et HyperFrames Studio indiquent le choix parent **Navigateur**. Le bouton mesure 210 points; le sélecteur de projet voisin reste visible. Les autres plateformes gardent le nom du choix actif dans le bouton.

Le build Debug `gui-diagnostics` du binaire `track-content-desktop` a réussi le 24 octobre 2026. SHA-256 de l’exécutable : `64DB8EBF49B56580D2FB6FE1968DCC7F7BD9737F01E83A1349FB3EBC500B251A`. La capture ouverte [après changement](./post-build-active-open-final/browser-workspace-hyperframes-studio-primary-section-open.png) et la capture fermée [après changement](./post-build-active-closed-final/browser-workspace-hyperframes-studio.png) mesurent toutes deux `1920 × 1028`; leurs SHA-256 sont respectivement `BF09E8703FF3633950E3457120A2749478D444CAB8CE203FDFD87238BC9E30BA` et `979E9E5D516E86D9C1BEB43D7A47025E83D19065C7F34592884C724F0CE51A8E`. Les images vérifiées montrent l’état synthétique sans projet chargé ni pixels CEF.

Le runner de capture a écrit les deux PNG, mais n’a pas terminé proprement : il est resté actif après l’image ouverte et a retourné `Aucune capture framebuffer native reçue dans le délai` pour l’image fermée. Le runner ouvert a été arrêté après vérification qu’aucun processus Desktop de diagnostic ne restait. Les deux PNG ont été ouverts et vérifiés visuellement; le cycle de fermeture du harnais n’est pas qualifié. `rustfmt --check` et `git diff --check` ciblés passent. Aucun test automatisé n’a été exécuté.
