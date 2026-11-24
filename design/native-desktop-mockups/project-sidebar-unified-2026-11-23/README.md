# Sidebar Projets unifiée — 23 novembre 2026

Cette fiche conserve la comparaison pré-code, les maquettes et la revue post-implémentation de la suppression de l’écran central **Projets** au profit de la Sidebar Codex. Elle suit le plan utilisateur et les consignes actuelles du registre canonique.

## Capture de référence et comparaison au code

La capture [baseline-live-1920x1028.png](baseline-live-1920x1028.png) vient de la fenêtre Desktop vivante, sur **Sites et médias**, panneau Projets ouvert. Le statut Desktop a indiqué un viewport de 1920 × 1028 points et `pixels_per_point: 1`. SHA-256 du framebuffer original : `6ddfe147e2144515bbb3bf32f1a18541c9ad8078317b2f7c8bf5fb00fb720d55`. L’empreinte du binaire chargé n’est pas exposée par le statut; la capture décrit donc l’interface réellement observée, sans attribuer un SHA de build au source courant.

Le panneau a été ouvert par le contrôle de barre de titre existant, puis refermé après la capture. Le centre est resté sur **Sites et médias**; aucune donnée projet n’a été écrite. La capture montre 15 projets actifs, le projet `00000016` sélectionné, une liste simple avec icônes de dossier, et aucun menu par ligne ni accordéon des archives. Le bouton Dossier du rail n’est pas sélectionné dans ce build, car il navigue encore vers l’écran Projets.

Avant l’implémentation, `project_selector_ui.rs::active_project_sidebar` confirmait les lignes actuelles et leur sélection; `shell_ui.rs::navigation_rail` naviguait vers `Screen::Projects`. Le code ne rendait ni statut CapCut par ligne, ni bouton kebab, ni menu contextuel. La capture et le source concordaient sur ces points.

## Propositions déterministes

Les trois maquettes superposent les changements à la capture live de référence; le contenu **Sites et médias** et la coque restent issus de la capture, tandis que le contenu redessiné de la Sidebar est une proposition statique.

![Liste de projets compacte avec la section Archivés](proposal-sidebar-list-1920x1028.png)

![Menu contextuel d’un projet](proposal-context-menu-1920x1028.png)

![Menu de création depuis la Sidebar](proposal-create-menu-1920x1028.png)

Les titres et numéros visibles proviennent de `project/Index.md`. Les points orange représentent un état de liaison non vérifié dans la maquette; l’audit du registre lancé le 23 novembre n’a pas pu interroger Studio/D1 ni CapCut. Les couleurs ne certifient donc aucun statut externe.

## Décisions de présentation

- La ligne garde une hauteur de 28 points. Elle montre un point d’état, l’ID numérique en monospace 11 px, le titre en 12 px tronqué et un bouton de menu 22 × 22 points.
- Le bouton est dessiné avec trois cercles de rayon 1,25 points. Son nom accessible est contextualisé par le titre du projet.
- Les projets archivés apparaissent dans un accordéon après les actifs. La recherche existante filtre les deux groupes.
- Un clic principal sur une autre ligne active le projet et ouvre le Studio; un clic droit ouvre son menu sans l’activer. Le bouton kebab ouvre le même menu.
- Le menu conserve les actions d’ouverture Studio, explorateur Windows, médias du projet et **Dossier & Prompts**. Le statut CapCut est en lecture seule. Le menu `＋ Nouveau projet / montage` ajoute **Nouveau projet complet…** et garde les deux actions existantes.
- Quand le panneau est ouvert, le bouton Dossier du rail est sélectionné. Le clic sur ce bouton ouvre et épingle le panneau, ou le replie s’il est déjà ouvert, sans changer l’écran central.
- La modale de création et la galerie de médias restent utilisables au-dessus de toutes les destinations centrales.

## Archivage — garde-fou du registre

Le plan initial suggère une mutation SQLite Desktop par `Database::set_project_archived`; cette méthode n’existe pas. `project/AGENTS.md` interdit d’utiliser SQLite comme autorité d’identité et bloque une mutation d’archive si une source requise est hors ligne. L’audit du 23 novembre a trouvé SQLite Desktop (15 actifs, 1 archivé), mais Studio/D1 et CapCut indisponibles; son résultat est **non vérifié**. Aucun workflow natif canonique d’archivage/désarchivage n’est présent.

En conséquence, les choix **Archiver le projet** et **Désarchiver le projet** sont montrés désactivés avec une explication. Ils ne doivent pas écrire dans SQLite ni dans `project/` tant qu’un coordinateur canonique n’expose pas ce parcours et ses contrôles avant/après. C’est une limite fonctionnelle explicite de cette livraison, pas une mutation simulée.

## Limites de preuve

Ces images sont des propositions déterministes, pas des captures du logiciel modifié. Elles ne vérifient pas le clic, le focus clavier, l’ordre de tabulation, les annonces accessibles, le comportement du menu sur un écran étroit ni l’ouverture d’Explorer. La fenêtre live avait le projet Chevaline actif et l’écran Sites; aucune liaison CapCut n’a été actualisée pendant la capture.

L’implémentation ajoute la ligne compacte et son popup séparé, l’accordéon des archives, les actions Dossier/Explorateur/médias, la création globale, la galerie globale, et le toggle de Sidebar sur le rail sans changement de destination centrale. Les routes héritées `Screen::Projects` sont redirigées vers le Studio avec la Sidebar ouverte. La page centrale et ses cartes ont été retirées.

## Vérification en fenêtre live

La fenêtre Desktop vivante mesure **1280 × 820 points** (`pixels_per_point: 1`) et garde le projet Chevaline actif. Les observations et empreintes sont les suivantes :

- [Sidebar ouverte sur Sites et médias](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/c3700e5f279ff038928b49345a976036c396c5bf33258648c8067049228057a8.png), SHA-256 `DFE1AD87E224ACB6EA1308DAAFAF6477EF5C6F6D25F77C789742FAFC4046B36B` : le rail Dossier est sélectionné; l’écran central reste Sites et médias. Les lignes affichent point d’état, ID, titre tronqué et kebab.
- [Menu kebab ouvert](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/e38d68209367d2cc9c6d840cdd0b4bacb9832527417f798c6eba4cceca970452.png), SHA-256 `5AA4AFB911423086670531F519BE84F1D54C2090D8C0A7B0D3201863E25478BA` : le clic ouvre le menu sans changer le projet actif ni l’écran central. La capture précède la correction de contraste ci-dessous.
- [Section des archives dépliée](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/3258478ac45f70f7745d89314a20e7b5b92563a9e8347add83adefe846de53c2.png), SHA-256 `CDC066CD66AD0EE287619AACED03FB0959B05F8338939DCB28B54394B760FD52` : après défilement, le projet archivé apparaît sous son accordéon. Une infobulle du pointeur recouvre une partie de la dernière ligne.
- [Studio restauré après la revue](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/eb393af81da2c9b1f132e82aa25c867579af55b94c65c439279c000c5a7bd1fc.png), SHA-256 `7C42B5D27E8A1BAA07E76C80807410AF51A9DE73964ACF3B321B561A0FC2194C` : la Sidebar est repliée et l’écran central est revenu au Studio. Une infobulle de piste apparaît dans le bas de cette capture.

Le rail a été ouvert puis replié depuis Sites et médias; la destination centrale et l’identité projet sont restées identiques. Le clic sur le kebab a été vérifié en direct. Le clic droit sur la ligne et sur le kebab est couvert par la revue de code; l’outil d’entrée natif utilisé n’injecte pas de bouton secondaire. La correction après revue visuelle impose maintenant au popup les fonds foncés et les couleurs de texte de la Sidebar. Le menu live montré ci-dessus appartient au processus déjà ouvert et n’intègre pas cette dernière correction de thème; elle n’a donc pas encore de capture runtime. Windows tient l’exécutable ouvert, ce qui a empêché son remplacement par un nouveau build pendant la revue.

`cargo check --bin track-content-desktop --locked --offline` passe après la correction de thème. `cargo test --bin track-content-desktop` a atteint la compilation du binaire de tests puis échoué sur huit erreurs existantes dans `storage.rs` et `work_panel.rs` : `NativeProjectSummary.source` absent et sept appels à `Workspace::open_tabs()` sans méthode correspondante. Aucun diagnostic ne signale la Sidebar. `git diff --check` passe.

### Ré-audit — 23 novembre 2026

Le contrôle demandé après livraison a recalculé les SHA-256 des quatre captures live ci-dessus; ils concordent avec les valeurs consignées. Une capture fraîche et sans interaction du Desktop courant a aussi été prise : [Studio restauré, Sidebar repliée](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/04c01392d890aa862a1b9bc238397967b67b23b46b48a430c560938cff312c7c.png), 1280 × 820, SHA-256 `956ED78635E4C856D5FAC972F3E2632090DBFE1D18E74BE3238875EFEEF78C065`. Elle prouve l’état de fenêtre restauré; elle ne montre pas le menu corrigé.

Le thème final du popup est vérifié dans le code et par son contraste calculé à partir des jetons : texte `#F0F0F5` sur le bouton `#23272C` = **13,22:1**, survol `#2A2F35` = **11,88:1**, texte désactivé `#9199A1` sur `#17191C` = **6,10:1**. Ces rapports dépassent 4,5:1; ils prouvent les couleurs source, pas le rendu pixels du nouveau thème. La capture live du menu reste explicitement antérieure à ce changement.

La revue code a aussi comparé les coordonnées à la spécification : le centre du point d’état était à `left + 8` au lieu de `left + 11`. `studio_shell_theme.rs` est corrigé à `left + 11`; l’ID reste à `left + 18`, donc le point de rayon 2,5 conserve 4,5 points d’écart avant le texte de l’ID. Les anciennes captures de Sidebar précèdent ce décalage de 3 points et prouvent le layout général, pas cette géométrie finale.

Le premier check pendant ce ré-audit a émis 12 diagnostics dans des changements adjacents à la Sidebar (`home_dashboard_ui.rs`, `production_ui.rs`, `sites.rs` et l’appel Sites dans `app.rs`). Ces fichiers ont été modifiés vers 12:20–12:22. Au cours du contrôle, d’autres edits sont arrivés dans `app.rs` (12:29) et `editing_studio_audio_ui/timeline.rs` (12:29); le dernier check, après la correction `left + 11`, s’est terminé avec deux diagnostics : `UnifiedZone: Default` manquant dans `home_dashboard_ui.rs:18` et `timeline_rect` introuvable dans `editing_studio_audio_ui/timeline.rs:777`. Aucun diagnostic ne cible `project_selector_ui.rs`, `studio_shell_theme.rs` ou le hunk Sidebar de `app.rs`. Je n’ai pas touché ces changements adjacents. `rustfmt --edition 2024 --check src/app/project_selector_ui.rs src/app/studio_shell_theme.rs` et `git diff --check` passent. Le build courant et la capture runtime du menu et du point à `left + 11` restent bloqués jusqu’à stabilisation de ces fichiers; la fenêtre existante reste intacte.
