# Spécification — menu principal « Espace »

## Écran et état

- Écran : Navigateur, fenêtre Desktop Windows, menu principal **Espace** ouvert.
- Référence utilisateur : `reference-user-menu-open.png`, `1280 × 824`; build inconnu. Les libellés et l’ordre de la capture concordent avec le code source courant.
- Capture live de la même session : `reference-live-menu-closed.png`, `1920 × 1032`, sélecteur fermé; identité du binaire Desktop non exposée. Elle confirme la barre supérieure, **Espace**, le projet actif et l’écran Navigateur.
- Proposition : `proposed-menu.png`, composition déterministe de la capture utilisateur; les traits rouges de l’annotation et les deux lignes ciblées ont été retirés.

## Contrat d’interface

- Le contrat initial conservait le libellé **Espace**, sa largeur de 158 points, son emplacement et son comportement `ComboBox` egui. Le suivi ci-dessous remplace ce libellé et cette largeur pour exposer le choix actif.
- Le menu propose, dans cet ordre, exactement : **Atelier natif**, **Studio de montage**, **Navigateur**.
- La ligne **Navigateur** reste sélectionnée dans l’état présenté.
- Les choix **Outils web** et **HyperFrames Studio** n’apparaissent plus dans ce menu.
- Les actions des choix conservés restent celles du sélecteur courant. Le menu garde les comportements clavier et focus existants.
- Cette portée ne touche pas au sélecteur de surfaces interne à Navigateur, aux écrans Outils/HyperFrames, aux onglets existants, au reçu de sauvegarde `/tools` ou au cycle de démarrage des espaces.

## Propriétaire et revue

Le sélecteur appartient à `native/track-content-desktop/src/app/shell_ui.rs::primary_section_selector`; ses appels sont dans les barres des écrans principaux, de Navigateur et d’Outils. La revue source confirme que les appels partagent le même menu à trois choix et que `sites.rs::browser_workspace_surface_picker` conserve son menu interne séparé.

À la rédaction du contrat initial, le build n’avait pas été lancé et aucune capture post-changement n’était disponible. `agent-control` avait capturé l’écran live avec le menu fermé; l’application s’était fermée avant qu’une capture live du menu ouvert puisse être obtenue. La mise à jour et ses preuves après changement sont consignées dans la section de suivi ci-dessous.

## Suivi — choix actif visible dans le sélecteur

Cette section est la spécification de la demande utilisateur du 24 octobre 2026 et complète le contrat initial ci-dessus.

### Écran et état de référence

- Écran : **Navigateur**, surface interne **HyperFrames Studio**, bandeau principal Windows avec le menu **Espace** ouvert.
- Capture source : `source-baseline-selected-space/browser-workspace-hyperframes-studio-primary-section-open.png`, `1920 × 1028`, build Debug `gui-diagnostics`, exécutable SHA-256 `6E5B6B20701225D405C497FCFDD1A5400B01A9512A907846CAF657AFB128EDF5`.
- État : fixture diagnostique sans projet chargé; le contenu HyperFrames est en préparation et les pixels CEF sont absents. La capture utilisateur jointe reste la référence de l’état visuel réel, mais son build n’est pas identifié.
- Dans le menu principal, **Navigateur** est le choix actif. HyperFrames Studio demeure une surface interne dont l’état est indiqué par son sélecteur propre.

### Contrat de suivi

- En Windows, le bouton fermé remplace le texte fixe **Espace** par **Espace · {choix actif}**; dans la capture de référence, le texte exact est **Espace · Navigateur**.
- La largeur du bouton est de 210 points afin de conserver le libellé entier dans l’état de référence; le sélecteur de projet adjacent reste visible et montre son propre projet actif.
- Dans le menu, l’option courante garde le fond de sélection du thème et ajoute **· ACTIF** à son nom. Les noms et l’ordre restent **Atelier natif**, **Studio de montage**, **Navigateur**.
- La valeur active vient de l’écran principal courant. Navigateur, Outils web et HyperFrames Studio sélectionnent le choix parent **Navigateur** lorsqu’ils sont présentés sous cet espace.
- Les actions, le routage, la sauvegarde `/tools` et les interactions clavier restent inchangés.

### Maquette et comparaison fonctionnelle

`active-state-proposal.png` a été composée de façon déterministe depuis la capture source et montre le même état ouvert. Vérification de contenu avant implémentation : les trois options sont présentes une fois dans le même ordre; seule **Navigateur** est marquée active; le bouton et le projet adjacent gardent leurs fonctions séparées. La première capture post-build a montré que le glyphe ✓ n’était pas pris en charge par la police et apparaissait comme un carré vide; le contrat final garde le fond sélectionné et le libellé **ACTIF** sans ce glyphe. La proposition n’ajoute ni destination ni action.

### Vérification après implémentation

Le build Debug `gui-diagnostics` de `track-content-desktop` a réussi. SHA-256 de l’exécutable : `64DB8EBF49B56580D2FB6FE1968DCC7F7BD9737F01E83A1349FB3EBC500B251A`.

- Menu ouvert : [capture native](./post-build-active-open-final/browser-workspace-hyperframes-studio-primary-section-open.png), `1920 × 1028`, SHA-256 `BF09E8703FF3633950E3457120A2749478D444CAB8CE203FDFD87238BC9E30BA`.
- Menu fermé : [capture native](./post-build-active-closed-final/browser-workspace-hyperframes-studio.png), `1920 × 1028`, SHA-256 `979E9E5D516E86D9C1BEB43D7A47025E83D19065C7F34592884C724F0CE51A8E`.
- La revue visuelle confirme **Espace · Navigateur** dans le bouton, **Navigateur · ACTIF** dans le menu et le sélecteur HyperFrames Studio conservé. La fixture n’a pas de projet chargé et le framebuffer ne contient pas les pixels CEF.
- Le runner a écrit les deux PNG mais a signalé un délai de capture pour l’état fermé; il est resté actif après l’écriture de la capture ouverte et a été arrêté après vérification qu’aucun processus Desktop de diagnostic ne restait. La fermeture propre du harnais n’est donc pas qualifiée.
- `rustfmt --check` et `git diff --check` ciblés passent. Aucun test automatisé n’a été exécuté.
