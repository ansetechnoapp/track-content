# Aperçu SVG du module Vectorize natif — 3 octobre 2026

## Contexte

Le module Vectorize de Track Content Desktop enregistre `optimized.svg` parmi les résultats du projet. Cette tranche ajoute son aperçu dans le workspace natif.

## Symptôme observé

Les actions génériques d’aperçu envoyaient les octets du SVG au décodeur `image`, compilé uniquement avec JPEG, PNG et WebP. Le fichier pouvait être ouvert depuis le dossier ou exporté, mais l’interface ne pouvait pas le montrer.

## Cause confirmée

`artifact_access::image` vérifiait le chemin Desktop, la limite de 20 Mio et le SHA-256, puis utilisait exclusivement `image::ImageReader`. Le décodeur ne prend pas en charge SVG.

La première correction SVG réutilisait `egui_extras` avec `Options::default()`. La source locale exacte de `usvg 0.45.1` confirme que le resolver chaîne par défaut ouvre les chemins d’image du SVG sur disque. Un artefact SVG Desktop pouvait donc demander au preview de lire une image externe locale. Le hash du SVG parent ne protégeait pas cette ressource indirecte.

La première version de l’aperçu gardait seulement le nom et le projet. Un artefact homonyme d’un autre outil pouvait donc apparaître sous Vectorize. L’identité de cache doit inclure l’outil et l’`artifact_id` exacts. L’ajout de cette vérification a aussi exposé `E0382` au build : une boucle `for` consommait le vecteur avant un second parcours. La boucle a été corrigée pour emprunter les entrées (`for artifact in &vectorize_artifacts`); la recompilation après gel reste le contrôle de clôture.

La première version de l’aperçu gardait seulement le nom de fichier et le projet. Un artefact homonyme d’un autre outil pouvait alors apparaître sous Vectorize. L’identité de cache doit inclure l’outil et l’`artifact_id` exacts.

## Résolution

- Ajout d’`egui_extras` à la même version exacte qu’egui/eframe, avec uniquement la fonctionnalité `svg`.
- Le chargement d’artefact garde le contrôle du chemin, de la taille et de l’empreinte avant de choisir le décodeur SVG sur extension `.svg`; les images raster gardent leur parcours existant.
- Les options du renderer sont maintenant explicites : le resolver des chemins est remplacé par un resolver qui refuse chaque référence chaîne; les data URLs intégrées gardent leur resolver par défaut. `resvg 0.45.1` est déclaré directement pour configurer le type `usvg::Options` déjà utilisé par `egui_extras`.
- Le renderer SVG produit un `ColorImage` au plus grand dans 600×520 px, en conservant le ratio. Le panneau Vectorize propose « Aperçu SVG » et réutilise le worker d’artefacts asynchrone.
- La liste des artefacts Vectorize réutilise également les contrôles asynchrones partagés, ce qui rend `output.mp4` prévisualisable dans Desktop et garde l’export de copie hors du thread UI.
- À la réception d’un nouveau reçu `vectorize.run` validé, l’interface invalide uniquement la texture `optimized.svg` du projet courant; elle ne réinitialise pas les autres aperçus partagés.
- Le cache d’aperçu conserve aussi `artifact_id` et `tool_id`; Vectorize ne présente que le `optimized.svg` exact encore enregistré pour le projet, et une exécution Vectorize n’efface pas un fichier homonyme d’un autre outil.
- Ajout de tests source pour une image SVG valide, un balisage invalide et le plafond d’octets.
- Tests source de régression : le resolver refuse les chemins et un SVG qui référence un PNG temporaire externe rend une image entièrement transparente. Le test passe désormais par la validation du chemin autorisé et le décodeur commun des artefacts enregistrés, ce qui couvre l’empreinte et le dispatch sur l’extension SVG. Un garde RAII retire son dossier temporaire même lorsqu’une assertion panique.
- Aucun changement au format d’artefact, au contenu du SVG ou au projet CapCut.

## Prévention

Toujours valider l’empreinte enregistrée et la limite d’octets avant décodage. Garder le rendu vectoriel dans le processus natif, borner les dimensions de sortie et ne pas enregistrer une dépendance à un WebView ou à un outil externe pour montrer un artefact.

## Validation

`rustfmt --check` et `git diff --check` passent sur les fichiers de cette tranche. La source locale de `usvg 0.45.1` confirme le resolver fichier par défaut et sa propriété configurable; le code ferme désormais ce chemin d’accès. Revue statique supplémentaire : la taille cible est appliquée par egui_extras avant l’allocation de la pixmap; le cache d’aperçu est lié à l’identifiant et à l’outil de l’artefact. Après le gel, la suite `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` passe à 170 réussis, 0 échec et 1 ignoré (test d’import D1 réel opt-in). Le lockfile est cohérent avec les dépendances verrouillées.

## Limites

Le workspace SVG n’a pas encore été ouvert dans une fenêtre Windows et l’archive Desktop n’a pas été reconstruite après cette tranche. La validation GUI et l’installation restent nécessaires avant d’annoncer le paquet prêt.
