# Atelier Texte & audio — implémentation et revue — 27 octobre 2026

## Objectif

Ajouter une vue **Texte & audio** après **Timeline** pour qu’un agent puisse relier le sens du script aux textes visibles, au mouvement, à la voix et aux effets sonores. L’agent garde une trace de son intention et de sa revue. Un passage peut rester immobile ou silencieux; l’atelier met en avant une intention par beat, pas une obligation de faire bouger tous les éléments.

## Preuves avant conception

- [Capture native live de Montage vidéo](baseline/desktop-live-1920x1032.png) : framebuffer egui de la session Desktop ouverte, 1920 × 1032 points, pixels par point 1. L’exécutable actif est celui du bundle `b4b22d391e8fbbcb551e71bc0f3af6c09b69057e3d67b00a9004c02b231a2c99`, SHA-256 `7fd4f3ca0b93aa50a00af5d8bdb0eed937eab4aff625ccca0bf5b23e2e5d39a1`. La vue active est **Montage vidéo**; les onglets **Frame sélectionnée** et **Timeline** sont visibles. Le dock Navigateur ouvert à droite réduit l’espace du Studio à 1116 points. L’avertissement Outils web est un état live de cette session, pas un état de la nouvelle vue.
- [Capture utilisateur fournie](baseline/user-reference-1920x1032.png) : montre le montage avec son lecteur centré et son dock fermé; identité du build inconnue. Elle complète le contexte visuel, mais ne prouve pas le rendu du binaire live.
- À la date de cette baseline, le code confirmait le titre et les actions de Montage vidéo, ses vues conditionnelles, les pistes texte/audio et le lecteur WebView2 séparé. La capture live n’affiche pas **Lecteur vidéo** parce qu’aucun rendu n’était associé à cette session. Le framebuffer natif ne contient pas les pixels des vues enfants CEF/WebView2, ce qui explique l’aperçu noir de la capture.

## Maquettes

Les images sont des propositions statiques déterministes. Les phrases et le découpage en trois passages sont des exemples synthétiques, marqués dans chaque vue.

- [Grand écran — passage sélectionné](proposal/wide-1920x1032.png) : script, grand aperçu, inspecteur à quatre sections et pistes synchronisées voix, sous-titres, texte/mots, musique et effets.
- [Espace compact — inspecteur ouvert](proposal/compact-980x680.png) : boutons **Script** et **Inspecteur** gardent l’accès aux deux panneaux; un seul est affiché à la fois.
- [Aucune composition](proposal/empty-1280x820.png) : explication et commandes déjà présentes dans le sélecteur de composition.

## Décisions de conception

- La sélection de passage, groupe ou mot rejoint le même curseur partagé du Studio. L’aperçu et les pistes se déplacent ensemble.
- L’inspecteur sépare **Compréhension**, **Texte & mouvement**, **Son** et **Revue**. Les états de revue sont **À préparer**, **En travail**, **À revoir**, **Revu**; l’agent ne clôt jamais seul la revue.
- En grand format, la composition domine; le script et les réglages restent immédiatement visibles. Sous 1180 points de contenu, le panneau Script ou Inspecteur s’ouvre seul. Ce seuil est une proposition de départ, à vérifier dans la fenêtre et à chaque DPI utile.
- Une recette décrit une action et ses états plutôt qu’un style obligatoire : fondu pour une ellipse, glissement pour guider le regard, apparition par groupes pour révéler une idée, mot à mot pour un passage court, accent pour un seul mot, cadre pour révéler une information. Les recettes sont un point de départ modifiable.
- Le contenu utile se stabilise avant la phase de lecture. Le stagger suit l’ordre de lecture; les mots restent stables pendant leur maintien. Les accents sonores se calent sur un repère réellement entendu; la musique baisse sous la voix puis reprend progressivement.
- Les nouvelles formes doivent s’ajouter au contrat de composition PixiJS/WebGL 2/WebCodecs et s’évaluer depuis un temps explicite pour produire le même aperçu et la même image à l’export.

## Implémentation et vérification

- La vue est ajoutée après **Timeline**, sans modifier le libellé **Montage vidéo**. Elle partage la composition active et son curseur, présente les passages et mots sélectionnables, quatre sections d’inspecteur, l’aperçu et une partition temporelle redimensionnable. En largeur compacte, les panneaux Script et Inspecteur s’ouvrent séparément. La vue sans composition réutilise les actions de création et d’import existantes.
- Le document composition v4 porte le script, les passages, mots/groupes, traitements texte, décorations, animations, ancrages audio et revues. Les versions antérieures migrent vers les valeurs par défaut. Les mutations UI/CLI sont validées comme lot et sauvegardées avec le contrôle de révision de composition. L’annulation et le rétablissement utilisent l’historique existant.
- L’atelier propose six recettes modifiables; les clés bloc/groupe/mot restent éditables. Les cadres, soulignements et flèches s’appuient sur les dimensions de texte rendues. Les effets suivent un passage, un mot ou un temps avec décalage; le calcul de lecture/export applique les enveloppes, fondus et ducking.
- La commande `editing-studio text-audio capabilities` publie le catalogue versionné, ses opérations, limites, recettes et exemples. `show`, `edit`, `check` et `review` utilisent les IDs et révisions explicites; `edit` sauvegarde un lot atomique. `preview` cible la surface CEF **Outils web**, encode PixiJS/WebGL 2 avec WebCodecs VP8 dans IVF, puis utilise le FFmpeg livré pour produire la vidéo H.264 et l’audio AAC. Les sorties restent dans `previews/<run-id>` sans publication dans la bibliothèque **Rendus**. Le lecteur WebView2 du Studio reste réservé à la lecture.
- L’audit complémentaire rend les dépendances temporelles visibles : une coupe, un déplacement, un trim ou une suppression d’un clip lié marque son passage « À revoir », conserve les IDs touchés et garde l’avertissement jusqu’à une revue explicite. `show` page aussi le script par points de code Unicode (12 000 par défaut, 50 000 maximum). `check` et l’inspecteur réutilisent le même diagnostic de débordement/collision statique, marqué comme estimation; il ne remplace pas la mesure PixiJS ni la revue des frames.
- Build standard final après correction : `cargo build --locked --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --bin track-content-desktop-agent-update` réussit; le binaire normal a le SHA-256 `D83144258222FD8041E8D9A95FE37FB6341B6011D016061745319056C37312CD`. Le paquet de capture `gui-diagnostics` porte le bundle `aa6d47c446f15477e258c0a097ec0017f39c80089a15c71465e8fa18886233c4` et le SHA-256 `cb2d2f333296d2b25b644532abf6de7a3c0bf78a1be1e9d074dca4b758c8b30e`; il n’a pas été activé. Les tests Rust avec diagnostics passent **542/545** (3 ignorés) et Node **25/25**. `node --check` et `rustfmt --check` ciblés passent. Le whitespace check ciblé passe; le contrôle global voit du whitespace final dans des fichiers staged sans rapport (`drag-state.svg`, `proposal.svg`, `Prompts.md`), laissés intacts. Le build émet des avertissements Rust dans des modules sans rapport.
- Preuve visuelle finale du binaire de diagnostic : [vue large 1280 × 820](post-build/audit-2026-10-27/ui-workbench-wide-1280x820-final.png) et [vue compacte 980 × 680](post-build/audit-2026-10-27/ui-workbench-compact-980x680-final.png). Les deux sont des captures egui natives du paquet hashé ci-dessus avec une composition synthétique en profil TEMP. La large montre les quatre sections d’inspecteur et les sept pistes. En compact, Inspecteur est ouvert, Script reste un bouton accessible et les sept pistes restent visibles; l’inspecteur défile pour ses sections inférieures. Le framebuffer n’inclut pas les pixels WebView2/CEF, donc l’aperçu noir n’est pas une preuve du rendu vidéo.

## Contrôle de fidélité et limites

Le shell, les onglets et contrôles globaux, ainsi que la vue vide de composition restent documentés par les maquettes; la vue Texte & audio décrite ici est maintenant implémentée. La création vide réutilise les libellés **＋ Nouvelle composition vide** et **＋ Importer une vidéo…** vérifiés dans le code.

La capture post-build finale a été faite dans une fixture synthétique `gui-fixture` avec profil Desktop isolé sous TEMP; elle n’utilise pas les données ni le framebuffer de la fenêtre utilisateur. L’atelier utilise le schéma composition v4, et le contrôle CLI en lecture seule a confirmé la composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, révision 54, propre, sans passage ni effet sonore d’atelier et sans mutation appliquée. À la clôture, aucune session Desktop active n’était signalée; le paquet de diagnostic n’a pas été activé.

Un preview CEF préalable a terminé sur le projet et la composition utilisateur à la révision 54 : 180 images sur 6 s, taille 576 × 1024, avec trois images ciblées. Il a exercé CEF Outils web, PixiJS/WebGL 2/WebCodecs VP8 et FFmpeg H.264/AAC; le reçu et les PNG sont dans le [rapport précédent](post-build/audit-2026-10-27/README.md). Ce preview précède le binaire final et la composition n’a aucun mot minuté ni effet distinct : il valide la chaîne de rendu, pas les corrections de ponctuation ou d’origine d’animation.

Le preview CEF préalable a attendu puis obtenu le bail `heavy-render` du scheduler partagé avant de terminer. Sa mesure audio porte sur la plage encodée : `-70 LUFS`, LRA `0`, sans true peak exploitable; elle ne vaut pas mesure globale ni validation artistique. Les opérations de groupes, cadres ancrés et effets synchronisés sont couvertes séparément par les tests, mais le scénario combiné n’a pas été exercé ensemble sur une composition isolée.
