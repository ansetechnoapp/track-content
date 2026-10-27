# Spécification — timeline CapCut dans le Studio

## Décision utilisateur du 26 octobre 2026 — pistes mixtes

Cette décision remplace toute représentation d’une piste réservée à la vidéo, au texte ou à un type audio. Une piste est une rangée générique nommée **Piste 1**, **Piste 2**, etc. Elle accepte les clips disponibles quel que soit leur type : vidéo, image fixe, texte, voix off, musique ou effet sonore. Le badge et la couleur de chaque clip identifient son type; le nom de la piste reste neutre.

La [proposition corrigée](proposal-mixed-tracks.png) illustre trois pistes mélangées. **+ Piste** ajoute une rangée générique. Cliquer dans la zone d’une piste la rend active; les actions d’ajout dans **+** créent le clip sélectionné à la tête de lecture sur cette piste. Le glisser horizontal déplace le clip; le glisser vertical le transfère vers la piste sous le pointeur; les bords continuent de rogner la durée. Les opérations de coupe, suppression simple, suppression avec raccord, annulation et rétablissement conservent l’appartenance de piste.

Les compositions existantes sont migrées vers des rangées génériques afin de préserver leur séparation visuelle, puis chaque clip peut être déplacé vers n’importe quelle piste. Une piste ne porte aucune restriction par type. Les photos restent des clips visuels de durée réglable; le lecteur et le rendu les affichent comme des images fixes.

Le fond de la proposition vient d’une capture native antérieure et le lecteur WebView2 reste hors framebuffer. Les exemples de noms, clips mixtes et vignettes d’image sont synthétiques; cette maquette établit l’intention demandée, pas la validation d’une build.

## Demande et périmètre

Reprendre l’apparence de la timeline montrée dans la capture CapCut : surface anthracite plate, barre compacte d’icônes, règle temporelle, curseur de lecture blanc, en-têtes de piste et clips turquoise avec vignettes. Le changement porte sur la timeline native de l’écran **Studio de montage → Timeline**.

La capture de référence est recadrée dans [`reference/capcut-timeline.png`](reference/capcut-timeline.png). Le cadre de l’application et le lecteur restent ceux de Track Content, tels qu’ils apparaissent dans [`baseline/native-1920x1032.png`](baseline/native-1920x1032.png). La proposition complète est [`proposal.png`](proposal.png), produite de façon déterministe par [`render-proposal.mjs`](render-proposal.mjs) avant toute modification de l’interface.

## Comparaison à l’implémentation observée

La capture native du 26 octobre provient de la fenêtre active du Studio, du projet **Expérience avec une bouteille Mirinda**, de la composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, avec le dock Flow visible. Le lecteur WebView2 a été capturé séparément dans `baseline/player-frame-current.png`, car ses pixels n’entrent pas dans le framebuffer egui.

Dans le code avant changement, `editing_studio_composition_ui.rs::draw_timeline_panel` dessinait une carte arrondie vert-noir, deux rangées de commandes textuelles, des lignes V1/T1/A1, des clips rectangulaires sans vignettes, le curseur vert, un navigateur horizontal et deux aides textuelles. `editing_studio_rush_ui.rs::toolbar` portait annuler, rétablir, couper, supprimer et supprimer avec raccord. Le modèle du montage stocke des clips vidéo, texte et audio, mais pas de pistes vidéo multiples ni d’état de verrouillage, visibilité ou sourdine par piste.

## Composition proposée

- Barre horizontale compacte inspirée des icônes visibles dans la capture : ajouter, sélection, annuler/rétablir, couper, supprimer, pas image, zoom et ajustement.
- Les actions d’ajout vidéo, texte et audio sont regroupées sous le bouton « + » de la timeline; sauvegarde et rendu restent dans l’en-tête du Studio. À la suite de la demande du 26 octobre, la même disposition est utilisée aussi dans **Montage vidéo** quand un montage est actif. Les commandes de la barre de timeline sont reliées à leurs comportements; le micro, l’aimantation et la liaison disposent maintenant d’un état et d’une action métier. Les commandes de verrouillage, visibilité et sourdine des pistes restent visuelles, sans état métier.
- Règle sombre avec repères discrets, libellés temporels et curseur blanc à tête carrée.
- En-têtes étroits avec icône de type de piste, puis verrou, œil, haut-parleur et menu visuellement alignés comme dans la référence.
- Clips à bord droit et étiquette turquoise, avec images du média vidéo chargé et bande audio discrète. Les pistes sont génériques et peuvent contenir vidéo, image fixe, texte ou audio; badge et couleur distinguent chaque clip. **+ Piste** ajoute une rangée et le glissement vertical réaffecte un clip. Les imports image, vidéo et audio ciblent la piste active.
- Le défilement horizontal reste accessible dans la barre inférieure; zoom et position visibles ne changent pas les données du montage.

## Limites fonctionnelles

Les clips conservent leur `track_id` dans le schéma version 3; les compositions plus anciennes sont migrées vers des pistes génériques séparées. Les images fixes sont des assets avec une durée de clip réglable. Chaque piste accepte les types vidéo, image, texte et audio; les vidéos de pistes différentes peuvent se chevaucher et sont composées dans l’ordre des pistes, alors que deux vidéos d’une même piste restent séparées dans le temps. L’aperçu et l’export utilisent le même moteur PixiJS pour cette composition. Les contrôles de verrouillage, visibilité et sourdine n’ont pas de logique métier. Une vignette fixe est extraite au point d’entrée source de chaque clip vidéo; elle ne simule pas une pellicule animée de plusieurs images. L’enregistrement de voix off nécessite FFmpeg avec l’entrée DirectShow et un périphérique de capture identifié comme microphone; sans périphérique correspondant, le Studio affiche une erreur au clic.

## Vérification visuelle

La capture native de validation est enregistrée dans [`post-build/native-1920x1032-final-7f726d41.png`](post-build/native-1920x1032-final-7f726d41.png). Elle provient de la session `1d808c0e-40ed-409e-b7b9-1c3a0f9be956`, au viewport 1920 × 1032, avec le projet `projet-777d310e-93ff-4e7c-b546-838c5ce79553`, la composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, la révision 25 et `dirty=false`. La revue indépendante a confirmé le signe **+** corrigé, la cohérence des rangées réelles et l’absence de clipping notable.

Le bundle de validation capturé est `7f726d410e2e19c2223bea6263c5392a12062ea3522756f5443e3423650331a6`. Le bundle `4806c0648b09fb0725df979764a3277d5cc72f481cf9e1ca8cce617d652aa958`, généré depuis les mêmes sources Rust sans modification entre les deux builds, a ensuite été activé dans le raccourci Windows. Les deux bundles, leurs empreintes et le reçu d’activation sont consignés dans le [README](README.md). `cargo check --locked --offline --jobs 1 --bin track-content-desktop`, `Build-AgentUpdate.mjs --diagnostics` et `Build-AgentUpdate.mjs --diagnostics --activate` ont réussi. À cette étape antérieure, aucun test n’avait été ajouté ni lancé. Les captures egui ne contiennent pas les pixels WebView2. Le runtime CEF a atteint `running` avec identité vérifiée, mais la capture CDP du lecteur a dépassé son délai de 15 s; ses pixels restent non vérifiés.

Aucune donnée métier ni aucun brouillon CapCut n’a été modifié. Les contraintes du modèle et les commandes de piste non prises en charge sont décrites dans « Limites fonctionnelles » ci-dessus.

## Suivi de position du menu « + » — 26 octobre 2026

Le menu d’ajout existant est maintenant partagé entre les vues **Timeline** et **Montage vidéo** : il apparaît au début de la barre de timeline dans les deux vues quand celle-ci est visible. Dans l’état vide et l’aperçu agrandi, le même menu reste dans l’en-tête pour conserver l’accès à l’import; **Texte** y est désactivé sans montage actif. `rustfmt --check` et `cargo check` ont réussi, mais le bundle n’a pas été construit : les 9 245 Mio disponibles ne suffisaient pas au seuil scheduler de 11 264 Mio. La capture du build antérieur ci-dessus ne vérifie donc pas le suivi.

## Barre d’outils de timeline — qualification du 27 octobre 2026

Les 16 commandes visibles dans le cadre rouge sont raccordées au modèle : sélection (annulation d’une liaison en attente), annuler/rétablir, couper, supprimer avec ou sans raccord, pas d’image et position numérique, microphone, aimantation, liaison, zoom −/curseur/+ et Ajuster. La maquette, l’inventaire précis et la matrice de tests sont dans la [fiche de qualification de la barre](toolbar-functional-controls-spec.md).

Le harnais compilé avec ces changements a exécuté **520 tests réussis, 0 échec, 3 ignorés**; le test synthétique FFmpeg ignoré par défaut a réussi séparément (**1/1**) et le nouveau test du zoom/curseur/Ajuster a réussi (**1/1**). `cargo check --locked --offline --jobs 1 --bin track-content-desktop` a réussi avec 53 avertissements. Le `cargo build` final n’a pas pu remplacer l’exécutable ouvert (`Access is denied`); l’agent Desktop signalait encore le projet Mirinda sur la vue **Texte et audio**, montage enregistré et sans worker. Aucun clic n’a été envoyé à cette fenêtre et aucun microphone physique n’a été testé. `git diff --check` passe; le `rustfmt --edition 2024 --check` du fichier de barre signale uniquement deux lignes déjà non formatées dans l’ajout du bouton de piste concurrent, laissées intactes.

## Audit final des pistes mixtes — 27 octobre 2026

La décision utilisateur est confirmée dans le modèle et l’interface : une rangée n’est pas réservée à un type d’asset. Vidéo, image, texte et audio apparaissent ensemble sur **Calque 1** dans la [capture native](post-build/mixed-track-types-native-audit-2026-10-27.png). Les clips vidéo peuvent se chevaucher entre pistes; le moteur Pixi conserve toutes les vidéos actives et les compose dans l’ordre des pistes.

La capture provient du bundle diagnostique `49a6f3ecd34327b7f50b0d5b7eb7b93eb272049c857f7b4fe34ec3fb146ef18b` (SHA-256 exécutable `967290a30e8e5a393cb3c0fd94d7e5e718672a28b841b0aaa4e40c65006797ef`), dans un profil Desktop temporaire isolé. La fixture s’enregistre dans le registre temporaire et n’essaie pas d’ouvrir ses faux médias; c’est pourquoi le lecteur WebView2 est neutralisé pendant cette preuve native. SHA-256 de la capture 1920 × 1032 : `A58F2B1E95F98D726CD079ADCD246EF3DF18F29CC31DFB4154F492E16EE51A43`.

La build `Build-AgentUpdate.mjs --diagnostics` a réussi et n’a pas activé le raccourci. Résultats des contrôles : tests Node du moteur de rendu **5/5**; tests Rust de l’éditeur de composition **22/22**; `rustfmt --check --edition 2024 --config skip_children=true` sur les deux fichiers Rust modifiés de la fixture. Les tests Node simulent le DOM et Pixi; ils ne démontrent pas le décodage matériel réel ni un export vidéo de bout en bout. La capture prouve l’interface de piste mixte, tandis que les tests contrôlent séparément les règles d’édition et de rendu.
