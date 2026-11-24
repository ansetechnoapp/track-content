# Navigation globale dans la Sidebar — 23 novembre 2026

## Intention et périmètre

Demande utilisateur sur **Accueil agents** : supprimer l’icône **Projets** pointée par la flèche, déplacer dans la Sidebar les destinations **Accueil agents**, **Nouvelle production** et **Paramètres** encadrées, puis enlever le rail vertical devenu inutile.

La page vise le parcours « depuis Accueil agents, rejoindre une destination globale tout en gardant les vues du Studio et la liste Projets dans le même panneau ». La Sidebar conserve son sélecteur d’espace, le bouton **Nouveau projet / montage**, les huit vues du Studio et la section Projets existants. La barre de titre conserve le bouton qui affiche ou masque la Sidebar.

## Preuves existantes et comparaison au code

### Captures fournies par l’utilisateur

- [Accueil agents, Sidebar repliée](user-home-sidebar-closed.png), 1919 × 1029 pixels : montre les icônes Maison, Projets, Nouvelle production et Paramètres dans le rail; la flèche désigne **Projets**.
- [Accueil agents, Sidebar ouverte](user-home-sidebar-open.png), 1919 × 1029 pixels : montre la Sidebar sombre, le contenu Accueil agents et les cadres autour de Maison, Nouvelle production et Paramètres. L’identité du build n’est pas fournie.

Les captures de l’utilisateur sont la référence visuelle de la palette claire du contenu central et du contexte réel Chevaline. Elles ne donnent ni le facteur DPI ni un identifiant de build.

### Baseline diagnostique avant modification

- [Baseline diagnostic large](baseline-source-1920x1028.png) — SHA-256 `29babbf0a98b8459b8df7cca97174f51167b1794854f22808ad535082036eb76`.
- [Baseline diagnostic compacte](baseline-source-1280x820.png) — SHA-256 `a42dbba1cba948f366486f18a5eeae452b79aeab7196906158fe7a1f68041a93`.
- Les deux images sont issues du binaire courant compilé avec `gui-diagnostics`, SHA-256 `7ce3dd50d691940602587232e449c0e501d63c21f824065416e9ba6f9df40976`. Le manifeste confirme une fixture synthétique et `fixtureRevisionUnchanged: true`. Le titre réel demandé n’a pas été repris par l’état rendu : la barre affiche **Aucun projet actif** et la liste affiche 0 projet. Cette différence de fixture est conservée visible; les captures ne représentent pas les données de l’utilisateur.
- Le diagnostic utilise le thème sombre par défaut et un framebuffer de 1920 × 1028 ou 1280 × 820, de même dimension que le viewport demandé. Le DPI Windows n’est pas mesuré. `agent-control status` n’a trouvé aucune fenêtre live; la capture diagnostique vérifie le rendu du build courant, pas la session de l’utilisateur.

Dans le code avant modification, `shell_ui.rs::NAVIGATION_RAIL_ORDER` contenait Accueil agents, Projets, Nouvelle production et Paramètres. `navigation_rail` dessinait le rail de 76 points hors Navigateur, Montage vidéo et HyperFrames Studio. La Sidebar est dessinée dans `project_selector_ui.rs::active_project_sidebar`; elle contient déjà **VUES DU STUDIO** et la liste **Projets**. La fenêtre Windows possède déjà un contrôle de barre de titre pour afficher/masquer la Sidebar. Les captures utilisateur concordent sur les quatre icônes, l’ordre du rail, la largeur visuelle, l’état Accueil agents et la composition ouverte/repliée; le diagnostic source confirme les mêmes contrôles et la même géométrie générale, avec le thème sombre et une fixture différente.

## Maquette déterministe

![Proposition Accueil agents avec navigation globale dans la Sidebar](proposal-global-navigation-1920x1029.png)

La maquette reprend la capture utilisateur avec la Sidebar ouverte. Les trois entrées sont placées après **Nouveau projet / montage** et avant **VUES DU STUDIO**; **Accueil agents** montre l’état sélectionné. Le séparateur garde distinctes les destinations globales et les vues contextuelles. La section **Projets** reste en place. Le rail et les cadres rouges disparaissent, tandis que le contenu central se décale à gauche de 76 pixels dans ce raster.

Le visuel est une proposition statique. La transcription des icônes est déterministe et l’image centrale source est légèrement étirée sur la largeur rendue pour illustrer la place récupérée; cette mise à l’échelle horizontale ne constitue pas une capture post-implémentation.

## Spécification d’implémentation

Voir [implementation-spec.md](implementation-spec.md). La maquette et cette spécification ont été examinées ensemble avant la modification Rust. Elles préservent les destinations et actions existantes, sans nouvelle page, route ou donnée.

## États et adaptation à vérifier

- État large de référence : Accueil agents actif, Sidebar ouverte et projet Chevaline visible dans la capture utilisateur; 1919 × 1029 pixels, DPI inconnu.
- État compact couvert après implémentation : 1280 × 820 points demandés par le harnais, Sidebar ouverte; le contenu Accueil agents garde sa réorganisation existante. La capture confirme les trois entrées globales, **VUES DU STUDIO**, la section Projets et le contenu central réorganisé. Le défilement et les interactions ne sont pas simulés par le diagnostic.
- État replié : le bouton de barre de titre reste dans le code. La bascule et son focus n’ont pas été observés après compilation, car aucune fenêtre live n’était disponible. Chaque destination active son onglet correspondant s’il existe; sinon elle le crée.
- Aucun mouvement décoratif n’est proposé. Les réponses de navigation restent immédiates; aucun contrôle ne se déplace pendant une saisie.

## Critique de conception

- **Tâche et hiérarchie :** les noms visibles des destinations évitent de faire décoder trois icônes seules. Les vues contextuelles du Studio et les projets restent dans leurs groupes actuels.
- **Densité :** les trois lignes ajoutent environ 93 points au panneau avant les vues du Studio; à 1280 × 820, il faut contrôler le défilement de Sidebar et l’accès à Projets avec une liste longue.
- **Largeur de travail :** retirer les 76 points de rail libère la même largeur centrale. La capture compacte confirme le passage du contenu en deux colonnes et garde les trois entrées visibles; la stabilité des champs et les seuils intermédiaires restent à vérifier en fenêtre redimensionnable.
- **Clavier et accessibilité :** chaque ligne réutilise le widget de Sidebar, transmet son état activé et annonce aussi si le bouton est sélectionné. L’ordre de tabulation, le focus après navigation et les annonces natives restent à observer en fenêtre.
- **Limite de preuve :** la maquette confirme une composition et un mapping de contenu. Elle ne prouve ni clics, ni focus, ni comportement DPI ou fenêtre compacte.

## Résultat après implémentation

Le dernier build `gui-diagnostics` réussi avant l’audit correctif a le SHA-256 `4f4de8a8e25284f67b81703b9e95902b55e95243cbde54bac6aad0f60aeF8734`. Les captures [larges](implementation-captures-post-build/1920x1028/home.png) et [compactes](implementation-captures-post-build/1280x820/home.png) proviennent de ce binaire. Empreintes des PNG : `0c2c6a9117e94076dca2559e7796d88e41b2d744e39e0d8998458c46d9f92844` (large) et `f77fe141be570b8d8bb1b9328771bd4a52117a903c638e3ca0f62890927d8790` (compacte). Je les ai inspectées visuellement : rail absent sur Windows, trois entrées visibles et Accueil agents sélectionné, vues du Studio et section Projets conservées, contenu central décalé vers la gauche. La capture compacte réorganise les cartes en deux colonnes sans tronquer les entrées visibles. Elles prouvent la disposition; elles précèdent le correctif d’ouverture/focalisation, qui ne change pas le rendu.

Les deux manifestes décrivent une fixture synthétique avec un titre Chevaline factice et `projectState: active`; malgré cela, le rendu affiche **Aucun projet actif** et **0 projets**. La capture n’utilise donc pas le projet réel de l’utilisateur et ne vérifie pas son bandeau actif. Le thème est sombre, contrairement au thème clair des captures utilisateur.

Le premier `cargo build --locked --offline --jobs 2 --features gui-diagnostics --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi sans avertissement. Après le correctif d’audit, la reconstruction échoue avant l’édition de liens sur des changements sans rapport avec la Sidebar : module `editing_studio_code_artefacts_ui` introuvable (`app/editing_studio_editor_ui.rs:619`), deux correspondances manquantes pour `EditingStudioView::CodeArtefacts` (`app/agent_runtime_state.rs:288`) et `nearby_lock` déplacé (`editing_studio/code_artifacts_scanner.rs:514,532`). Je n’ai pas modifié ces fichiers de la fonctionnalité CodeArtefacts. `git diff --check` ciblé passe; aucun test n’a été lancé après le correctif.

Aucune fenêtre live n’était disponible : les captures prouvent le rendu du framebuffer, pas les clics, le repli, le focus, le DPI Windows ou les données Chevaline. La capture Home montre aussi **Frame sélectionnée** actif dans le groupe **VUES DU STUDIO**; cet état séparé est conservé tandis que **Accueil agents** est sélectionné dans le groupe global. L’audit de suivi a corrigé les destinations : elles activent maintenant leur onglet existant ou n’en créent un que si nécessaire. Le comportement de navigation est confirmé par lecture du code, mais la compilation du dernier état reste bloquée par les erreurs CodeArtefacts ci-dessus.
