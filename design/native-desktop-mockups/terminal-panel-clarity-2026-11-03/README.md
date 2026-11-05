# Terminal intégré — lisibilité et disposition adaptative — 3 novembre 2026

## Demande et périmètre

Améliorer la lecture des sessions et de l’état du terminal dans **Studio de montage → dock droit → Terminal**. La session sélectionnée, le shell, son activité, la console, le menu **+**, la fermeture des sessions non gérées et les commandes d’en-tête restent les fonctions existantes.

Scénario principal : choisir une session ou en créer une, lire son état et ses sorties, saisir une commande dans la console; fermer une session non gérée ou agrandir/restaurer le panneau si nécessaire. Une console vide avec curseur ne prouve pas une panne : la capture live de référence montre une session de service active qui n’a pas encore écrit de sortie.

## Références et état initial

Les quatre captures fournies par l’utilisateur mesurent **368 × 737**, **615 × 955**, **833 × 959** et **613 × 955 pixels**. Leur build, leur échelle DPI et leur échelle egui sont inconnus. Les captures étroites montrent des libellés de session qui se replient et occupent une grande partie du panneau; les captures plus larges gardent une liste à gauche, mais les noms, états et métadonnées restent faibles ou coupés.

La [capture native live de référence](baseline/live-terminal-panel-1280x820.png) a été prise le 3 novembre via `agent-control.mjs snapshot --session-id 46f87292-7dc0-46cc-bc70-fc8cf042f618`. Elle mesure **1280 × 820 points egui**, `pixels_per_point = 1`, avec **Studio de montage**, dock droit et Terminal actif. Son SHA-256 est `26abafb6a23d75f25e19c545862792aac925d28d34b615913cb772990e9975a5`. Le processus pointe vers `native/track-content-desktop/target/debug/track-content-desktop.exe`; le binaire sur disque avait le SHA-256 `7B72FCD8882BCB63B056E52B91CBC520B7358BCF27769C6CC193F386CD961314`. Le lien exact entre ce binaire et la révision source n’a pas été établi.

La comparaison source/capture relève les faits suivants :

- `Workspace::show_in_work_panel` utilise une liste latérale à partir de **560 points**. En dessous, les sessions deviennent des `selectable_label` dans une rangée repliable; le libellé `SESSIONS` n’est pas rendu dans cette branche. La capture live, avec environ 360 points disponibles au dock, montre les noms longs sur plusieurs lignes.
- Dans la liste large, chaque ligne mesure 42 points et peint le nom en 12 points, puis le shell et l’état en 10 points. L’état peut donc être noyé dans une chaîne longue.
- `Session::show_contents` rend `TERMINAL`, le shell et l’état sur une rangée; le statut est `.small()` et les informations de service sont ajoutées à la même chaîne. Le rendu live confirme que cette ligne est difficile à lire à la largeur du dock.
- Cause racine du contraste : le dock Studio est peint sur `#131316`, mais `work_panel_contents` ne passe pas les visuels sombres du Studio au Terminal partagé. La capture montre le fond du panneau à `#131316` et le remplissage de la session active à `#E2EBD0`, alors que les textes inactifs utilisent la couleur sombre du thème clair. Le style clair du système et le canevas sombre du Studio se contredisent dans ce sous-panneau.
- Les contrôles visibles concordent avec le code : **+**, fermeture par session, agrandir/restaurer, effacer et la console. Terminal 3 est actif et géré par l’application; la console est presque vide avec un curseur vert.
- Le menu de **+** est fermé dans les captures. Le code courant `new_session_button` expose encore **Invite de commandes (cmd.exe)** et **PowerShell** sous Windows. Cette correction d’apparence conserve ce menu.

Propriétaires : `src/terminal.rs::Session::show_contents`, `src/terminal.rs::Workspace::show_in_work_panel` et `src/app/work_panel_ui.rs::work_panel_contents`.

## Décision de conception

Garder la disposition à deux colonnes lorsque le dock possède au moins 560 points. Sous ce seuil, remplacer les onglets qui se replient par une liste verticale compacte au-dessus de la console. Cette structure rend la destination active, les trois états et l’accès au **+** visibles tout en laissant la console prendre la hauteur restante.

Les deux compositions sont illustrées ci-dessous. La version compacte reprend le shell réel de la capture live; la version large montre seulement le panneau à la dimension de la capture utilisateur large.

![Proposition compacte, dock Terminal dans le shell live 1280 × 820](mockup/terminal-panel-compact.png)

![Proposition large, panneau Terminal 833 × 959](mockup/terminal-panel-wide.png)

## Spécification d’implémentation

- **Disposition large (≥ 560 points de largeur locale)** : conserver la colonne des sessions à gauche et le terminal à droite. Chaque ligne fait 48 points. Quand la largeur le permet, `Terminal N` et l’état sont sur la première ligne; dans la sidebar minimale, le titre complet garde sa ligne et l’état passe sur la seconde, avant le shell. Les libellés longs sont tronqués par une ellipse, avec le texte complet dans l’infobulle et le nom accessible.
- **Disposition compacte (< 560 points)** : afficher `SESSIONS` et le bouton **+** dans un en-tête; rendre les sessions en liste verticale défilable, avec une limite de hauteur afin de préserver la console. Garder la même ligne à deux niveaux et les mêmes actions de sélection/fermeture.
- **États** : afficher un point et un libellé coloré, pas la couleur seule. Utiliser **Actif**, **Arrêté** et **Arrêt…**; l’infobulle expose le libellé complet **Arrêt en cours**. Les sessions inactives retrouvent le retour visuel du thème au survol et au focus; la sélection garde son fond et son contour turquoise. L’état `managed` garde la fermeture désactivée.
- **En-tête du terminal** : garder les boutons existants **Agrandir/restaurer** et **Effacer**. À faible largeur, réserver la première ligne au titre et aux commandes puis présenter le shell et son statut sur des lignes lisibles, sans perdre l’identifiant complet de projet/service accessible.
- **Console** : conserver son fond `#020617`, la couleur de texte existante et son comportement clavier/souris. Ne pas ajouter de faux prompt ou de sortie dans une session vide.
- **Style** : dans le dock Studio, appeler `editing_studio_editor_ui::apply_studio_theme` sur le seul contenu Terminal et reprendre les couleurs existantes de `editing_studio_theme.rs` : fond `#131316`, surface `#1B1B1F`, texte `#E4E8E8`, texte secondaire `#96969E`, accent `#00C1CD`, bordure `#2C2C34`. En dehors du Studio, conserver le thème global. La console garde son fond `#020617` et son texte `#E2E8F0`. Utiliser les styles Segoe UI existants et des tailles de 12–14 points pour les noms/états, 11–12 pour les métadonnées.
- **Actions conservées** : cliquer une ligne sélectionne la session; **+** ouvre le menu actuel; **×** ferme seulement une session non gérée; les deux icônes d’en-tête gardent leurs commandes existantes. Aucun nouveau parcours ou réglage n’est ajouté.

## Vérification après implémentation

Le rendu a été comparé à la capture post-build de la vraie interface egui, pas uniquement à la maquette. Le build diagnostique a été produit dans une cible Cargo séparée afin de laisser intact le binaire Debug chargé par la fenêtre de l’utilisateur :

```powershell
cargo build --locked --offline --jobs 2 --features gui-diagnostics --bin track-content-desktop --manifest-path native/track-content-desktop/Cargo.toml --target-dir native/track-content-desktop/target/terminal-clarity-verify
```

La commande a été exécutée sous un bail `cargo-target:native-track-content-desktop` (4096 Mio, 2 threads). Le build final réussit; il garde un avertissement `dead_code` préexistant sur `editing_studio/workspace/composition_editor.rs::video_insert_start`. `rustfmt --edition 2024 --check src/terminal.rs src/app/work_panel_ui.rs` et `git diff --check` réussissent. Aucun test automatisé ni clic dans la fenêtre utilisateur n’a été lancé.

La première compilation a indiqué que `layout_no_wrap` exige le cache mutable de polices egui; la mesure appelle maintenant `fonts_mut`. La revue des avertissements a également révélé que le refactor avait retiré l’icône de session; elle a été rétablie avant le build final.

La capture [Studio et Terminal, 1280 × 820](post-build/studio-terminal-1280x820-audited.png) a été prise directement par le binaire diagnostique final `--gui-snapshot editing-studio-terminal`, avec `LOCALAPPDATA`, `APPDATA`, `TRACK_CONTENT_DESKTOP_DATA_DIR` et `TRACK_CONTENT_PROJECT_ROOT` isolés sous `%TEMP%`. Son SHA-256 est `0261FCC2A64FF78DB7CF9CC723224D6A32581724C603D9C044F0D9C6CEC5B9B9`; celui du binaire est `DC4082290441F004D4C5BFB8806E21A9104EEA2DB7BE04538B46946C1C42604D`.

Cette capture confirme le thème Studio sombre et le dock droit compact d’environ 360 points : les lignes restent sur deux niveaux, l’état est distinct, la sélection utilise une bordure et un fond turquoise, et l’en-tête sépare le shell, l’activité et les détails gérés. Elle contient deux sessions synthétiques (cmd arrêté, session Node active) et une erreur de registre synthétique dans la zone de travail; aucun projet, terminal ou service utilisateur n’est affiché ni modifié. La console ne présente toujours pas de sortie inventée.

L’audit de suivi a vérifié la sidebar large à sa largeur minimale : lorsque le titre, l’état et le shell ne tiennent pas sur leurs lignes prévues, le titre reste complet et l’état passe avant le shell sur la seconde ligne. Il a aussi retiré les remplissages et contours forcés des rangées inactives, pour laisser egui montrer le survol et le focus. Une revue indépendante de l’interaction avec egui 0.33.3 et la compilation diagnostique finale réussissent; aucun test automatisé n’a été exécuté.

Des captures demandées à 1600 × 900 et au-delà figurent aussi sous `post-build/`. Le moniteur diagnostique produit 1600 × 900 puis plafonne les demandes 2200/2560 à 1920 × 900; le dock reste sous le seuil de 560 points. Elles ne valident donc pas la branche large en deux colonnes. Cette variante reste couverte par la maquette 833 × 959 et le code partagé; une capture post-build avec un dock assez large n’a pas été obtenue.
