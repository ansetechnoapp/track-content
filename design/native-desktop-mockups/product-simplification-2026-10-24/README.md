# Simplification du parcours natif — 24 octobre 2026

**État :** maquettes déterministes relues avant code; la tranche native correspondante est compilée et capturée après build. Les trois PNG « après » ci-dessous sont des captures live distinctes des maquettes SVG/PNG, qui restent des propositions pré-code avec cartes et identifiants synthétiques.

## Preuves de départ

Fenêtre `1280 × 820`, build diagnostic `2bcb8c56bdae9688ba4ffd392313d5dc3ef4b7c58ed246a37534c41d49fae58a`, exécutable SHA-256 `336ee1d3a410c7215283244b6227032b90168b8f5a7149f2945e1d2f78b29690`. Build publié par `packaging/Build-AgentUpdate.mjs --diagnostics` depuis l’arbre source alors courant. Contrôle `agent-control status` : processus `27712`, session `2424bf72-9557-466e-bc1e-a78c88e6c6df`, projet actif « Une minute pour commencer », `projectId projet-3f424433-6d23-4ac7-8b78-56d34be295d7`.

| Écran et état | Capture native avant | SHA-256 |
|---|---|---|
| Projets; navigateur du dock visible; 10 actifs et 1 archivé; erreur réelle du pont des scripts agents | [Capture egui](references/before-projects-egui-1280x820.png) | `a72204850babebe3adb5360d5f6ad09938f8c3eea3d9874a738e8ef3780e1e4b` |
| Nouvelle production, étape **02 Brief et sources**; profil **Explication de données v3**; source obligatoire vide | [Capture egui](references/before-production-brief-egui-1280x820.png) | `c122ef163c5d4f7a6ee2f02cd13162c9a2bae2bfe39a13a130bd89504340a48f` |

Le panneau navigateur à droite était visible, mais le framebuffer egui n’inclut pas les pixels de la WebView enfant. Les captures montrent son cadre et son contenu blanc de cet état; elles ne vérifient pas l’état du contenu web. La capture Projets montre le message « Le pont des scripts agents ne répond plus » et une correspondance Studio/D1/CapCut non vérifiée. Ces états sont conservés dans les propositions, pas remplacés par un faux succès.

### Comparaison code–capture

- `src/app/production_ui.rs::render_brief_editor` affiche le projet, son `projectId`, un second bouton de changement et le champ « Titre exact du projet ». La capture étape 02 montre ces quatre éléments; `production_readiness` bloque aussi si le titre ne correspond pas. `app/project_state.rs` resynchronise déjà `shell.project_title` depuis le projet canonique. Le titre à enregistrer existe donc sans seconde saisie.
- `src/app/shell_ui.rs::NAVIGATION_RAIL_ORDER` expose **Importer les projets** comme destination de premier niveau. `src/app/workspace_screens_ui.rs::import_screen` présente des migrations D1 et navigateur avec aperçu, empreinte et confirmation. La capture Projets confirme que la migration concurrence visuellement le parcours quotidien; le menu **Fichier** et la destination agent `import` possèdent déjà des chemins d’accès séparés.
- Le contenu visible de Projets, le compte du registre, l’erreur de synchronisation et les libellés du brief correspondent aux propriétaires Rust indiqués ci-dessus. Le texte d’introduction proposé nomme explicitement le registre local et renvoie au statut ci-dessous, au lieu d’affirmer une synchronisation automatique qui contredit l’erreur observée. Les titres, identifiants et détails des cartes de projets dans les maquettes sont **synthétiques**; elles montrent deux cartes représentatives sur les 10 actives. Le statut de liaison reste celui du dernier rapprochement tandis que le message de l’état courant indique que les liens externes ne sont pas vérifiés.

## Proposition d’interface

### Projets

![Projets avec la migration repliée](projects-import-collapsed.png)

![Détails de migration dépliés](projects-import-expanded.png)

Retirer **Importer les projets** du rail principal. Ajouter sous l’état du registre un bloc replié **Données existantes**. Une fois ouvert, il explique « Migrer un ancien D1 ou un export de stockage local vers Desktop », expose **Ouvrir l’import de données…** et précise qu’un aperçu précède toute écriture. Le bouton ouvre la destination `Screen::Import`; il ne lance pas l’import. Garder **Créer un projet** comme action principale et garder l’entrée **Importer les projets** du menu **Fichier** comme accès explicite.

Les cartes, leur activation, l’ouverture du dossier, la galerie média, les états de synchronisation, les aperçus et reçus d’import gardent leur comportement actuel. L’adresse `import` demeure dans le contrat des commandes agents; enlever un accès du rail ne supprime pas le routeur.

### Nouvelle production

![Brief de production avec contexte projet unique](production-brief-after.png)

Dans l’étape **Brief et sources**, garder le titre et l’identifiant du projet dans le contexte global, puis supprimer le second bloc projet du brief et le champ **Titre exact du projet**. Le champ **Résultat attendu** et les sources nécessaires gardent leurs libellés et leurs actions. À la création du plan, le titre est repris du projet actif; le stockage relit encore le projet Desktop et bloque l’enregistrement si le titre enregistré dans Desktop a changé depuis le chargement. L’interface ne prétend pas qu’un plan est déjà enregistré.

Le sélecteur projet global et **Changer de projet actif…** restent visibles. Le choix de recette, les étapes **Profil**, **Brief et sources**, **Plan**, **Revue humaine**, les champs de source actuels, l’exécution des contrôles et la revue du plan sont conservés. La maquette ne prétend pas encore remplacer les chemins de fichier par une sélection de média; c’est un lot fonctionnel distinct.

## Correspondance des contrôles

| Contrôle | Action ou donnée existante |
|---|---|
| **＋ Créer un projet** | Ouvre le formulaire actuel de création dans `projects_screen`. |
| **Données existantes** | Déplie/replie le détail de migration, sans lire ou écrire une source. |
| **Ouvrir l’import de données…** | Ouvre `Screen::Import`; l’utilisateur garde l’aperçu et la confirmation explicite. |
| **Changer de projet actif…** | Ouvre Projets comme actuellement. |
| **Résultat attendu** | Alimente le même `brief` du plan natif. La note précise que la liaison au `projectId` aura lieu à l’enregistrement. |
| Champ de source actuel | Reste un chemin contrôlé à l’enregistrement; sélecteur de média à concevoir séparément. |

Dans cette tranche, le seul accès retiré est le raccourci **Importer les projets** du rail. L’import existe toujours par le menu Fichier, Projets et la route agent. Aucun réglage, donnée, moteur ou état de reprise n’est supprimé.

## Implémentation native et preuves après build

La tranche a été appliquée dans `native/track-content-desktop/src/app/shell_ui.rs`, `workspace_screens_ui.rs`, `production_ui.rs` et `run_state.rs`.

- **Projets :** retrait de l’entrée **Importer les projets** du rail. Le panneau replié **Données existantes** ouvre `Screen::Import`; il ne lit ni n’écrit la source et l’aperçu/confirmation restent en place. Le menu **Fichier** et la destination agent `import` restent accessibles.
- **Nouvelle production :** suppression du bloc projet répété et du champ « Titre exact du projet ». Le contexte global conserve le titre et le `projectId`. Le plan prend le titre du registre canonique, et le worker relit `project/Info.md` avant sauvegarde pour revérifier identité, titre et archivage.
- Aucun changement de projet, brouillon, import, fichier de production ou liaison CapCut n’a été déclenché par ces prises. Les validations d’identité déjà présentes restent actives.

Build `Build-AgentUpdate.mjs --diagnostics` réussi : bundle `74c25e7cfe5ccb2ea1a9e4ec97b59260a40a1fd24df9f801bc8ec578769703ac`; exécutable SHA-256 `c040be0d3d9d158a72aab9225b14c67a4be43f2fe67bc54c183d5b13b8795b5f`. Compilation réussie avec 43 avertissements Rust préexistants hors des fichiers modifiés. Aucun test n’a été lancé.

Captures natives egui du build final, viewport `1280 × 820`, session `9b642ac2-e8f3-42dd-8a5a-a9ab400f54bd`, projet inchangé « Une minute pour commencer » (`projet-3f424433-6d23-4ac7-8b78-56d34be295d7`) :

| État après build | Capture | SHA-256 |
|---|---|---|
| Projets — **Données existantes** replié | [PNG natif](post-build/projects-collapsed-egui-1280x820.png) | `49e064a36e7fcc64447008122d50e91424e7643b5b006d53de756c7a05c2ac8e` |
| Projets — détails dépliés | [PNG natif](post-build/projects-expanded-egui-1280x820.png) | `1bd29dee61947af965a6a2c9babe38693f3b038fbdff03f0fa390a04e075e669` |
| Brief — étape **02 Brief et sources** | [PNG natif](post-build/production-brief-egui-1280x820.png) | `ba44fa205d546145777290564fede5696308cd6e525ee96ba2a4e2255353329` |

Les captures montrent le vrai projet, tandis que les cartes des maquettes pré-code sont explicitement synthétiques. Le brief conserve le champ de source et son panneau Sources commence au bord inférieur de la capture. Le framebuffer egui ne contient pas les pixels de la WebView enfant; le grand viewport blanc ne qualifie donc pas le contenu web. L’erreur live **« Le pont des scripts agents ne répond plus »** reste affichée; aucune synchronisation réussie n’est revendiquée. La revue visuelle indépendante n’a relevé aucun écart fonctionnel dans les trois états capturés.

