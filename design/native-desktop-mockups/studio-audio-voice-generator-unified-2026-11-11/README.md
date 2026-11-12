# Studio Audio — fenêtre commune de génération de voix

## Demande et parcours

Dans **Studio de montage → Audio → Sources**, l’utilisateur choisit actuellement entre deux boutons et deux fenêtres séparées. Le changement regroupe ces entrées : **+ Générer une voix** ouvre une seule fenêtre; les onglets **Edge TTS** et **Google Gemini** affichent le formulaire propre au moteur choisi. Le premier choix reste Edge TTS; le dernier moteur sélectionné est conservé pour la prochaine ouverture.

Résultat attendu : la voix préécoutée puis validée, la narration complète, les contrôles d’approbation et l’insertion dans la timeline restent visibles dans le même cadre, quel que soit le moteur. Une génération en cours peut être masquée; sa requête continue et son état reste attaché à son moteur.

## Éléments examinés

- **Capture utilisateur de référence :** `baseline-user-capture.png`, 1920 × 1080, jointe à la demande initiale. Elle montre les deux boutons entourés dans **Audio → Sources**. Le build, l’échelle Windows et le facteur egui ne sont pas identifiés.
- **Code :** le bouton et les catégories de sources sont dans `native/track-content-desktop/src/app/editing_studio_audio_ui/sources.rs`; les états communs sont dans `app_state.rs`; le rendu partagé est appelé par les vues large et compacte dans `editing_studio_audio_ui.rs`. Le formulaire Edge et ses validations restent dans `tts_generation.rs`; le formulaire Gemini et son aperçu restent dans `gemini_generation.rs` et `gemini_preview.rs`.
- **Comparaison :** l’emplacement source et les libellés de la capture correspondent au code antérieur, qui affichait bien deux entrées. Les images `postbuild-verified-wide` de la fiche Google Gemini sont des fixtures diagnostiques synthétiques d’un autre état; elles ne sont pas présentées comme capture de la pièce jointe ou comme validation de l’interface après cette fusion.

## Proposition visuelle

`proposal-edge.png` et `proposal-gemini.png` reprennent la capture jointe comme fond et montrent le même cadre avec un moteur actif différent. Ce sont des compositions déterministes de revue, pas des captures d’exécution. Les contenus et actions sont confrontés aux formulaires réellement rendus ci-dessous; la taille logique de la capture jointe reste inconnue. Les détails figurent dans [la spécification](implementation-spec.md).

La fenêtre est bornée à 580 points de large et 730 points de haut, avec une marge de 16 points par rapport à la zone de Studio disponible; elle garde un seul défilement vertical dans le corps et les actions de bas de fenêtre. La capture de référence ne permet pas de déterminer ses points logiques. Le reflow compact, le redimensionnement continu, l’échelle DPI, le focus clavier et le placement réel après compilation restent à observer.

## Résultat du code et captures diagnostiques — 11 novembre 2026

Le code remplace les deux boutons par un seul bouton, un état commun ouvert/fermé et un sélecteur Edge/Gemini. Les sources, bridges, approbations, contrôles de contexte et imports restent séparés par moteur.

Le binaire de diagnostic construit depuis le code courant a pour SHA-256 `140dda3f9a69c16960cec3fea4bfad6368b45253337f0817ecbfd0c2ec5e228c`. Les quatre snapshots egui utilisent une fixture **composition** synthétique; les manifestes confirment que sa révision est inchangée et qu’aucune approbation, action de génération ou parité d’action n’a été testée :

- Edge TTS : [1920 × 1080 points](postbuild-edge-wide/editing-studio-audio.png), [980 × 780 points](postbuild-edge-compact/editing-studio-audio-compact.png).
- Google Gemini : [1920 × 1080 points](postbuild-gemini-wide/editing-studio-audio.png), [980 × 780 points](postbuild-gemini-compact/editing-studio-audio-compact.png).

Revue des images contre le code et la capture de référence : la capture source montre les deux anciens boutons; les snapshots post-build montrent le seul bouton, le titre **Générer une voix**, les choix Edge/Gemini et le corps du moteur sélectionné. Les labels, aides, valeurs visibles et boutons désactivés correspondent à l’état vide de la fixture. À 980 × 780, Edge garde ses champs dans la zone défilante et le pied reste visible; Gemini conserve son avis de confidentialité et les actions dans le cadre. Les snapshots sont des captures natives du framebuffer egui de la build diagnostique; ils ne sont pas la fenêtre utilisateur et ne vérifient pas le focus, les clics, la fermeture clavier/extérieur, une synthèse réelle ou l’import.

`cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` et le build diagnostique agent-update avec `gui-diagnostics` réussissent. Le seul avertissement observé est le `unused_mut` préexistant dans `src/app/script_ui.rs:3176`. Aucun test automatisé n’a été exécuté. La capture de référence reste sans identité de build; les résultats DPI/fenêtre réelle et les interactions restent à qualifier.

## Audit et corrections post-fusion — 11 novembre 2026

La revue a trouvé deux défauts de coordination/observabilité : les deux générateurs pouvaient lancer en même temps des opérations dans **Scripts agents**, et l’état runtime décrivait l’onglet Gemini sans son statut. Les commandes de lancement sont maintenant bloquées quand l’autre moteur travaille, avec une garde dans chaque chemin de génération. L’état runtime Gemini expose statut, phase, but, identifiants de requête/run, résultats, approbation, avis et erreur; il n’inclut pas le texte de narration. Deux espacements Edge ont été réduits pour que **Réglages vocaux** ne soit plus coupé dans le viewport compact. La proposition Edge a aussi été réalignée sur l’ordre des boutons rendu dans l’application.

La build diagnostique finale après audit a le SHA-256 `92487CDC342F14AEE82F6C79A572CCB7A1367245B6F06A9044A16C072AE0683B`. Ses quatre snapshots utilisent toujours une composition synthétique :

- Edge TTS : [large, 1920 × 1080](post-audit-final-edge-wide/editing-studio-audio.png), [compact, 980 × 780](post-audit-final-edge-compact/editing-studio-audio-compact.png).
- Google Gemini : [large, 1920 × 1080](post-audit-final-gemini-wide/editing-studio-audio.png), [compact, 980 × 780](post-audit-final-gemini-compact/editing-studio-audio-compact.png).

Revue post-correction : l’intitulé **Réglages vocaux** est entièrement visible en Edge compact, les quatre pieds restent dans la fenêtre et les deux boutons de la proposition Edge suivent maintenant le même ordre que le code. La capture Gemini compacte montre aussi un avis transitoire du shell **Actualisation…**, sous la fenêtre et sans recouvrir ses contrôles. Les captures vérifient seulement le rendu de ces états synthétiques; elles ne montrent pas une génération en cours, le nouvel avertissement de moteur occupé, le focus, les clics, la fermeture réelle, une synthèse/import ou la fenêtre utilisateur.

La compilation et la build diagnostique ont réussi; les onze tests ciblés de `editing_studio_audio_ui` et le test de sérialisation du runtime passent (0 échec). Cela comprend les six tests modal/aperçu, la garde de concurrence dans les deux sens et la vérification que le texte de narration reste absent de l’état runtime. L’avertissement `unused_mut` dans `src/app/script_ui.rs:3176` reste préexistant. Les nouveaux manifests marquent la fixture comme inchangée et `visualInspectionComplete=true`; `actionParityTested=false` et `humanApprovalTested=false` restent explicites, car aucune parité d’action ni approbation n’a été testée.
