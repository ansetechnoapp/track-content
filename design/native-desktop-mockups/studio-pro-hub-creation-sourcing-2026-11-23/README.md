# Preuves framebuffer — thème Studio Pro, Hub Projets, création en deux étapes, Copilote et sourcing médias

Capture du 23 novembre 2026, après l’audit des cinq modules livrés pour les décisions 2, 3, 4, 5 et 6.
Les six images proviennent du **même exécutable** et du harnais officiel
`native/track-content-desktop/packaging/test-gui-snapshots.mjs`, chacune dans un profil temporaire isolé.

* Exécutable de capture : SHA-256 `42677d97dd015a422f7787766c13825ad2841c0849e4aafd10fbc0519de7cc9f`
  (`cargo build --locked --jobs 2 --bin track-content-desktop-agent-update --features gui-diagnostics`,
  terminé en 9 m 12 s, copié sous le nom attendu par le harnais).
* Le binaire principal `track-content-desktop.exe` n’a pas été remplacé : une session Desktop vivante
  (PID 26480, lancée à 01:12) en détient l’image et Windows refuse de la supprimer. La seconde cible
  `[[bin]]` du même source a été utilisée, comme le prévoit déjà `studio-illustration-script-2026-11-03`.
* Chaque manifeste `snapshots.json` consigne `fixtureRevisionUnchanged: true`,
  `agentPlansOrHumanDecisionsCreated: false`, `actionParityTested: false`, `releasePackageTested: false`
  et `visualInspectionComplete: false` ; les six images ont été inspectées après capture, les observations
  sont ci-dessous.
* À l’heure des captures, la suite Rust passe sur les deux binaires (**1332 réussis, 0 échec, 4 ignorés**
  chacun) et `cargo check --locked` termine sans erreur avec 77 avertissements `dead_code`, aucun ne citant
  un fichier des cinq modules.

## Captures

| Dossier | Surface | Fixture | Viewport | SHA-256 du PNG | Ce que la capture montre |
|---|---|---|---|---|---|
| `projects-hub-1280x820/` | `projects` | `projects-hub` | 1280 × 820 | `fe1cfb2e2b4dbc7d248329bf541f082b6cbf77476710e5933fb1a924f17ce5fe` | Fond quasi noir, accent cyan `#00C1CD` sur **Créer un projet**, **Reprendre dans le Studio** et la pastille **ACTIF** ; ligne d’état verte discrète ; recherche plus quatre puces à compteurs réels **Tous (5) · Liaison vérifiée (2) · Liaison à reprendre (2) · Archivés (1)** ; cartes enrichies (tuile numéro de dossier, `projectId`, `draftId` CapCut, titre observé, motif de liaison). |
| `projects-hub-980x680/` | `projects` | `projects-hub` | 980 × 680 | `0cfeaf525cdb4cb940ca100cc4831da506469c6a0446b2200e646e5fb1d9fb36` | Même Hub en compact : les puces passent à deux rangées, les cartes restent pleine largeur, aucun élément ne chevauche son voisin. |
| `creation-modal-format-1280x820/` | `projects` | `project-creation-format` | 1280 × 820 | `5ff088a257cf89468e1f78effe4545bbf5adb7d7a0e001084fdebf074437841d` | Étape 1 de la modale **Nouveau projet vidéo** : **FORMAT DE SORTIE** avec `16:9 · Paysage` et `9:16 · Vertical` (sélectionné, cyan), **PROFIL DE PRODUCTION** avec les six recettes réelles du catalogue, `01` retenu, **Continuer vers le titre** en accent, **Annuler**, et le Hub estompé derrière le voile. |
| `creation-modal-details-1280x820/` | `projects` | `project-creation-details` | 1280 × 820 | `d450a99d89001c0a774dcbf8945a9921b22494d6927bdb6186ad7a90f4901357` | Étape 2 : récapitulatif « Profil retenu : 01 · Explication de données », « Format du premier montage : 9:16 · Vertical », champ **Titre exact du nouveau projet**, **Vérifier le projet** actif et **Créer et ouvrir le Studio** désactivé avec la mention « Aperçu obligatoire avant toute écriture dans le registre commun » — le garde-fou d’identité est visible, pas seulement testé. |
| `media-sourcing-1280x820/` | `editing-studio-timeline` | `media-sourcing` | 1280 × 820 | `3fbe0ffc34f2d28dbd31907ec66da86bcb96997de30209b37c9de3d706bd518a` | Section **SOURCING MÉDIA · BANQUES LIBRES** dans l’onglet MÉDIAS du Studio, au-dessus de **MÉDIAS DE LA COMPOSITION** : puces `Pixabay`/`Pexels` et `B-roll`/`Images`, champ de mot-clé, bouton **Rechercher** actif, mention cyan « Résultats récents réutilisés, sans nouvel appel API », ligne « 3 résultat(s) — l’original est téléchargé dans le hub projet avant l’insertion », puis les trois états rendus (**Insérer à la tête de lecture**, **Téléchargement…** désactivé, **Insérer (télécharger d’abord)**). Le pastille **Copilote** est visible dans la barre de titre Windows. |
| `studio-dark-1280x820/` | `editing-studio` | `empty` | 1280 × 820 | `ece12466396a5b99c8ddeca5dd70da7fed8556f743faa241c13a7d8dddf5e32a` | Studio sans montage : fond `20,20,20`, panneaux `24,24,28`, aucune trace des beiges et olives supprimés par le module 1 ; **Copilote** et **Aucun montage** dans la barre de titre. |

## Couleurs mesurées sur les captures

Prélevées pixel par pixel sur les PNG ci-dessus (outil `System.Drawing`, coordonnées indiquées) :

| Élément | Position | RVB mesuré | Attendu |
|---|---|---|---|
| Carte de projet (fond) | `projects-hub-1280x820`, x 576 y 470 | `32,32,36` | `STUDIO_SURFACE_BG` |
| Panneau du Hub (fond) | idem, x 576 y 400 | `24,24,28` | `STUDIO_PANEL_BG` |
| Puce Pixabay retenue | `media-sourcing-1280x820`, x 44 y 116 | `32,63,65` | teinte cyan de sélection |
| Pastille Copilote | idem, x 667 y 18 | `26,26,32` | `STUDIO_PANEL_BG` |
| Clip **TEXTÉ** retenu | idem, x 200 y 600 | `33,59,49` | vert désaturé sémantique, plus l’olive `40,55,26` du thème supprimé |
| Clip **IMAGE** | idem, x 550 y 520 | `58,47,77` | violet sémantique |

## Reproduire

```powershell
cargo build --locked --features gui-diagnostics --bin track-content-desktop-agent-update
Copy-Item native/track-content-desktop/target/debug/track-content-desktop-agent-update.exe `
  "$env:TEMP\tc-capture-studiopro\track-content-desktop.exe"
node native/track-content-desktop/packaging/test-gui-snapshots.mjs `
  --executable "$env:TEMP\tc-capture-studiopro\track-content-desktop.exe" `
  --output-dir "$PWD/design/native-desktop-mockups/studio-pro-hub-creation-sourcing-2026-11-23/post-build/projects-hub-1280x820" `
  --working-dir "$PWD" --surface projects --studio-fixture projects-hub --size 1280x820
```

Quatre fixtures de diagnostic ont été ajoutées pour ces preuves, toutes inoffensives et sans réseau,
activées par trois variables transmises par le harnais :
`projects-hub` (quatre lignes de registre synthétiques plus une archive, en mémoire seulement),
`project-creation-format` et `project-creation-details` (modale ouverte, aucune écriture),
`media-sourcing` (trois résultats Pixabay fictifs, `search_request_id` et `download_request_id` laissés
`None` pour que `poll_state` ne lise aucune base). Les variables
`TRACK_GUI_PROJECTS_HUB_FIXTURE`, `TRACK_GUI_PROJECT_CREATION_FIXTURE` et
`TRACK_GUI_MEDIA_SOURCING_FIXTURE` ne changent rien aux surfaces
existantes quand elles sont absentes.

## Ce que ces preuves ne qualifient pas

* **Aucun geste** : le harnais ne presse pas de bouton. L’insertion réelle d’un B-roll à la tête de
  lecture, l’appel réseau Pixabay/Pexels, le téléchargement dans le hub projet et l’ouverture du Studio
  après création restent non exécutés — c’est une règle du projet, pas une lacune d’outillage.
* La clé API de la fixture de sourcing est **posée à vraie** dans l’état synthétique : la capture ne prouve
  pas le comportement réel du Gestionnaire d’identifiants Windows, seulement le rendu quand la clé existe.
* Le compteur Copilote n’est pas visible ici : la fixture ne contient ni tâche ni exécution en échec, la
  pastille affiche donc son libellé sans nombre. Le décompte est couvert par les tests
  `unresolved_home_issue_*`, pas par une image.
* Les largeurs réelles (rail, cartes, panneau) dépendent du DPI de la machine ; le facteur appliqué au
  framebuffer n’est pas consigné par le harnais.
* Le lecteur d’aperçu reste noir avec « Préparation… » : aucun média synthétique n’est branché sur ces
  surfaces.

## Anomalies relevées pendant la revue

1. **Bande vide au-dessus de la première carte active.** Mesurée sur `projects-hub-1280x820` entre
   y 358 et y 456 à la colonne x 576, soit environ 99 px de fond `24,24,28` entre la note
   « Fais défiler cette page… » et le bord de la carte. Elle est aussi présente en compact.
   L’aide `project_cards_grid` et ses deux appelants sont **identiques à HEAD** (`git show` comparé) :
   le défaut ne vient donc pas des cinq modules, et sa cause exacte n’est pas établie ici. La
   piste la plus probable est la mémoire de hauteur de ligne d’`egui::Grid` (0.33.3 ne permet que
   `Align2::LEFT_CENTER`, `set_min_row_height` ne fait que `.max()`), mais rien n’est tranché sans
   expérience ciblée. À arbitrer.
2. **Rouge par carte pour un état non bloquant.** Une liaison `unverified` (« Vérification de la liaison
   CapCut en attente ») et une liaison `missing` s’affichent en `ui_theme::error`, alors que la convention
   de sévérité du dépôt range les refus attendus en avertissement. La bannière rouge alarmiste, elle, a
   bien été remplacée par la ligne d’état discrète (visible en vert en tête du Hub). Le ton par carte
   dépassait le périmètre des décisions livrées : signalé, pas modifié en silence.
3. **Info-bulle « Importer les légendes CapCut… »** en haut à gauche de `studio-dark-1280x820`. Le
   curseur synthétique du mode snapshot reste à l’origine `(0, 0)` et survole le premier contrôle de la
   barre d’actions ; artefact de harnais, pas un défaut d’agencement.
