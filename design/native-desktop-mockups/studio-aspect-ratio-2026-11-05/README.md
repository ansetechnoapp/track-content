# Format de sortie dans Montage vidéo — 5 novembre 2026

## Demande et tâche

Depuis **Studio de montage → Montage vidéo**, choisir le format de sortie avant d’ajouter un média, puis pouvoir le changer plus tard sans perdre les clips. Quand une source n’a pas le même ratio que le canevas, choisir si l’image entière reste visible ou si elle remplit le cadre par recadrage.

La capture jointe montre le panneau **Aperçu du montage** dans un état vertical à **576 × 1024**. Elle sert de référence visuelle utilisateur, à 880 × 497 pixels. Son empreinte de build et son facteur d’échelle ne sont pas fournis. La correspondance avec le code courant est confirmée pour l’en-tête, le badge de dimensions, les deux icônes et la zone de transport; la capture ne montre pas l’écran de création ni l’Inspecteur.

## Comparaison avec le code courant

- L’écran initial propose **Nouvelle composition vide**, **Importer une vidéo…** et, si une version est sélectionnée, **Créer depuis le rendu sélectionné**. Aucun de ces parcours ne demande un ratio (`app/editing_studio_composition_ui.rs`, état sans composition).
- Une composition vide commence en 1920 × 1080. Une création depuis une version reprend ses dimensions; le premier média vidéo ou image peut aussi remplacer les dimensions par celles de la source (`editing_studio/composition.rs`, `workspace/composition_editor.rs`). Le résultat dépend donc du chemin de création ou du premier média.
- Le badge du lecteur est calculé depuis les dimensions enregistrées. Le lecteur s’adapte à ce ratio; les boutons d’agrandissement et de plein écran ne changent pas le canevas de sortie (`app/editing_studio_composition_ui.rs`).
- Les clips sont rendus en conservant leur image entière. **Échelle** et **Position X/Y** existent dans l’Inspecteur pour un ajustement manuel; aucun mode **Remplir** n’est enregistré par clip (`editing_studio/composition-renderer.js`, `app/editing_studio_rush_ui.rs`).
- `editing-studio timeline create` peut déjà créer une composition avec ou sans source, mais son entrée agent n’accepte pas de ratio ni de cadrage (`agent_cli/editing_studio/timeline.rs`).

## Décision proposée

1. Dans l’écran initial, un groupe **Format de sortie** présente les options **16:9 · Paysage** et **9:16 · Vertical** avant les trois parcours de création. Le choix reste sélectionné jusqu’à la création suivante. Il s’applique aussi à **Importer une vidéo…** et **Créer depuis le rendu sélectionné**.
2. Dans l’aperçu actif, **Format de sortie** permet de passer entre 16:9 et 9:16. Ce réglage change réellement les dimensions du canevas, donc aussi celles du rendu final. Il reste distinct des commandes d’agrandissement/plein écran qui ne changent que la présentation à l’écran.
3. Le menu **Vidéo** du bandeau expose deux modes :
   - **Ajuster** — garde l’image entière; des bandes de fond peuvent rester visibles.
   - **Remplir** — garde les proportions et recadre depuis le centre pour remplir le canevas. Les commandes existantes **Échelle** et **Position X/Y** servent ensuite à déplacer ou resserrer le sujet.
   Avec une vidéo sélectionnée, le choix s’applique à cette occurrence. Sans sélection vidéo, il s’applique à toutes les vidéos de la composition en une seule action annulable. Si une piste vidéo ciblée est verrouillée, le menu est désactivé pour éviter une application partielle.
4. Ne jamais étirer une vidéo pour remplir le cadre. Le choix est enregistré et utilisé par l’aperçu et le rendu. Le mode initial et le mode des compositions anciennes restent **Ajuster**.
5. Le changement de ratio ne touche ni les médias sources, ni la durée, les coupes, l’audio, les pistes ou les images clés. Il forme une seule modification annulable. Une première source ne remplace pas un ratio explicitement choisi.
6. La commande agent `editing-studio timeline create` accepte `aspect_ratio` (`16:9` ou `9:16`) et `fit_mode` (`contain` ou `cover`). `timeline edit` accepte aussi `set_aspect_ratio` et `set_fit_mode`; `timeline insert-media` peut préciser le cadrage de la nouvelle occurrence. Les champs omis conservent le comportement précédent.

## Images de proposition

- [`creation-format.svg`](creation-format.svg) — choix avant la création, dans l’écran vide de Montage vidéo.
- [`preview-format-menu.svg`](preview-format-menu.svg) — menu de changement du canevas dans l’aperçu.
- [`preview-fit-menu.svg`](preview-fit-menu.svg) — menu de cadrage du clip sélectionné.

Ces images sont des maquettes SVG déterministes, composées pour la zone capturée par l’utilisateur. Elles réutilisent les couleurs et proportions de l’interface existante. Elles sont des propositions vérifiables, pas des captures d’une interface déjà implémentée.

## États et couverture à vérifier

- Sans projet actif : garder le message existant et ne pas rendre les choix actifs.
- Nouvelle composition vide : le ratio choisi est appliqué avant sauvegarde.
- Création depuis une version, import depuis un fichier, import de bibliothèque et première vidéo après des clips audio/texte : le ratio explicite n’est pas remplacé par le ratio source.
- Sources paysage, portrait et carrées, y compris une composition contenant des ratios mélangés : **Ajuster** conserve toute l’image; **Remplir** recadre sans la déformer.
- Passer plusieurs fois de 16:9 à 9:16 après avoir monté des clips : lecture, temps, sélection, audio, pistes et clés restent inchangés; Annuler restaure un changement à la fois.
- Compositions enregistrées avant le nouveau schéma : dimensions actuelles conservées et cadrage **Ajuster** par défaut.
- Sans clip vidéo sélectionné, **Vidéo** règle toutes les occurrences vidéo; sans aucune vidéo, le menu est désactivé avec une raison accessible. Au clavier, format et cadrage se choisissent et se ferment avec les mêmes commandes de menu que les autres ComboBox.
- Zone compacte et redimensionnement continu : l’en-tête peut s’enrouler sans cacher le choix du format, le lecteur ou les actions existantes.

## État de validation

L’implémentation ajoute le choix initial et le changement de canevas dans l’aperçu. Le contrôle **Vidéo** applique **Ajuster/Remplir** à l’occurrence sélectionnée ou à toutes les vidéos sans sélection; l’Inspecteur conserve **Échelle** et **Position X/Y** pour le réglage fin. `cargo check` du binaire Desktop, `rustfmt --check` des fichiers Rust concernés, les contrôles de syntaxe JavaScript et `git diff --check` passent. Trois tests Rust ciblés (ripple et migration de schéma) et quatre tests Node ciblés passent. `cargo build` compile le crate mais ne peut pas remplacer l’exécutable verrouillé par Desktop ouvert; aucune capture post-build n’a été faite et les pixels d’aperçu/export restent à qualifier. La capture de l’application fournie par l’utilisateur ne révèle pas l’Inspecteur complet.
