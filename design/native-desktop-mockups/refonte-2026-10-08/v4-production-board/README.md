# Production Board · refonte v4 (historique)

Cette proposition a changé la composition de l’accueil en ruban projet, ledger de statut, zone de plan, file d’attention et journal d’exécution. La comparaison utilisateur a ensuite confirmé que le reste de l’écran gardait les bandes de menus et d’onglets, le rail, le catalogue adjacent, le canvas central et le dock à droite. V4 ne satisfait donc pas la demande de refonte complète et reste archivée comme étape de travail.

![Accueil v4 avec projet actif et Terminal à droite](native/home-active-terminal-menu.png)

![Galerie des dix-huit modules natifs v4](native/modules-v4-contact-sheet.png)

![Galerie des docks, navigateur et mode Outils web v4](native/docks-v4-contact-sheet.png)

![Destinations et états principaux v4](native/destinations-v4-contact-sheet.png)

La vue d’accueil utilise les mêmes valeurs que la capture utilisateur : « La discipline bat la motivation », les mêmes `projectId` et `draftId`, cinq exécutions, aucune active et quatre échecs HyperFrames. Les contrôles du Terminal, du navigateur et des panneaux bas restent ceux du code observé. Les états modules reprennent les fixtures isolées sans projet.

La correspondance des contrôles, états et sources de cette étape est dans [implementation-spec.md](implementation-spec.md) et [implementation-spec.json](implementation-spec.json). Le bilan comparatif actualisé est dans [COMPARISON-AUDIT.md](../COMPARISON-AUDIT.md). La proposition la plus récente est [Focused Workspace v5](../v5-focus-workspace/README.md).

Les images sont des maquettes générées, pas des captures de l’application. Elles ne sont pas une référence d’implémentation approuvée.
