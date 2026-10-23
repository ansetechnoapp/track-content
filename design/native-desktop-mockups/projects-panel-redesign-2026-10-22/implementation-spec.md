# Projets — proposition de recomposition

Date : 22–23 octobre 2026  
Portée : écran natif `Screen::Projects` uniquement  
État : implémentation compilée, audit visuel runtime effectué et captures réelles « avant/après » conservées.

## Ce qui est comparé

La planche `before-after-panel-states.png` montre quatre vues au même format illustratif (1280 × 800) :

| État | Source et statut |
|---|---|
| Avant, panneau masqué | Reconstitution du flux vertical depuis le code actuel; cet état n’a pas été capturé dans une fenêtre. |
| Après, panneau masqué | Proposition déterministe, deux colonnes de projets dans la largeur disponible. |
| Avant, panneau affiché | Capture diagnostic du 8 octobre 2026, build v5.19, 1600 × 1000; fixture synthétique, pas une capture actuelle. |
| Après, panneau affiché | Proposition déterministe, une colonne adaptée à la zone centrale réduite; le contenu du dock est volontairement marqué comme non simulé. |

La planche `before-after-panel-states.png` reste une proposition de conception, pas la preuve du rendu après modification du binaire. Une capture du build Debug courant a depuis été obtenue avant le patch; elles sont conservées séparément dans `implementation-captures/`.

## Preuve avant — build courant avant le patch

Le processus live utilisait `native/track-content-desktop/target/debug/track-content-desktop.exe`, SHA-256 `419F6D15BDAE5481D223105E3118A4574EEA1F235A364F432C8F1882411EA854`. Le contrôleur a confirmé l’écran `projects`, le projet actif `Une minute pour commencer` et un viewport `1920 × 1032`.

| État avant | Capture et empreinte | État observé |
|---|---|---|
| Dock visible | `implementation-captures/before-panel-visible-live.png` · `1D441D23A811B161C723185F779EE08F1274C75F8728E98EB31B2D98B2ED194` | Synchronisation réussie, 10 actifs, 1 archivé, 1 liaison à vérifier; le dock affiche réellement son contexte Projets. |
| Dock masqué | `implementation-captures/before-panel-hidden-live.png` · `567FA962A7BBBD2D31BBF791E66A4C8BE2C65FD6204825ECA3EA57746A3BD1FA` | Même écran/profil/viewport, mais la synchronisation était passée à `Running`; son avertissement conditionnel apparaît. |

La transition d’état du registre entre les deux images est un écart de capture, pas un changement de panneau. La capture historique et la proposition 1280 × 800 ci-dessus restent distinguées des observations live.

## Avant — captures de comparaison au même viewport

Pour comparer les pixels à taille égale, l’ancien exécutable Debug (SHA-256 `419F6D15BDAE5481D223105E3118A4574EEA1F235A364F432C8F1882411EA854`) a été relancé dans la même session Projets et le même viewport que le bundle après, `1280 × 820`.

| État avant | Capture et empreinte | État observé |
|---|---|---|
| Dock masqué | `implementation-captures/before-panel-hidden-live-1280x820.png` · `FE59D291989F1D35B31F43CBA397D3B372AB15099126667D6F583A4C670DD6A7` | Une seule colonne; `＋ Créer un projet` sur une rangée séparée sous le titre. |
| Dock visible | `implementation-captures/before-panel-visible-live-1280x820.png` · `FF1AF177507FE6A290C6B4E93AC63004CCA89C11A31C8EC9295711EE63D927EC` | Les boutons des cartes débordent sous le dock droit; le bouton de création reste sous le titre. |

Ces captures montrent `Running` et l’avertissement de correspondance du registre dans les deux états. La capture dock visible prise pendant le redémarrage du navigateur montre aussi son écran d’ouverture. Les captures précédentes de `1920 × 1032` restent archivées sous leurs noms sans suffixe de viewport.

## Preuve après — bundle recompilé

Le bundle `d147ed025875dc7727889b156dc0024f9dda9327d1d993706143276cc7f3ca60` utilise le runtime CEF 154.0.34, dont l’identité a été vérifiée à l’exécution. Les deux captures ci-dessous sont des PNG du framebuffer natif `egui`, produits dans la même session Projets à `1280 × 820`.

| État après | Capture et empreinte | État observé |
|---|---|---|
| Dock masqué | `implementation-captures/after-panel-hidden-live.png` · `236E8893727734E2FD091DCF17D69949C1390C0B8AD9522983EB825C847B767C` | Le contenu Projets utilise deux colonnes; le titre et `＋ Créer un projet` restent sur une rangée. |
| Dock visible | `implementation-captures/after-panel-visible-live.png` · `EB8C1851F2182446603A1C3894C0283CE5ADC0DB56E15282DFCC76AAEFD6FA9C` | La zone centrale réduite utilise une colonne; le titre et l’action de création restent sur la même rangée. Le navigateur CEF est actif et l’identité runtime est vérifiée. |

Les captures de comparaison `before-panel-*-live-1280x820.png` et `after-panel-*-live.png` ont la même résolution `1280 × 820`. Les captures avant plus larges `1920 × 1032` sont conservées comme référence supplémentaire. Pendant les captures après, le service des scripts agents était arrêté. Les cartes du registre local restaient visibles, mais leurs liens Studio/CapCut n’étaient pas vérifiés. Cet état du service est indépendant du changement de mise en page.

## Changements visibles proposés

1. **En-tête rassemblé.** `Projets` reste à gauche; `＋ Créer un projet` passe dans la même rangée, à droite. L’action n’est ni renommée ni déplacée vers un autre écran.
2. **État du registre regroupé.** Le chemin `Registre canonique`, le texte de synchronisation, les compteurs actifs/archivés et l’avertissement existant tiennent dans un seul bandeau. Aucun statut n’est supprimé ou fusionné avec un autre.
3. **Projets actifs disposés en grille responsive.** Deux colonnes quand le dock droit est masqué à ce viewport; une colonne quand le dock est affiché et réduit la largeur centrale. Les projets restent dans le même ordre et dans la même page défilante.
4. **Chaque carte a une hiérarchie stable.** Titre et badge en haut; dossier, identifiants et état de liaison au centre; actions dans une rangée inférieure. Les mêmes commandes conditionnelles restent présentes.
5. **Archives en fin de liste.** `Projets archivés (1)` reste après les actifs, avec son statut et l’action prise en charge.
6. **Le shell et le dock ne changent pas.** La capture garde les menus, les onglets et le rail; le bouton de panneau du shell reste sélectionné quand le dock droit est affiché. La largeur de dock dessinée (280 px) est seulement un exemple; en production la largeur reste réglable et mémorisée.

La proposition conserve l’apparence claire de la capture de référence; elle ne propose pas de changement de thème. Le motif hachuré et son libellé dans le dock sont des annotations de maquette, pas une interface à implémenter.

## Textes, actions et conditions à préserver

Écran initial représenté : registre synthétique chargé, trois projets actifs, un archivé, synchronisation automatique en attente, formulaire de création fermé, galerie de médias non ouverte, dock droit masqué ou affiché selon la vue.

Libellés repris de `workspace_screens_ui.rs` :

- En-tête : `Projets`; `Les projets sont lus directement depuis le registre project/. Leur synchronisation est vérifiée automatiquement.`
- Statut : `Registre canonique : …`; `Synchronisation automatique en attente.`; `3 actifs · 1 archivés dans le registre canonique` et l’avertissement complet sur la correspondance Studio/D1/CapCut.
- Commande : `＋ Créer un projet`.
- Sections : `Projets actifs (3)`; `Fais défiler cette page pour voir tous les projets et les archives.`; `Projets archivés (1)`.
- Carte active disponible dans la base native : `Ouvrir le dossier`, `Activer`, `Médias du projet`.
- Carte active sans résumé natif : `Ouvrir le dossier`, `Médias du projet`; pas de bouton `Activer`.
- Carte archivée : `Médias du projet`; pas de bouton `Ouvrir le dossier` ni `Activer` dans le code actuel.
- États de liaison représentés : `Vérification de la liaison CapCut en attente`; `Liaison CapCut indisponible ou bloquée`; état `ACTIF` / `ARCHIVÉ`.

Les données des captures sources (`Diagnostic natif — fixture synthétique`, `Projet local — identité synthétique`, identifiants `gui-*`, chemins `0000000*`) sont des exemples du profil diagnostic v5.19. Aucune donnée de projet de production n’a été lue.

### Correspondance des actions

| Contrôle | Comportement actuel à préserver |
|---|---|
| `＋ Créer un projet` | Ouvre le formulaire avec `Titre exact du nouveau projet`. `Vérifier le projet` devient actif après saisie; l’aperçu affiche le dossier prévu et l’action. `Confirmer la création` reste désactivé jusqu’à ce que l’aperçu corresponde au titre courant; les états occupé et spinner restent visibles. |
| `Ouvrir le dossier` | Ouvre le module `dossiers` sur le dossier de cette identité. |
| `Activer` | N’apparaît que si le projet dispose déjà d’un résumé natif; l’action reste désactivée pendant un import média ou projet. |
| `Médias du projet` | Ouvre la galerie de ce projet, sans importer ni activer le projet implicitement. |
| Icône du dock droit | `Masquer le panneau droit en conservant son contenu ouvert.` quand il est visible à droite; `Afficher le panneau à droite.` quand il est masqué. Le raccourci `Ctrl+J` et le menu `Affichage` restent inchangés. |

Le formulaire, les états vide/erreur/succès, les erreurs de liaison détaillées, la galerie et l’état activé non synthétique ne sont pas illustrés par cette planche. La liste des textes ne prétend donc pas couvrir tous les états visuels de l’écran.

## Implémentation responsive

- L’en-tête utilise une rangée enveloppée : le titre et `＋ Créer un projet` restent côte à côte quand ils tiennent, puis le bouton passe sur la ligne suivante à petite largeur.
- Le chemin canonique, la synchronisation, les compteurs, l’erreur de registre et l’avertissement conditionnel sont regroupés dans un bandeau pleine largeur.
- `project_card_columns` choisit deux colonnes à partir de `1120` points réellement disponibles et une colonne en dessous. Il ne teste pas l’état du dock : un dock redimensionné et les fenêtres étroites déclenchent le même reflow automatiquement.
- La grille conserve l’ordre du registre en lecture par rangée. Les cartes actives et archivées utilisent la même largeur de colonne; les titres/badges et les actions sont enveloppés. Les boutons restent accessibles en une colonne étroite.
- Les actions, leur disponibilité, les messages de liaison et les identifiants restent ceux du code courant; seules leur hiérarchie et leur position changent.

## État de validation après patch

**Revue de code et runtime, 23 octobre :** les contrôles, textes, conditions, retour d’erreur et états conditionnels ont été relus dans `workspace_screens_ui.rs`. Les actions `Ouvrir le dossier`, `Activer` et `Médias du projet` gardent leur comportement et leurs gardes; la création, la galerie, les messages et les états vides sont conservés. La grille parcourt les projets dans l’ordre du registre, ligne par ligne.

La première capture après a révélé un défaut d’en-tête : le bouton descendait sous `Projets` malgré une largeur suffisante. La rangée utilisait une mesure intérieure trop faible. Le calcul a été corrigé en partant de la largeur disponible avant `horizontal_wrapped`, avec l’espacement du thème; la nouvelle capture confirme l’alignement côte à côte avec le dock visible comme masqué.

`rustfmt --edition 2024 --config skip_children=true --check src/app/workspace_screens_ui.rs` et `git diff --check -- native/track-content-desktop/src/app/workspace_screens_ui.rs` passent. `Build-AgentUpdate.mjs --diagnostics` a compilé et publié le bundle ci-dessus; la compilation n’a pas signalé d’erreur. Elle a affiché 41 avertissements dans d’autres modules. Aucun test n’a été exécuté. Le navigateur a d’abord refusé son profil encore en fermeture; après reprise, le runtime CEF 154 a démarré et son identité a été validée.

Les deux captures after sont prises depuis le binaire publié, et non depuis les aperçus statiques. Les aperçus de conception restent disponibles séparément pour référence.

## Sources, inventaire et comparaison

- Propriétaire de l’écran : `native/track-content-desktop/src/app/workspace_screens_ui.rs`, méthode `projects_screen`.
- Route : `screen_key("projects")` vers `Screen::Projects` dans `app/agent_runtime_state.rs`; accès aussi par l’entrée `Projets` de `NAVIGATION_RAIL_ORDER` dans `app/shell_ui.rs`.
- Données/états : `app/project_state.rs`, `app/app_state.rs`.
- Dock : `app/native_titlebar.rs`, `app/shell_ui.rs`, `app/work_panel_ui.rs`, `work_panel.rs`.
- Référence historique : `refonte-2026-10-08/observations/build-current/projects-current-v519-active.png`; manifesté comme build diagnostic v5.19 SHA-256 `d5c5aa458fe9df936b15a070d3dc3c0a05f45bcdf3c34a9b4d182d695f0ce021` dans `observations/build-current/README.md`.

### Écarts trouvés entre code actuel et capture historique

- La capture d’octobre affiche un onglet dock `Infos projet`; l’enum actuel `work_panel::Tab` ne déclare pas cette vue (les labels incluent `Accueil`, `Agents`, `Terminal`, `Journal`, `Ports`, `Sortie`, `Navigateur`, `Aperçu vidéo`, `Média`). L’onglet montré ne doit donc pas être repris comme preuve du dock actuel.
- Le code actuel dessine `Médias du projet` pour les cartes actives et archivées; la capture v5.19 ne montre pas cette commande. La planche garde la capture ouverte inchangée et reprend la commande du code dans les reconstructions/propositions. Elle n’est pas présentée comme une nouvelle fonctionnalité.
- La capture montre une fixture de diagnostic isolée, une synchronisation en attente et un dock déjà ouvert. Aucun état de production n’est visible.

### Revue des images générées

Les trois propositions sont composées en SVG déterministe puis rendues en PNG avec `sharp`; ImageGen n’a pas servi à fabriquer des pixels d’interface afin d’éviter les libellés faux. Les textes, badges et actions affichés dans les propositions ont été confrontés à `projects_screen`, aux gardes de ses actions et aux mêmes valeurs synthétiques de la capture archivée. Le dock est explicitement annoté comme une emprise non simulée. La seule case « avant » issue d’une capture est l’image archivée ouverte; les autres cases sont des propositions ou une reconstitution signalée.

## Éléments

- `before-after-panel-states.png` — planche comparative à quatre vues.
- `panel-hidden-before-after.png` et `panel-visible-before-after.png` — comparaisons directes des deux états du panneau.
- `before-panel-open-archived.png` — capture v5.19 archivée, inchangée.
- `before-panel-closed-reconstruction.png` — reconstruction statique du layout vertical à dock masqué, non observée.
- `after-panel-closed-proposal.png` et `after-panel-open-proposal.png` — maquettes proposées.
- `render.mjs` — rendu reproductible des SVG/PNG.

Les captures runtime du build recompilé dans les deux états du dock sont disponibles dans `implementation-captures/`; la capture avant/masqué et après/masqué ne provient pas du même viewport (voir les dimensions consignées ci-dessus).
