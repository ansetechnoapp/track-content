# Quiz Scanner Dynamique et cadrage du canevas

## Faits observés

- Le brief demandait un seul gabarit Studio Quiz, natif 9:16, avec un clip éditable et une action d’éclatement volontaire.
- Le dossier de ressources contenait les manifestes Quiz Mosaic et Quiz Scoreboard; le rendu du Studio possédait des réglages d’ajustement vidéo, sans cadrage commun aux images et aux Quiz ni mode Canvas Blur.
- Pixi et HyperFrames utilisaient des chemins de rendu séparés. La jauge de compte à rebours du renderer HyperFrames se remplissait dans le même sens que la progression.

## Cause confirmée

- Le manifeste du scanner conservait des styles 16:9 alors qu’il déclarait seulement le ratio 9:16. La validation des styles refusait donc le manifeste, ce qui empêchait aussi les chemins de création et d’expansion des templates de charger le catalogue.

## Résolution appliquée

- Le catalogue Studio n’expose plus que `quiz-scanner-dynamic`; les deux anciens manifestes ont été supprimés du dossier de ressources. Le scanner reste un clip `QuizClip` éditable, avec un bouton d’éclatement manuel.
- Le manifeste définit le canevas natif 9:16, 9 s par défaut, une plage de 5 à 15 s et la palette scanner. Ses styles paysage ont été retirés.
- L’inspecteur expose question, trois choix, réponse correcte, indice image/drapeau, durée, couleurs, CTA et cadrage.
- Le modèle de composition version 12 conserve les modes de cadrage communs aux vidéos, images et Quiz. Pixi et HyperFrames rendent Ajuster, Remplir et Canvas Blur; les duplicatas floutés remplissent le canevas sans déformer le média net.
- L’audit de suivi a corrigé trois écarts : le lecteur natif force désormais le mode de cadrage enregistré pour les images; le fond flouté des vidéos Pixi suit maintenant l’ordre de sa piste et reste juste sous son premier plan; `SolidColor` est rendu dans Pixi et dispose d’un choix de couleur dans l’inspecteur.
- Le lecteur natif affiche aussi les fonds `SolidColor`. Pour les clips vidéo/image ordinaires, le flou reste rendu par Pixi et HyperFrames; le chemin de lecture egui direct n’applique pas de filtre gaussien.
- Le Quiz utilise le canevas graphique vertical dans les projets paysage. Les deux renderers synchronisent le compte à rebours en décroissance et la révélation verte.

## Prévention

- Le chargement du catalogue valide les styles de ratio contre les ratios déclarés; les tests de contrat gardent le scanner vertical et vérifient Canvas Blur pour vidéo, image et Quiz.
- Les préférences de cadrage sont conservées lors des découpes/suppressions en ripple et supprimées quand le clip correspondant est supprimé.

## Validation

- Aperçus PNG réels du renderer HyperFrames, 1080 × 1920 : [frame avant révélation](quiz-scanner-dynamic-preview.png) et [frame de révélation](quiz-scanner-dynamic-reveal.png).
- `node --test tools/studio-composition-render.test.mjs` : 37 réussis; le test de couches Pixi a aussi été relancé après la dernière correction : 1 réussi. Il vérifie les z-index `[1, 5, 12, 13]` et la couleur `#123456`.
- `node --test tests/quiz-composition-contract.test.mjs` : 5 réussis.
- Le test natif `native_image_preview_uses_the_clip_fit_mode` : 1 réussi; `Cover` atteint bien la couche d’aperçu image.
- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check`, `git diff --check` et `cargo check --tests --manifest-path native/track-content-desktop/Cargo.toml` : réussis après l’audit; la compilation de vérification n’a produit aucun avertissement.
- Suite Rust complète (`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`) : 1094 réussis, 5 échecs, 4 ignorés. Le test de conception et les trois tests `worker::tests::media_command_*` qui échouaient sur des limites de temps en parallèle réussissent chacun lorsqu’ils sont relancés seuls.
- Un échec isolé persiste hors des fichiers modifiés : `sites::flow_browser::embed::browser_job::tests::closing_job_terminates_root_and_same_executable_descendant` ne publie pas le PID du processus descendant. La suite Rust complète n’est donc pas entièrement verte.
- Les captures donnent une preuve visuelle du rendu portrait avant/après révélation. Les contrats testent aussi le canevas vertical dans une sortie paysage; aucune capture paysage réelle n’a été produite.
