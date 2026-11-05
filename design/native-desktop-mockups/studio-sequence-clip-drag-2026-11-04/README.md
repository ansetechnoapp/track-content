# Déplacement des plans de « Séquences » — 4 novembre 2026

## Scénario et décision

Depuis **Studio de montage → Montage vidéo**, l’utilisateur prend un plan dans **Séquences** ou directement sur la timeline, puis le dépose sur une autre piste ou à la position voulue. Il déplace l’occurrence existante : aucun doublon n’est créé.

Le glissement vertical choisit une piste existante et le glissement horizontal choisit une place dans l’ordre narratif ou une nouvelle position de séquence. La séquence reste contiguë. Déposer au-dessus d’un autre membre change l’ordre; si le rang reste le même, la séquence entière se déplace sous le pointeur, y compris lorsqu’elle ne contient qu’un clip. Déposer au-delà du bloc déplace également la séquence comme un tout. Les positions suivent la grille d’images et l’aimantation active. Les clips explicitement liés suivent leur plan et gardent leur piste; les clips libres restent en place. Les clips non séquencés conservent leur déplacement libre actuel.

Une source en lecture seule, une piste source/cible verrouillée, une collision ou une position hors limites annule l’opération entière et donne une erreur lisible. Une piste cible verrouillée conserve l’aperçu rouge afin que le refus reste explicite. Un dépôt hors de la timeline ne change rien. Le rognage par les bords reste distinct du déplacement par le centre. Les flèches ↑/↓ restent disponibles dans la liste comme commande précise et alternative au pointeur.

Cette décision utilisateur remplace la restriction du 30 octobre qui interdisait le changement de piste des membres narratifs dans **Timeline** et réservait leur réordonnancement aux flèches dans **Montage vidéo**. La composition canonique, les identifiants des clips et les séquences existantes restent les mêmes.

## Contrat d’interaction

- La rangée de plan dans **Séquences** a une zone de glissement; les flèches gardent leurs clics indépendants.
- Pendant un glissement, la piste cible est mise en évidence et une prévisualisation temporaire montre l’occurrence déplacée; une collision, une limite invalide ou une piste verrouillée est signalée en rouge.
- Le curseur relâché détermine le rang narratif; le rang résultant recale les clips de la séquence sans déplacer les clips libres.
- Le clip sélectionné dans la timeline peut être glissé de la même façon : centre pour déplacer, bords pour rogner.
- Le dépôt sur une autre piste affecte le clip pris. Les groupes liés gardent leurs pistes et suivent leurs décalages temporels.
- Les changements de séquence se valident sur une copie complète avant publication. Ils utilisent l’historique, l’annulation et la sauvegarde déjà possédés par l’éditeur.
- `Échap`, un dépôt en dehors des lignes de piste, un identifiant devenu invalide et une piste verrouillée ne publient aucune modification.
- Les médias de **Médias** gardent leur propre payload et continuent de créer un nouveau clip; un plan de **Séquences** déplace une occurrence existante.

## Baseline et limites des preuves

`baseline-user-capture.png` est l’image jointe par l’utilisateur le 4 novembre 2026. Elle montre **Montage vidéo**, l’onglet **Séquences**, le premier plan sélectionné et son occurrence dans **Piste 1**; l’encadré et la flèche orange font partie de l’annotation utilisateur. Le build n’est pas identifié.

Une lecture non mutante de `agent-control status` a d’abord retrouvé le même projet et la vue Montage vidéo. Le reçu de capture demandé ensuite a changé de projet, de vue et de dimensions avant sa fin; il n’est donc pas utilisé comme preuve visuelle de ce brief. Le code courant confirme les libellés et les contrôles de la capture, mais le build exact correspondant n’est pas établi. La proposition reste une maquette d’interaction fondée sur la capture fournie et le code inspecté; elle ne prouve pas le comportement de la fenêtre.

La capture ci-dessous montre le glissement du premier plan vers **Piste 2**. Le cadre translucide est une prévisualisation proposée, pas un contrôle déjà livré.

![Proposition de glissement du premier plan vers Piste 2](proposition-deplacement-piste.png)

## Critères de revue

- La destination se comprend sans confondre déplacement et duplication.
- Le plan réordonné reste contigu avec sa séquence; l’effet sur les clips liés et libres est visible dans les données après dépôt.
- Les pistes verrouillées, collisions et bornes de durée refusent l’édition sans état partiel.
- Le même comportement fonctionne depuis la liste et depuis la timeline, en Montage vidéo comme en Timeline.
- Les flèches, le rognage, l’insertion d’un asset, l’annulation et les dépôts hors cible restent distincts.

## Capture diagnostique post-build

Le bundle diagnostique `e79342ed85a1d86628bddd92149b7d07147aef60ea1c382ade3650ae045b0d0f` (SHA-256 exécutable `871a3d70876b65a43f86108b27820fd3d5f2ea65f411961a8787cbd99b934b0d`) a été capturé à 1920 × 1028 avec une composition synthétique et une séquence de deux éléments. La capture a été inspectée : le panneau **Séquences** et la timeline multipiste sont dessinés dans la build. Le manifeste confirme que la révision de la fixture est restée inchangée. Cette image vérifie l’interface au repos; elle ne simule pas un déplacement réel et ne qualifie pas WebView2/CEF.

![Capture diagnostique post-build de Montage vidéo](post-build-e79342ed/editing-studio-montage-video.png)

[Manifeste de la capture](post-build-e79342ed/snapshots.json)

## Portage au code — 4 novembre 2026

Le modèle expose maintenant un déplacement atomique qui combine piste, ordre et position temporelle. Les membres réordonnés restent contigus; si le rang reste le même, la séquence entière est translatée jusqu’à l’heure visée. L’interface affiche une cible et un fantôme pour les glissements depuis la liste et la timeline; le fantôme rouge indique un dépôt invalide. Les pistes source verrouillées et les compositions en lecture seule ne démarrent pas de glissement; les pistes cibles verrouillées, les collisions et les bornes restent validées avant publication. `Échap` annule également le déplacement commencé directement dans la timeline.

Les changements sont dans `native/track-content-desktop/src/app/editing_studio_composition_ui.rs`, `src/editing_studio/timeline_edit.rs` et `src/editing_studio/workspace/composition_editor.rs`. La première build diagnostique compilait la version décrite ci-dessus; son identifiant et son empreinte figurent dans le manifeste de capture. La compilation signalait trois avertissements `dead_code` dans des fonctions sans rapport avec le déplacement. Le bundle n’a pas été activé et aucun geste GUI réel n’a été testé.

L’image reste une proposition déterministe superposée à la capture utilisateur. Aucun geste GUI réel ni reflow du contenu du projet n’est présenté comme observé.

## Audit et corrections de suivi — 4 novembre 2026

L’audit a trouvé deux refus peu explicites ou trop larges. La piste cible verrouillée coupait l’aperçu; les deux chemins de prévisualisation gardent maintenant le fantôme et la validation du modèle le marque invalide en rouge. Cette correction d’interface compile dans le bundle diagnostique `203d950355ed61becb7af6ad5c26e5a7f9c4f626dfcba7361c48606665ca25ff` (SHA-256 exécutable `4d89025ac7610c22004a0465ffe48610afbaf33a8c9ab245681b77db29171b59`), disponible dans `native/track-content-desktop/target/agent-updates/`.

Le reflow bloquait aussi une réorganisation lorsque la piste verrouillée d’un membre narratif ou d’un clip lié ne devait pas changer. Le garde vérifie maintenant le déplacement effectif de chaque clip avant de refuser. Un test ciblé couvre les clips verrouillés laissés en place, ainsi que les déplacements temporels qui devraient les changer et doivent échouer atomiquement.

`cargo fmt --check` et `git diff --check` passent. Le premier essai du test ciblé a révélé qu’un ancien garde inconditionnel restait présent dans la branche des clips liés; il a été retiré. Le nouvel essai n’a pas atteint les tests : la compilation s’arrête sur une erreur de syntaxe dans le fichier non suivi et hors périmètre `native/track-content-desktop/src/editing_studio/speech_classification.rs:243` (`if (playback_rate != 1.0 {`). Ce fichier n’a pas été modifié. La correction du reflow et son test restent donc à recompiler après réparation de ce blocage; le geste souris réel n’a pas été exécuté.
