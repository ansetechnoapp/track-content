# Barre de menus native — « Menu »

Décision du **24 novembre 2026** : regrouper les quatre menus de la barre Windows sous un déclencheur unique **Menu**, en conservant les catégories et toutes leurs commandes.

## Tâche et friction observée

Depuis n’importe quel écran natif, retrouver une commande globale dans `Fichier`, `Modifier`, `Affichage` ou `Aide`. La capture fournie montre ces quatre libellés côte à côte dans la barre du haut; le contour jaune est une annotation de la capture, pas un élément de l’interface. Le regroupement réduit cette rangée à un libellé identifiable sans retirer les raccourcis existants. La fréquence d’utilisation et la difficulté de repérage ne sont pas mesurées; le gain de lisibilité reste une hypothèse de conception.

## Baseline et comparaison au code

Le propriétaire est `native/track-content-desktop/src/app/shell_ui.rs` : `window_titlebar` construit la barre Windows et, avant cette modification, `draw_application_menus` rendait quatre `ui.menu_button` frères. `app.rs` appelle cette barre au-dessus des vues du Studio. La capture de référence pré-code présente les libellés `Fichier`, `Modifier`, `Affichage`, `Aide`.

La capture `baseline/frame-menu-closed-diagnostic.png` est un framebuffer natif du build local (`target/debug/track-content-desktop.exe`, SHA-256 `690042C5D0901CFDA2A408BE0158E6CEB8E101442A8711434E5966A1A4E3105E`), à **1920 × 1034 px**. Elle montre **Frame sélectionnée** dans un profil temporaire avec le titre synthétique `Fixture Menu Desktop`. Le message signalant que `gui-fixture` n’est pas dans le registre canonique est propre au fixture; il ne représente pas une erreur de menu ni un projet utilisateur. La capture utilisateur, datée du 24 novembre à 14:39, confirme les quatre mêmes libellés, mais son identité de build n’est pas connue.

État comparé avant code : les quatre catégories du rendu correspondent au code; aucun menu n’est ouvert dans le baseline, comme attendu. Les autres commandes de la barre et l’écran restent hors du changement. Le build diagnostique pré-code prouve le rendu de la barre; il ne prouve pas l’ouverture, le parcours clavier ou la fermeture des menus.

## Exploration statique pré-code — remplacée par le rendu réel

Les deux PNG à la racine sont conservés comme traces de l’exploration initiale, mais ne décrivent pas le rendu final : la position du sélecteur de projet avait été maintenue à son ancien emplacement et ne prévoyait pas le reflow naturel de la barre après la réduction des quatre menus à un seul bouton. Les captures interactives post-build ci-dessous sont la référence visuelle actuelle.

![Barre native avec le menu fermé](menu-ferme.png)

![Menu ouvert avec le sous-menu Fichier](menu-ouvert-fichier.png)

| État | Image | Contenu montré |
|---|---|---|
| Fermé | `menu-ferme.png` | Un seul libellé visible : **Menu**. |
| Ouvert | `menu-ouvert-fichier.png` | Les catégories **Fichier**, **Modifier**, **Affichage**, **Aide**; le sous-menu Fichier montre ses commandes exactes. |

Viewport des compositions exploratoires : **1920 × 1034 px**; DPI et `pixels_per_point` non mesurés. La capture diagnostique à **980 × 680** n’a pas été obtenue; le rendu compact reste à vérifier dans une vraie fenêtre.

## Implémentation et revue visuelle post-build

`draw_application_menus` rend maintenant un déclencheur **Menu** contenant les sous-menus **Fichier**, **Modifier**, **Affichage** et **Aide**. Les commandes, conditions, callbacks, séparateurs et raccourci `Ctrl+J` sont restés dans les corps existants. Le titre et le sélecteur de projet se redistribuent naturellement dans la barre après le regroupement.

Build de la première intégration : `cargo build --locked --offline --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --features gui-diagnostics --jobs 2` réussi. SHA-256 à cette étape : `F33CDCCB9CB4A6BB56F722C33C6527BF649EEE91564220456047ACECA3682EBE`. Lors de l’audit suivant, l’exécutable avait changé (SHA `04390395CF138F0D984A0DAB4F4A0A0931A9A462FEE7F46B8F5AED435D4F4D9A`); les captures de cette première intégration sont donc conservées comme preuves historiques, pas comme captures du binaire audité ci-dessous. Aucune suite de tests n’a été lancée.

Les captures interactives sont issues d’une fenêtre Desktop maximisée (**1920 × 1028 px**) dans un profil temporaire isolé, sans projet actif. Les captures du sous-menu Modifier montrent donc les deux commandes de copie désactivées, conformément à leurs conditions. La capture **Affichage** montre toute la liste, jusqu’à **Scripts agents**, sans coupure. Le choix **Aide → Paramètres et informations** a été exécuté et a bien ouvert Paramètres en fermant la cascade.

| État observé | Capture | SHA-256 |
|---|---|---|
| Barre fermée, écran sans projet actif | [studio-menu-ferme.png](post-build/studio-menu-ferme.png) | `886563AABD3E36C6FFF0DEB9BB950056BF59D41DF55DAFA1DF1FB72A24A91CCA` |
| Catégories du menu racine | [menu-categories-ouvert.png](post-build/menu-categories-ouvert.png) | `9AB313AA7A045E84309EF1D265523D7C9B8E1C74FFF5973FC1310E2E6C194F58` |
| Sous-menu Fichier | [menu-fichier-ouvert.png](post-build/menu-fichier-ouvert.png) | `F3E496AE73FFAC8D810FC1BFD481FDB5C41717FD7563D78536A26B0374B45626` |
| Sous-menu Modifier, copies désactivées sans projet | [menu-modifier-ouvert.png](post-build/menu-modifier-ouvert.png) | `9CE15561979E98CB95062BC668CDC781BC8605E11D9132FA87DE78B7CFB871F3` |
| Sous-menu Affichage complet | [menu-affichage-ouvert.png](post-build/menu-affichage-ouvert.png) | `4D8FC4F237D1006F83E8A5DCEB97D9EBFE7FCC0BC6EDEC9DE3EC698F8790AB23` |
| Sous-menu Aide | [menu-aide-ouvert.png](post-build/menu-aide-ouvert.png) | `9486EADCE40109407F07F5A2AAD912C2E2C3BA1FEB47B9C1F09EADB323455C0C` |
| Destination Paramètres après sélection | [destination-parametres.png](post-build/destination-parametres.png) | `9B8847BC7EA1496D788EF9F4BDA2F5FE20236FC9133F8445DFE9E93E8F1B701` |

La capture framebuffer diagnostique post-build `post-build/frame-menu-ferme-1920x1034.png` (SHA-256 `F7B5A8242FBD23F69A67211179BF95A385704085116CAA96E81AA34801731C81`) confirme aussi **Menu** dans la fixture Frame sélectionnée. Elle est séparée des captures interactives, dont le profil n’a aucun projet actif.

## Audit correctif — commande panneau dans Navigateur — 24 novembre 2026

### Écart observé avant correction

Sous Windows, `window_titlebar` affiche **Menu** aussi dans **Navigateur**. Dans `draw_application_menu_groups`, **Afficher le panneau  Ctrl+J** paraissait activé, alors que `toggle_work_panel_visibility` retourne sans effet dans `Screen::Browser` et que le raccourci global Ctrl+J y est désactivé. La capture live `audit-browser-2026-11-24/baseline-browser-affichage.png` montre cet écart dans un profil Desktop temporaire, sans projet : état `screen=browser`, fenêtre maximisée **1920 × 1028 px**, `pixels_per_point=1`, SHA-256 de l’image `970C3FA676E55C8A7E1A92CD661D4139C4EFF10C4B3807A122C8835B3A30DAB1`. SHA-256 du binaire avant cette correction : `04390395CF138F0D984A0DAB4F4A0A0931A9A462FEE7F46B8F5AED435D4F4D9A`.

### Maquette de correction avant code

La première [maquette Browser](audit-browser-2026-11-24/mockup-browser-affichage-panneau-desactive.png) part de la capture ci-dessus et désactive visuellement **Afficher le panneau  Ctrl+J**, comme le groupe avait déjà été implémenté. Son SHA-256 est `7FC0BAE92AFDF98A61C42C27A5B3F3672980DB7BF574502A9549970A867B9EA6`.

![État Browser proposé : Afficher le panneau est désactivé](audit-browser-2026-11-24/mockup-browser-affichage-panneau-desactive.png)

La contre-revue a relevé que ce libellé désactivé conservait le suffixe **Ctrl+J**, bien que le raccourci soit filtré en Browser. La [maquette corrigée](audit-browser-2026-11-24/mockup-browser-affichage-sans-raccourci.png) retire ce suffixe dans l’état Browser et garde la même teinte désactivée; son SHA-256 est `FCCF591AB2F86670598E1781877ECA9BCAC70FB01A5CC707C0EF528529986ABA`. Sur les autres écrans, le libellé et le raccourci Ctrl+J restent tels quels. La première exploration est conservée; cette seconde maquette est celle comparée au code final.

![État Browser proposé : action désactivée sans raccourci indisponible](audit-browser-2026-11-24/mockup-browser-affichage-sans-raccourci.png)

## Spécification d’implémentation

- Remplacer les quatre menus frères par un menu racine **Menu** dans le même emplacement de la barre native.
- Dans ce menu racine, conserver dans le même ordre quatre sous-menus : **Fichier**, **Modifier**, **Affichage**, **Aide**. Utiliser les `ui.menu_button` egui imbriqués et le thème courant; ne pas ajouter de couleur ou d’icône nouvelle.
- Conserver exactement les commandes, leurs séparateurs, états désactivés, callbacks et raccourcis ci-dessous. Aucun nouvel état persistant ni changement de route.
- Le pointeur ouvre une catégorie en la survolant et peut rejoindre son sous-menu sans perdre le menu parent. Le clavier doit donner accès aux mêmes commandes. La sélection exécute l’action existante puis ferme la hiérarchie; Échap ferme le menu ouvert et le clic extérieur le referme. Le focus de retour vers **Menu**, l’ordre clavier natif et le trajet pointeur entre panneaux restent des points de vérification en fenêtre.
- Aucun mouvement personnalisé n’est proposé. L’ouverture et la fermeture suivent le comportement standard de `egui` 0.33.3; aucune durée ou fluidité n’est revendiquée.

### Commandes et états à préserver

**Fichier**

- **Nouvelle production** → ouvre `Screen::Production`.
- **Projets** → ouvre `Screen::Projects`.
- **Importer les projets** → ouvre `Screen::Import`.
- Séparateur.
- **Quitter Track Content Desktop** → ferme la fenêtre.

**Modifier**

- **Copier le projectId actif** → copie le `project_id`; désactivé si aucun identifiant actif.
- **Copier le draftId CapCut lié** → copie le `draft_id`; désactivé si aucun brouillon lié.
- **Effacer les recherches** → vide les recherches des Scripts agents (catalogue, historique, journal), des Opérations, du Dossier et de l’historique CapCut.

**Affichage**

- **Agrandir le panneau** ou **Restaurer la disposition côte à côte** selon l’état; désactivé dans Navigateur et quand le panneau n’est ni visible ni agrandi.
- **Masquer le panneau  Ctrl+J** ou **Afficher le panneau  Ctrl+J** selon l’état; dans **Navigateur**, l’action est désactivée et le suffixe Ctrl+J est omis puisque le raccourci y est bloqué.
- **Ouvrir l’onglet Terminal**.
- **Studio de montage**, **Accueil agents**, **Navigateur**, **HyperFrames Studio**.
- Séparateur.
- **Projets**, **Nouvelle production**, **Opérations et résultats**, **Sites et médias**, **Scripts agents**.

**Aide**

- **Paramètres et informations** → ouvre `Screen::Settings`.

## Critères vérifiés et limites restantes

- Vérifié en fenêtre : le menu racine et chacun des quatre sous-menus s’ouvrent; les libellés et l’ordre concordent avec la spécification. Les commandes de **Fichier**, **Modifier**, **Affichage** et **Aide** sont visibles dans leurs captures respectives.
- Vérifié en fenêtre : les deux commandes de copie sont désactivées sans projet/brouillon; la liste **Affichage** complète tient dans le viewport 1920 × 1028; sélectionner **Paramètres et informations** mène à Paramètres et ferme la cascade.
- Vérifié dans le code : les actions Affichage gardent leurs callbacks et le raccourci global `Ctrl+J`; aucune animation personnalisée n’a été ajoutée.
- Audit code lecture seule indépendant : aucun défaut trouvé dans l’imbrication, la propagation de `ApplicationMenuActions` vers les deux chemins d’affichage, les commandes ou les conditions; `egui` 0.33.3 relaie la fermeture du sous-menu au parent.
- Non observés en fenêtre : Échap, clic extérieur, navigation clavier, restitution du focus, taille minimale et redimensionnement compact. Les interactions de survol ne sont pas consignées séparément. Le comportement multi-DPI et le déplacement entre écrans ne sont pas qualifiés.
- Les captures interactives prouvent les états observés dans le profil temporaire vide; elles ne démontrent pas l’état activé des commandes liées à un projet ou à un brouillon.

Statut : implémentation intégrée et build réussi; revue visuelle post-build à 1920 × 1028 et fixture diagnostique à 1920 × 1034 archivées ci-dessus. Les compositions pré-code restent des traces historiques, remplacées par ces captures réelles.

## Preuves finales après audit — 24 novembre 2026

Le code final distingue le libellé selon la destination : en Browser, **Afficher/Masquer le panneau** est désactivé et sans suffixe de raccourci; ailleurs, l’action reste disponible avec **Ctrl+J**. Le callback et le gestionnaire clavier gardent leurs gardes existantes. L’audit de code lecture seule indépendant confirme que le nouvel état UI utilise la même condition et préserve le callback.

Build final réussi sous le scheduler partagé, verrou `cargo-target:native-track-content-desktop`, 4 096 Mio estimés et 2 threads : `cargo build --locked --offline --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --features gui-diagnostics --jobs 2`. SHA-256 de l’exécutable utilisé pour les captures finales : `B43E374C950D7E1411F132710DE353382C44C72F37277786C941C5FB194DD039`. Aucun test automatisé n’a été lancé.

Les captures sont des observations de la fenêtre Desktop interactive avec ce binaire, maximisée à **1920 × 1028 points** (`pixels_per_point=1`), dans un profil temporaire neuf sans projet. Les captures Browser montrent aussi une page CEF portant le titre Google; seule la surface egui du menu est examinée ici. La commande désactivée a été cliquée puis `Ctrl+J` pressé : après chaque action, l’état est resté `screen=browser`, `panel.visible=false`. En Studio, la capture conserve le libellé actif avec Ctrl+J.

| État live | Capture finale | SHA-256 |
|---|---|---|
| Menu racine — Browser | [menu-categories-browser-final.png](post-build/audit-correctif-2026-11-24/menu-categories-browser-final.png) | `94E9F0A0C9575A5646424AD7B1CFBF27E97685E250778F9A3247AC64C2B429F3` |
| Fichier | [menu-fichier-browser-final.png](post-build/audit-correctif-2026-11-24/menu-fichier-browser-final.png) | `35BE112E26131F87A517A0F003F1ED9DDB8C8CFFAA1EC66677596C1727B102DE` |
| Modifier — copies désactivées sans projet | [menu-modifier-browser-final.png](post-build/audit-correctif-2026-11-24/menu-modifier-browser-final.png) | `5B68A4CF7C7DA9AFA121CA5F6B7188F89DD3EABF66245D39EC3357840BE4F56E` |
| Affichage — Browser, panneau désactivé sans Ctrl+J | [menu-affichage-browser-final.png](post-build/audit-correctif-2026-11-24/menu-affichage-browser-final.png) | `06BEBF223E7D9625FE1EB4B3178D9FD83741B7245323E6AF5D20FF67BFE90D5F` |
| Aide | [menu-aide-browser-final.png](post-build/audit-correctif-2026-11-24/menu-aide-browser-final.png) | `9D9B00734F171277A054C9F45E3926BEBF86069E67B3C3A38AF40C1F294AB8B1` |
| Affichage — Studio, panneau activable avec Ctrl+J | [menu-affichage-studio-final.png](post-build/audit-correctif-2026-11-24/menu-affichage-studio-final.png) | `E680AB6287604989E408910E42879BB32283FB7364A5620610443235B75F2C9C` |

### Revue visuelle finale

Une seconde revue visuelle lecture seule a comparé les six captures finales au brief et au code. Elle confirme l’ordre des groupes, les commandes, leurs états activés/désactivés et l’absence de clipping. Le menu racine présente les quatre groupes dans l’ordre attendu; l’ensemble d’Affichage tient sans coupure dans le grand viewport. Le sous-menu Studio replie **Ctrl+J** sur une seconde ligne sous **Afficher le panneau**; le libellé reste lisible, sans clipping. Le second niveau apparaît à droite du menu racine; en Browser, il recouvre une partie de la barre de navigation latérale pendant son ouverture, sans cacher de commande du menu. Les états Browser et Studio concordent avec les conditions du code. Aucun mouvement personnalisé n’est prévu.

Non observés : taille minimale, viewport compact, changement de facteur DPI/moniteur, navigation clavier complète, Échap, clic extérieur et restitution du focus. Le profil vide ne vérifie pas l’activation des copies projectId/draftId. Aucun parcours d’utilisateur ni contenu CEF n’a été évalué.
