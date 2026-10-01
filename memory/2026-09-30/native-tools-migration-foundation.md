# Socle de migration native `/tools` — 30 septembre 2026

## Faits observés

- Le binaire Rust/egui gérait les recettes agent, les contrôles locaux et leur historique, mais ne recensait pas les 18 identifiants `/tools` dans sa GUI ou sa CLI.
- Deux outils (`audio`, `media`) n’étaient pas présents dans les groupes de cartes d’accueil web.
- `tools/tool-artifact-service.mjs` refusait les artefacts produits par `audio`, `compilation`, `hyperframes` et `vectorize`, alors que ces identifiants existent dans le type `ToolId`.
- Le stockage du prototype était sous `%LOCALAPPDATA%/TrackContent/NativePrototype`; la cible produit demandée est `%LOCALAPPDATA%/TrackContent/Desktop`.
- Les pages stickman utilisent le MP4, le JSON et le dossier de poses sous `public/demos/`.
- Les pages stickman contiennent neuf prompts de pose, un prompt maître de continuité et trois presets graphiques.

## Résolution appliquée

- Ajout d’un catalogue Rust partagé entre la GUI et les commandes CLI `tools` / `tool <module-id>` : 18 modules et deux pages de référence.
- Ajout dans egui d’une page d’accueil agent, de la recherche par nom/catégorie/capacité/moteur, du contexte visible `projectId` / `draftId`, de la navigation vers chaque fiche et d’un index des ressources stickman.
- Portage des pages stickman : neuf images embarquées et prévisualisées, prompts copiables, poses exportables individuellement, trois presets, prompt personnalisé, export du JSON et du MP4; le bundle complet fournit 11 fichiers.
- Ajout à la CLI fermée des commandes `stickman` et `stickman export bundle|manifest|mp4|pose <n>`; elles lisent des contenus intégrés et n’acceptent aucun chemin de destination fourni par l’appelant.
- Les fiches montrent les capacités recensées et le moteur source, avec un état explicite « adaptateur natif non raccordé » pour éviter de faire croire qu’une action web fonctionne déjà dans Desktop.
- Ajout d’une copie SQLite en lecture seule du fichier de base du prototype vers le nouveau chemin Desktop, uniquement si la base Desktop n’existe pas; l’original reste présent.
- Préparation des tables SQLite pour paramètres, projets/révisions, liaisons, médias, opérations, artefacts et reçus d’import.
- Ajout d’un aperçu/import D1 : ouverture source readonly, validation d’identité JSON/colonnes, empreinte avant confirmation, exactitude titre/uniqueness CapCut, détection des conflits, révisions conservées, reçus idempotents et bouton de confirmation dans la GUI.
- Ajout de `d1-preview <source.sqlite>` en CLI pour l’inspection en lecture seule; la commande ne peut pas appliquer l’import.
- Ajout de l’export web localStorage/IndexedDB et de l’aperçu/import explicite dans Desktop : empreinte vérifiée avant confirmation, entrées conservées dans SQLite, binaires extraits sous le dossier de données avec SHA-256, reçus idempotents, projet D1 maintenu actif face à une version navigateur divergente.
- Ajout de `browser-export-preview <export.json>` à la CLI en lecture seule; l’application de l’archive reste une décision GUI.
- Ajout des quatre identifiants d’artefacts manquants à l’API web et des deux cartes d’accueil manquantes.
- Correction des exports JSON Motion et des rendus Variations visuelles, Animation des captures, Vectoriser, HyperFrames et Compilation rapide : l’opération n’est terminée qu’après archivage; un échec de rendu ou de persistance apparaît avec son motif dans le journal et la GUI.
- Remplacement de la dépendance d’exécution à `CARGO_MANIFEST_DIR` et `target/` par une recherche du dossier de distribution depuis l’exécutable; le worker accepte la disposition installée avec ordonnanceur et superviseur, et préfère `runtime/node.exe` au Node du `PATH`.

## Vérifications

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 10 tests réussis, dont le layout d’installation sans `target/`, aperçus/imports D1 et navigateur sur copies, empreintes revérifiées, source intacte, médias binaires vérifiés par empreinte, conservation des conflits et imports idempotents.
- `node --check native/track-content-desktop/resource-supervisor.mjs` : réussi.
- `cargo run --quiet --manifest-path native/track-content-desktop/Cargo.toml -- tools` : 18 modules et 2 ressources en JSON.
- `cargo run --quiet --manifest-path native/track-content-desktop/Cargo.toml -- d1-preview <base D1 locale>` : aperçu en lecture seule de 7 projets, 7 liaisons sûres, aucune liaison bloquée; aucun import n’a été confirmé sur cette base réelle.
- `pnpm exec node --test tests/tool-artifact-catalog.test.mjs` : 15 identifiants qui enregistrent actuellement des artefacts acceptés, puis relus.
- `pnpm typecheck` : réussi.
- `pnpm exec eslint app/components/motion-template-workspace.tsx app/components/visual-variation-studio.tsx app/components/tools-operations-panel.tsx` : réussi sans avertissement après ajout de la dépendance React manquante.
- `pnpm exec eslint app/components/motion-studio.tsx app/components/capcut-compilation-builder.tsx app/components/capcut-frame-animation-studio.tsx app/components/hyperframes-workspace.tsx app/components/vectorize-workspace.tsx app/components/motion-template-workspace.tsx app/components/visual-variation-studio.tsx app/components/tools-operations-panel.tsx` : réussi sans erreur ni avertissement.

## Limite à conserver

Ce travail est un socle et une correction de transition, pas la livraison du logiciel complet. Les 18 interfaces/options détaillées et adaptateurs d’exécution, les vues complètes d’opérations et artefacts, l’import des dossiers et exécutions existants, la lecture vidéo intégrée, le paquet installable et les validations CapCut sur copies restent à implémenter. L’import des sept projets D1 n’a pas été appliqué à la base utilisateur pendant les tests; il est disponible après confirmation dans la GUI. L’archive navigateur est couverte par des fixtures synthétiques, pas encore par un export réel de l’ancien poste. Garder `/tools` actif jusqu’à la validation de toutes les exigences; ne pas annoncer la parité complète à partir du catalogue seul.
