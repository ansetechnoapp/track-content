# Pilote Fable CSS Wave Card — 26 novembre 2026

La proposition de refonte de l’inspecteur complet du playbook, provisoire en attente d’un build correspondant au code source, est documentée dans [inspector-refonte-v1](inspector-refonte-v1/README.md).

La proposition de séparation entre MP4 source, publication d’origine et planche hébergée est documentée dans [la fiche provenance v1](provenance-reference-v1/README.md). Sa maquette est une proposition déterministe fondée sur la capture diagnostique précédente; elle ne prouve pas encore le comportement du nouveau panneau.

## Ce que j’ai compris

La demande porte sur un gabarit qui apprend d’une référence et transforme sa scène en composants que l’agent peut déplacer, modifier et réutiliser. La vidéo source et sa planche sont des références d’analyse; la vidéo ne doit jamais être utilisée comme fond de la reproduction.

La capture vidéo de l’utilisateur confirme le défaut initial : des calques de scène apparaissent comme du texte dans la timeline. Le pilote choisi est le carton CSS `Fable CSS Wave Card 6×6`, repéré à `00:13.400` dans la vidéo d’environ 48 secondes. La fiche Skillry attribue la vidéo à @iamwesleysmits, la classe comme motion graphics et rapporte que le créateur l’a faite en code avec Fable 5.2 dans T3 Code; elle ne fournit pas son prompt exact ([fiche source](https://skillry.dev/ai-videos/fable5-2/iamwesleysmits-599912)).

## État du pilote

- Le manifeste crée trois `GraphicClip` — fond, cadre et grille 6×6 — et quatre `TextClip` éditables — kicker, titre, nom du fichier et extrait de code — chacun sur sa piste dédiée. Aucun clip de la scène ne contient la vidéo originale.
- La timeline du diagnostic affiche `GRAPHiSME` pour le fond, le cadre et la grille, puis `TEXTE` pour chacun des quatre textes. Le kicker et le titre partageaient d’abord une piste; la capture révisée confirme qu’ils ont maintenant chacun la leur. L’inspecteur de la grille est de type **Graphisme** et expose X/Y.
- Le renderer natif, PixiJS et la scène HyperFrames savent rendre les nouveaux clips graphiques. `VectorRig.Grid` accepte maintenant une couleur qui suit l’onde et une couleur de centre; le texte natif se réduit pour tenir dans la largeur de son bloc.
- Le manifeste relie le template au skill `fable-kinetic-tech`, au hash local de la planche et à son URL ImageKit. La fiche du template affiche le skill, le pêle-mêle, la vignette et les actions **Ouvrir** / **Copier**.
- Côté agent, `editing-studio template show <id>` renvoie `linked_skill.markdown`, ses règles, le hash du pêle-mêle, son chemin local et ses URL. `template apply` n’injecte pas le skill automatiquement; le skill mis à jour demande à l’agent d’appeler `show` et d’inspecter les références avant chaque application.
- L’usine `tools/template-factory.mjs` écrit maintenant une fiche de provenance versionnée avec l’empreinte SHA-256 du MP4 et son poids, puis la relie au manifeste. Les métadonnées créateur, plateforme et pages source sont facultatives; les droits démarrent à `unverified`. Les manifests ne sont plus écrasés quand le même slug est réutilisé.
- L’option agent `Stockage en ligne du pêle-mêle` est reliée à `--sync-cdn`. Elle envoie seulement le WebP; elle ne téléverse pas la vidéo. Le pool configure actuellement ImageKit, Publitio et Cloudinary; le registre contient une seule planche distante sur ImageKit.
- La factory produit désormais un clip `graphic` pour son fond vectoriel et des clips `text` pour les libellés. Elle ne génère pas encore une reconstitution fidèle du contenu animé : elle extrait des repères, une palette et une grille d’images, puis produit un gabarit procédural à affiner.

## Preuves visuelles

Les deux PNG sont des captures de l’application native diagnostique construite depuis le code actuel. Le projet et ses médias sont une fixture synthétique et isolée; l’application que l’utilisateur avait déjà ouverte n’a pas été arrêtée ni remplacée.

- [Timeline et lecteur avec la grille sélectionnée](captures/graphic-reviewed/editing-studio-montage-video.png) — capture 1920 × 1080, SHA-256 `1a89c67185d16f59847103f8caee94cdfd0e96e37289e1b0c5a6d2fad58133f8`.
- [Fiche du template, skill et stockage](captures/template-reviewed/editing-studio-montage-video.png) — capture 1920 × 1080, SHA-256 `7a20a1c2042bc72418e22f23b154768ca56c6898c8794c785709978b76598558`.
- Les deux vues proviennent du même exécutable diagnostique, SHA-256 `db8568d3a54e95a289b0cf94fe292eeb387d67849944b3fd0482c84860d6b5fb`, avec `gui-diagnostics`.

La capture du lecteur confirme qu’à `00:01.500` les quatre clips texte sont séparés, que le titre et la ligne de code restent dans la carte et que la grille a plusieurs tons. La capture de la fiche montre le pêle-mêle, la vignette au timecode `00:13.400`, le skill lié et le host `ik.imagekit.io`. Le harnais signale que la fixture n’a pas été modifiée (`fixtureRevisionUnchanged: true`). Ces images prouvent l’interface et un seul instant; elles ne valident pas une lecture continue de quatre secondes ni le rendu exporté.

## Stockage

La planche WebP content-addressed fait **65 406 octets**. Elle existe localement sous son SHA-256 et son manifeste contient ce lien en ligne : [ouvrir la planche ImageKit](https://ik.imagekit.io/lzhljqklj/track-content-boards/cb07446740393b664bf51b784c162601780094640506fc6c4128f5a8dacb2337.webp). Le registre indique un upload ImageKit, zéro upload Publitio et zéro upload Cloudinary. Les trois fournisseurs sont configurés, mais le même fichier n’est pas dupliqué sur les trois. Le MP4 source n’est pas téléversé par ce pilote.

Le 26 novembre, une récupération HTTP de l’URL ordinaire a renvoyé un JPEG optimisé de 198 012 octets, différent du WebP local. Avec [`?tr=orig-true`](https://ik.imagekit.io/lzhljqklj/track-content-boards/cb07446740393b664bf51b784c162601780094640506fc6c4128f5a8dacb2337.webp?tr=orig-true), ImageKit a renvoyé un WebP de 65 406 octets dont le SHA-256 est exactement `cb07446740393b664bf51b784c162601780094640506fc6c4128f5a8dacb2337`. Cette vérification ne téléverse rien. Le comportement d’optimisation et l’option de récupération de l’original sont décrits par [ImageKit](https://imagekit.io/docs/core-delivery-features).

## Écarts à résoudre avant de dupliquer le modèle

- Le rendu est composé séparément, mais il ne correspond pas encore exactement à la référence : la fonte native est plus large que le titrage condensé observé; la vague change la couleur et l’échelle des cases mais ne les incline pas comme dans la vidéo. Le contrôle visuel actuel porte sur un seul instant.
- Le prochain contrôle doit observer les poses d’entrée, milieu et sortie pendant les quatre secondes, comparer l’animation à la source au même timecode, puis ajuster typographie, occupation de la fenêtre, formes centrales et mouvement. Réaliser cette validation sur la sortie rendue aussi bien que sur l’aperçu.
- Ce pilote n’ajoute pas encore des types natifs pour HTML/CSS/JavaScript/GSAP, Three.js, GIF, A-roll ou B-roll. Il établit la séparation de types graphique/texte et le lien skill/planche; les autres types devront avoir leur propre modèle de clip, inspecteur, aperçu et contrat de rendu avant d’être déclarés disponibles.
- Le Studio actuellement ouvert tourne toujours sur son ancien exécutable. Le nouvel exécutable est disponible séparément sous `native/track-content-desktop/target/debug/track-content-desktop-agent-update.exe`; son remplacement en fenêtre réelle reste une étape distincte.
- Le build diagnostique après ajout du panneau source n’aboutit pas : il signale 20 erreurs dans d’autres modules du worktree (déclaration `new_skill_id` en double, exports et champs audio privés, chemin `egui` non résolu, deux fonctions vidéo absentes, cinq déréférencements `i64` invalides et deux conflits d’emprunt dans le contrôle TTS). Aucun de ces diagnostics ne cite les modules provenance; une capture post-build de cette dernière modification UI reste impossible sans build réussi.

## Contrôles

Sur le build pilote antérieur à l’ajout du panneau provenance, `cargo check --locked --features gui-diagnostics` et `cargo build --locked --bin track-content-desktop-agent-update --features gui-diagnostics` ont réussi. `node --check` passe pour `composition-renderer.js` et `studio-hyperframes-scene.mjs`; le manifeste parse en JSON. Aucun test automatisé n’a été exécuté. Voir l’audit de continuation ci-dessous pour l’état du nouveau code.

### Continuation provenance + factory

Le contrat source accepte maintenant les métadonnées manquantes, enregistre l’empreinte et le poids du fichier étudié, et garde un même identifiant sous des versions immuables. La factory réutilise une fiche identique, crée une nouvelle version si ses métadonnées changent, et attribue une version supérieure au manifeste plutôt que d’écraser l’ancien fichier. L’index FTS5 demeure une commande explicite après fabrication : `editing-studio template index`.

Le pool vérifié le 26 novembre 2026 déclare les trois fournisseurs configurés. Son registre ne contient qu’un upload ImageKit de 65 406 octets; Publitio et Cloudinary sont à zéro. Cette vérification de statut n’a effectué aucun upload. Le MP4 source de ce pilote reste sur `media.skillry.dev` et l’URL ImageKit désigne uniquement le WebP.

`node --check` passe sur `template-reference-store.mjs`, `template-factory.mjs` et `agent-script-registry.mjs`; `rustfmt --edition 2024 --check` passe sur les deux modules Rust changés; le JSON des schémas et de la fiche pilote parse; `git diff --check` passe. Après que `agent_browser_control.rs` est apparu dans le worktree, le build a atteint la compilation mais échoue sur 20 erreurs dans d’autres modules : doublon `new_skill_id`; trois réexports et deux appels privés du panneau Audio; `egui` non résolu; quatre accès à des champs privés audio; deux fonctions de contexte vidéo absentes; cinq déréférencements invalides de valeurs `i64`; deux conflits d’emprunt dans `agent_audio_tts.rs`. L’absence de diagnostic sur les modules provenance ne remplace pas une compilation réussie. Le code source du panneau et son rendu dans le nouveau binaire restent à vérifier.

### Reprise de la factory

Le téléchargement utilise maintenant un pont entre le flux Web renvoyé par `fetch` et les flux Node, et supprime le fichier temporaire même si le téléchargement échoue. La variable de version du manifeste peut être incrémentée lors d’une collision. Les cinq tests existants `tests/template-factory-and-pool.test.mjs` passent; ils ne couvrent pas une ingestion vidéo complète. Une nouvelle vérification Cargo a attendu le verrou du répertoire de build, occupé par une autre compilation Desktop, puis a été interrompue sans arrêter ce processus. L’état de compilation actuel reste donc à établir.


## Inspecteur playbook — build source-parité et maquettes — 26 novembre 2026

Le build diagnostique a finalement réussi après l’observation historique d’échec consignée plus haut. Le bundle `ef40971011940174c1999c2f9f1a6e7b1f088bb9cb5e44d2fe25a57b1d76dab9` contient l’exécutable SHA-256 `87a6ebaf24f96e7cb0842a4d7c24d8e835a09736953b35e9165d132fe06a4368` et le feature `gui-diagnostics`. La fixture `playbook` sélectionne désormais explicitement le manifeste Fable complet. La capture diagnostique synthétique 1920 × 1028 et son reçu sont dans `captures/template-playbook-diagnostic-baseline.png` et `captures/template-playbook-diagnostic-baseline-manifest.json`; `fixtureRevisionUnchanged` est vrai. Trois avertissements morts-code préexistants, aucune erreur.

Les deux compositions de l’inspecteur, sur ce framebuffer de référence, sont dans [`inspector-refonte-v1`](inspector-refonte-v1/README.md). Elles restent des propositions à confronter au rendu post-implémentation. La fenêtre Desktop déjà ouverte n’a pas été remplacée.


La refonte de l’inspecteur du playbook est implémentée et capturée après build; voir [`inspector-refonte-v1`](inspector-refonte-v1/README.md) et la [capture post-implémentation](captures/template-playbook-inspector-post-implementation.png).
