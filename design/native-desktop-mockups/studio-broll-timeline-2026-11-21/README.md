# Habillage B-roll dans la timeline — 21 novembre 2026

## Proposition visuelle pré-code

Cette proposition documente le remplacement de la modale par un mode intégré à la timeline. Son fond reprend une capture réelle de la fenêtre, mais le binaire ouvert a démarré avant les modifications de source du dépôt. Elle reste une référence de conception, pas une capture de l’interface implémentée.

![Proposition provisoire du ruban B-roll et de l’inspecteur](proposal-provisional.png)

![Proposition provisoire sans source sélectionnée](proposal-empty-provisional.png)

La [superposition SVG éditable](proposal-overlay.svg) ajoute le ruban, l’inspecteur et une timeline synthétique zoomée de 20 secondes à la capture live. Les formes et valeurs de cette proposition ne proviennent pas d’un calcul actif de l’application.

L’état vide est composé séparément dans [proposal-empty-overlay.svg](proposal-empty-overlay.svg) : pastille **ATTENTE RUSH**, bouton **+** conservé, action inactive, couverture à zéro et aucun clip fantôme.

## Scénario et hiérarchie

Depuis **Montage vidéo**, l’utilisateur active **B-roll**, garde le lecteur et les pistes visibles, choisit une stratégie et des sources, lit le calage des clips fantômes sur la waveform, puis applique l’ensemble en une opération annulable. **Échap** ferme le mode sans éditer la Composition; **Entrée** applique uniquement un plan valide.

La prochaine action reste dans le ruban sous la barre timeline. Les réglages secondaires occupent l’inspecteur droit. Le plan est projeté en cyan translucide hachuré sur la piste cible; la séparation des clips montre les coupes, et de courts repères relient celles-ci aux pauses de la waveform. La ligne d’outils et le lecteur gardent leur place. Le ruban réduit la hauteur disponible pour les pistes d’environ 40 points.

## Commandes et états proposés

| Zone | Contrôle | Action ou état |
| --- | --- | --- |
| Barre timeline | **B-roll** | Active ou ferme le mode; état sélectionné visible |
| Ruban | 🎙, ⏱, ⇥⇤ | Calage sur les pauses, cadence, plage In/Out; info-bulle au survol et nom accessible |
| Ruban | Tempo | Curseur 0,6–5,0 s, affiché seulement en mode cadence |
| Ruban | Vignettes et **+** | Sélection des sources; ajout de fichiers sans quitter le Studio |
| Ruban | **PRÊT**, **ATTENTE RUSH**, **ANALYSE…** | État de source, d’analyse et de plan |
| Ruban | **Habiller**, **×** | Applique en une transaction ou ferme sans modifier le montage |
| Inspecteur | Remplir / Adapter | `CenterCrop` ou `FitBlurBackdrop` |
| Inspecteur | Boucler / Partielle | Comportement des sources trop courtes |
| Inspecteur | Piste cible | Choix d’une piste vidéo non verrouillée |
| Inspecteur | Couverture | Durée couverte, durée demandée et nombre de plans |

Les noms des rushs restent courts dans les vignettes; les détails, avertissements et erreurs se récupèrent par info-bulle. La couleur n’est pas l’unique indice de sélection : le cadre cyan et le badge d’état restent visibles. La proposition montre l’état prêt avec des clips, une waveform, un projet et des noms de rushs synthétiques sur la timeline; elle ne prétend pas représenter des données de production.

## Tokens et viewport

La proposition reprend les couleurs du thème natif : panneau `#262626`, bordure `#404040`, texte `#E0E5E5`, texte secondaire `#9C9C9C`, accent `#00C1CD`, état prêt `#85DCAA`. Le ruban fait 40 points dans l’image de 1280 × 820 pixels (1 px/point). À 980 × 680, le Studio passe en panneaux compacts : le lecteur reste sélectionné et l’inspecteur est accessible dans son onglet.

## Comparaison code/capture disponible

- La capture live `live-context-pre-edit.png` montre **Montage vidéo**, le bouton timeline **B-roll**, le bouton Médias **Habiller en B-roll**, le lecteur et l’inspecteur de détails. Dimensions : 1280 × 820; `pixels_per_point = 1`; SHA-256 `377c18129d9411d438009c4cd54b43cd264d13f381164cb28a25640616bcab00`.
- Les points d’entrée sont dans [`editing_studio_rush_ui.rs`](../../../native/track-content-desktop/src/app/editing_studio_rush_ui.rs) et [`editing_studio_composition_ui.rs`](../../../native/track-content-desktop/src/app/editing_studio_composition_ui.rs). Le mode intégré est rendu par [`editing_studio_broll_ui.rs`](../../../native/track-content-desktop/src/app/editing_studio_broll_ui.rs); l’ancien module modal a été retiré.
- Le processus Desktop qui garde `target/debug/track-content-desktop.exe` ouvert a démarré le 22 novembre à 01:39; le nouveau module B-roll a été écrit à 04:54. La capture antérieure est donc conservée comme **contexte d’exécution réel**, pas comme preuve visuelle du build source courant.

## Autorités à préserver

Le calcul pur `build_broll_plan`, l’analyse des sources et la préparation restent dans [`broll_assembler.rs`](../../../native/track-content-desktop/src/editing_studio/broll_assembler.rs). L’insertion atomique et son historique restent dans [`composition_editor.rs`](../../../native/track-content-desktop/src/editing_studio/workspace/composition_editor.rs). La seule extension moteur prévue est le repli de détection de pauses vers le premier clip audio d’une piste de narration lorsqu’aucun clip ne porte le type strict `Voiceover`.

## Implémentation et vérification — 22 novembre 2026

- Le mode est intégré au ruban sous la barre timeline et à l’Inspecteur droit. La timeline reste manipulable uniquement pour la navigation; les clips fantômes translucides et hachurés suivent le plan courant sur la piste cible.
- Les états prêts et vides sont fournis par les fixtures de diagnostic `broll-assembly` et `broll-empty` dans `packaging/test-gui-snapshots.mjs`. Le sélecteur de fichiers, la découverte des sources, l’analyse de voix et la préparation d’insertion restent asynchrones.
- L’audit a corrigé la plage suivie par le mode B-roll : sans In/Out explicite, elle ne se recalcule plus à chaque image pendant la lecture; elle suit à nouveau un seek en pause. Les tests ajoutés couvrent ces trois transitions.
- Le fixture de capture crée maintenant une vidéo, une image, une voix et une waveform sous le profil temporaire isolé. Les médias synthétiques ont des chemins et empreintes cohérents; aucune source utilisateur n’est lue.
- Vérifications Rust ciblées : 17 tests B-roll et 2 tests `composition_silence` réussis; `cargo check --locked --offline --jobs 2 --bin track-content-desktop` réussi. Le build `gui-diagnostics` a réussi sous le verrou `cargo-target:native-track-content-desktop` (3 min 37 s, 59 avertissements `dead_code` dans l’arbre partagé).
- Contrôles statiques réussis : `rustfmt --check --edition 2024` sur `app_state.rs` et `editing_studio_broll_ui.rs`, `node --check packaging/test-gui-snapshots.mjs`, `git diff --check`.
- Les quatre captures post-build ont été inspectées visuellement; les manifestes confirment les dimensions et empreintes PNG : [prêt, 1280 × 820](post-audit-proof-2026-11-22-ready-1280x820/editing-studio-montage-video.png), [vide, 1280 × 820](post-audit-proof-2026-11-22-empty-1280x820/editing-studio-montage-video.png), [prêt, 980 × 680](post-audit-proof-2026-11-22-ready-980x680/editing-studio-montage-video.png), [vide, 980 × 680](post-audit-proof-2026-11-22-empty-980x680/editing-studio-montage-video.png). Les quatre manifestes marquent `visualInspectionComplete: true`; `actionParityTested` et `releasePackageTested` restent faux.

![Mode B-roll prêt après build — ruban, inspecteur, fantômes et waveform](post-audit-proof-2026-11-22-ready-1280x820/editing-studio-montage-video.png)

![État vide après build — action inactive, couverture nulle et aucun fantôme](post-audit-proof-2026-11-22-empty-1280x820/editing-studio-montage-video.png)

Limite de preuve : ces captures diagnostiques sont en lecture seule; elles ne simulent ni clic, ni Entrée/Échap, ni transaction/annulation. Le lecteur reste visible, mais son image est noire avec le statut « Préparation… » dans ce framebuffer; le rendu vidéo en lecture réelle n’est donc pas qualifié par ces images. À 980 × 680, la disposition compacte conserve l’onglet **Aperçu** actif et expose **Inspecteur** comme onglet séparé. Aucun projet utilisateur n’a été ouvert ou modifié.

## Entrée B-roll unique — retrait du bouton timeline — 22 novembre 2026

Le bouton **B-roll** de la barre timeline et **Habiller en B-roll** dans **Médias** lançaient le même mode. Pour éviter ce doublon, la commande de timeline est retirée; **Habiller en B-roll** reste le point d’entrée. Le ruban intégré, l’Inspecteur et l’application/annulation transactionnelle ne sont pas modifiés. **Sélection** et Échap ferment toujours le mode.

La capture live pré-changement montre les deux accès en même temps : [PNG](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/5cabaa2731337a4b168ca8530a40b0b1a7799cc163d4c84be90298e4834a222b.png), 1920 × 1028, 1 px/pt, SHA-256 `8f390ccd05a18b13ab03b63dcf4289524899a6fc29591871c8ed56c2a515909c`. La [maquette déterministe post-suppression](button-removal-2026-11-22.png), SHA-256 `887de17419c0e83fe641f60d633a0ad5be0cb6fa9588beae09a426884bad60d8b`, est un rendu composé depuis cette capture; elle illustre le retrait et le déplacement des outils suivants, mais ne prouve pas le résultat d’un build. Son [script de rendu](render-toolbar-button-removal.mjs) prend l’image live et le chemin de sortie en arguments. Le build ouvert reste antérieur à la modification et aucun build ni test n’a été lancé pour cette demande.
