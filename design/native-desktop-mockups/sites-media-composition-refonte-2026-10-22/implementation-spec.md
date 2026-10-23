# Spécification — Sites et médias avec panneau affiché ou masqué

## Preuves et statut

- **Écran :** `Screen::Sites`, viewport `1280 × 820`, projet « Une minute pour commencer ».
- **Avant — panneau affiché :** [capture native](before-shown-1280x820.png), SHA-256 `3602e4ac89d831e0f018ea7301dc754f8f1fe94c3ca914bafc8a3b97cf85b7d7`.
- **Avant — panneau masqué :** [capture native](before-hidden-1280x820.png), SHA-256 `9434d2e9066a741fd3db9526015f649dd7a41d0e6e291fd6107f3de3424e1875`.
- **Build des deux captures :** `native/track-content-desktop/target/debug/track-content-desktop.exe`, SHA-256 `419f6d15bdae5481d223105e3118a4574eea1f235a364f432c8f1882411ea854`.
- **Après — panneau affiché :** [capture native, 1280 × 820](after-live-shown-1280x820.png).
- **Après — panneau masqué :** [capture native, 1280 × 820](after-live-hidden-1280x820.png).
- **Responsive — panneau affiché/masqué :** [980 × 680, affiché](after-live-shown-980x680.png) · [980 × 680, masqué](after-live-hidden-980x680.png).
- **Planche de maquette :** [proposition V2 avant/après × affiché/masqué](comparison-quatre-etats-2560x1724.png); les captures natives post-build sont listées ci-dessus.
- **Build natif :** bundle `2bb00a1a77ec82c7a3a2fa31ce523c7613e0003f1d5dd81022d44e707cae4`, publié le 23 octobre 2026. Exécutable SHA-256 `fecd91bf1c44bf91e2b9a72cca3e5191d2750432575549eeb245b226610cb079`.

Les deux captures avant viennent de la même session live et du même projet. Elles ont été prises dans chaque état réel du panneau droit. `agent-control.mjs snapshot` produit un framebuffer egui; il ne capture pas les pixels CEF. L’infobulle **Médias du projet** apparaît temporairement sur la capture avec panneau; elle n’est pas une différence de disposition.

Les captures après viennent du bundle natif indiqué ci-dessus, avec le même profil, projet et données Sites que les vues avant, sur une exécution suivante. Elles montrent le shell egui et les dimensions du panneau; les pixels de la fenêtre CEF sont exclus par le contrat de snapshot. La [preuve native détaillée](preuve-native-2026-10-23.md) contient les quatre empreintes et les résultats responsive.

## Géométrie avant/après

### Panneau droit affiché

| Élément | Avant | Après natif |
|---|---:|---:|
| Largeur totale Sites | `≈420 px`, de `x≈76` à `x≈496` | `814 px`, de `x=76` à `x=890` |
| Largeur du panneau droit | `≈784 px` | `390 px`, de `x=890` à `x=1280` |
| Ordre des panneaux | Recherche, Favoris, Tâches empilés | Recherche pleine largeur en haut; Favoris `290 px` et Tâches `484 px` côte à côte dessous |

La carte Recherche devient un bandeau de `164 px` avec trois zones : titre/description, fournisseur **Meta AI** et note de navigation, puis message de connexion. Le dock conserve ses commandes et le projet.

### Panneau droit masqué

| Élément | Avant | Après natif |
|---|---:|---:|
| Largeur totale Sites | `≈1204 px`, de `x≈76` à `x=1280` | `1204 px`, de `x=76` à `x=1280` |
| Largeur du panneau droit | masqué | masqué |
| Ordre des panneaux | Deux colonnes du code actuel : Recherche + Favoris à gauche, Tâches à droite | Recherche pleine largeur en haut; Favoris `360 px` à gauche et Tâches `804 px` à droite dessous |

La touche actuelle **Ctrl+J** continue d’afficher/masquer le panneau. Les captures après montrent ses deux états réels.

## Comparaison avec le code actuel

- `native/track-content-desktop/src/sites.rs`, `Workspace::ui` : `workspace_layout.rs` compose Recherche en bandeau et Favoris/Tâches dessous dans les deux états. À moins de `700` points disponibles, les trois cartes s’empilent; cette branche a été observée à `980 × 680` avec le panneau ouvert.
- `native/track-content-desktop/src/layout.rs`, `LayoutPreferences::panel_width` : la largeur de dock des autres écrans reste partagée. La valeur `sites_panel_width` garde la largeur Sites séparée, avec `390 points` par défaut.
- `Ctrl+J` et les autres actions du shell restent inchangés. `search_panel`, `favorites_panel` / `src/sites/favorites_panel.rs::show` et `tasks_panel` gardent leur rôle métier.

## Données et actions conservées

### Page, recherche et favoris

- **Sites et médias**; **Recherche de vidéos et d’images pour le projet actif.**
- **Gestion des favoris et sélection Flow : panneau droit → Navigateur.**
- **Recherche de médias**; **Trouve des vidéos ou des images avec le fournisseur sélectionné.**
- **Fournisseur d’agent**, valeur **Meta AI**.
- **La navigation et la gestion des favoris sont dans le panneau droit, onglet Navigateur.**
- **Connecte-toi dans le Navigateur du panneau droit. L’envoi de prompts et la récupération des originaux restent désactivés jusqu’à la validation du parcours connecté.**
- **Sites favoris**, boutons **Ajouter une URL** et **Gérer les favoris**.
- Statut : **Dossier à préparer · 5 favoris à reprendre depuis « Track Content »**.
- Texte : **Le dossier « site content » sera créé dans « Autres favoris » à l’ouverture du gestionnaire ou au premier ajout.**
- Texte : **Les 5 URL de « Track Content » sont conservées lors de la reprise.**
- Texte : **Les autres modifications se font dans le gestionnaire Chromium.**

### Tâches actuellement visibles

1. `pixabay · media.download` — `completed · pixabay-broll-download-1028-retry-20261012` — média vérifié, reçu durable conservé.
2. `pixabay · media.download` — `failed · pixabay-broll-download-1028-20261012` — message observé : `thread 'main' has overflowed its stack`; worker terminé avec le code `3221225725`.
3. `pixabay · media.search` — `completed · pixabay-broll-smoke-retry-20261012` — recherche terminée; **12 résultat(s)**. Les six résultats visibles sont **Vidéo Pixabay 80314**, **42305**, **1028**, **126558**, **10822** et **126557**, avec l’action existante **Télécharger l’original**.

Le viewport avec panneau affiché ne montre qu’une partie de la liste avant; le viewport sans panneau en montre davantage. La maquette après reprend les trois tâches observées et leurs états, ainsi que les six résultats visibles; les contenus plus bas continuent de relever du défilement existant.

## Exploration V1 écartée

La première maquette [`after-proposal.html`](after-proposal.html) et son rendu [`after-proposal-1280x820.png`](after-proposal-1280x820.png) sont archivés comme rejetés : l’écart était trop faible. La V2 et ses deux états de panneau la remplacent.

## Implémentation source — 23 octobre 2026

- `src/sites/workspace_layout.rs` place Recherche sur toute la largeur, puis Favoris/Tâches côte à côte dès `700 points egui`; sous ce seuil, les trois cartes s’empilent. Favoris prend `38 %` de la rangée, plafonné à `360 points egui`, pour préserver l’espace des Tâches.
- `src/sites.rs::Workspace::ui` applique cette composition. Avec **Meta AI** sélectionné et au moins `700 px`, la carte Recherche répartit le titre, le fournisseur et le message de connexion en trois zones. Les autres fournisseurs gardent leur formulaire actuel dans la carte pleine largeur.
- `src/sites/favorites_panel.rs` place les actions sous le titre dans la carte étroite et les laisse revenir à la ligne si nécessaire.
- `src/layout.rs` mémorise une largeur de panneau propre à Sites, `390 px` par défaut. `src/app/work_panel_ui.rs` et `src/app.rs` utilisent et enregistrent cette largeur pendant le redimensionnement; les autres écrans gardent `panel_width`.
- L’audit source du 23 octobre a corrigé trois points de cohérence : en fenêtre étroite, le dock garde une largeur minimale bornée par l’espace disponible; le bandeau Recherche suit le même seuil de `700 points egui` que les colonnes; les diagnostics Sites règlent et rapportent `sites_panel_width`, y compris pour les scénarios à `500/720 points egui`.
- La bascule existante **Ctrl+J** n’est pas modifiée. Les images « après » ci-dessus sont les captures réelles post-build.

Le build CEF partagé a terminé; la requête `Build-AgentUpdate --diagnostics` a ensuite construit le bundle natif et la fenêtre de ce bundle a fourni les quatre captures. `git diff --check`, le formatage Rust ciblé et `cargo metadata --locked --offline --no-deps` ont réussi. Aucun test applicatif n’a été lancé. Le statut Desktop conserve une erreur distincte du pont de scripts agents; elle est documentée dans la [preuve native](preuve-native-2026-10-23.md).
