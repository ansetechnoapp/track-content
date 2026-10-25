# Motion Templates natif — repli compact

## Objectif et statut

Écran visé : `module:motion` → **Templates vidéo · 123**, à largeur de panneau Motion réduite par le dock droit. La tâche est de choisir le template, régler la durée et le format, remplir son storyboard et comprendre les blocages du précontrôle.

**Implémentation compilée; preuve de fenêtre incomplète sur la version la plus récente.** La capture post-build la plus récente est issue de `e5f35c4d` à environ 790 pt; les trois captures à 420 pt sont du bundle antérieur `91d58d`. Le dernier bundle compilé après le correctif des noms média longs est `6f7501ca` et n’a pas été rouvert. Les compositions statiques ont servi de cible; preuves et limites sont dans [README](README.md). Ce slice ne prouve ni l’accessibilité complète, ni la parité Motion, ni la suppression possible de `/tools`.

## Preuve de référence

- Baseline avant reflow : bundle `13ce89bc961a52a14aedb2e7e0a74716b228d40c99e8ca01f7637c0e2b6a9073`; exécutable SHA-256 `b0f8d1a202e38a359e699dd3d613c108b3146a947c6add8a6280172713e9d8b1`.
- Vérification post-build : bundle `91d58ddfc9d3ec839f14d120c512601322babdfd7397ec29088c52461901a1cf`; exécutable SHA-256 `9dfbfd472b72a9a6d1783637136362fa64727dd6874f8a3b323021c036dd5528`.
- Dernière image de fenêtre : bundle `e5f35c4d622c62e99f86471fa6c2eaa0f858d601fadca130feefaeef691768c4`; exécutable SHA-256 `fb6f067c3ef9df1770b04e57698d6bd7b993eb4bac0adc9418ec589970abfd73`; panneau Motion ~790 pt. Elle montre le catalogue large et le début des réglages, pas le storyboard.
- Dernier build source : bundle `6f7501ca0c3fa7983458b2d417c6d28f5a19344c6b38d4a2db15af1f15679b54`; exécutable SHA-256 `f7a214852b6a048831fc4cc360674da7dfa4b0a8587ba00e4b7aa0c421b09d8b`; 47 avertissements. Le binaire n’a pas été lancé après le correctif d’enroulement des noms média longs.
- Écran : fenêtre 1280 × 820 pixels, facteur `pixels_per_point = 1`; dock droit ouvert, zone Motion d’environ 420 pt.
- Projet : `Une minute pour commencer`; `projectId` `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`; `draftId` `94D1C057-99FA-46FE-BF50-E5D052FBC705`.
- Brouillon réellement affiché : **Récit chronologique · images manuelles**, 30 s, 9:16, storyboard à 2 images/s, série d’images, sous-titre activé mais vide, 60 emplacements et aucune image fournie.
- Captures egui live avant repli : [haut de page](baseline/templates-docked-top-bundle-13ce.png) et [réglages/storyboard](baseline/templates-docked-settings-bundle-13ce.png). Les empreintes et l’état sont dans [capture-metadata.json](capture-metadata.json).
- Propriétaire : `native/track-content-desktop/src/app/capcut_motion_templates_ui.rs::motion_templates_screen`.

## Correction métier incluse à la demande de convergence

Le précontrôle natif calculait `expected_image_count` comme `durée × 2` dans tous les modes et montrait donc « cible 60 » pour 30 secondes en mode **Images fournies**. Le précontrôle web calcule le nombre réellement fourni dans ce mode (ou zéro lorsqu’un fond vidéo est prêt). Le manifeste web garde une sémantique distincte : cadence × durée en cadence fixe, nombre fourni en **Images fournies**. La correction dans `src/motion_templates.rs` rend le précontrôle natif mode-aware sans changer cette sémantique du manifeste. `capcut_motion_templates_ui.rs` résume aussi explicitement les images fournies et les vidéos validées.

Pour que l’intention soit lisible, le résumé natif suit maintenant l’état : « n image(s) fournie(s) · durée répartie · 30 s · 30 fps » pour le mode Images fournies; « Fond vidéo fourni · images facultatives · 30 s · 30 fps » pour une vidéo validée; la ligne cadence fixe reste explicite sur la cible attendue. Le code a été compilé; seule la cadence fixe vide est observée en fenêtre. La composition statique synthétique illustre le mode Images fournies et n’est pas une preuve runtime de cet état.

## Constat de départ avant reflow

La capture baseline du haut correspond au code d’avant reflow : qualité, recherche, catégorie, importations, collections, sélecteur, description, profil et automatisation. Le filtre de catégorie et les libellés d’importation sortaient de la zone; la troisième option de collection était tronquée. Le texte long de profil et le panneau d’automatisation ne se repliaient pas en largeur.

La capture baseline basse montrait **Réglages de production** et **Storyboard** en deux colonnes et les contrôles de slot à l’horizontale. Le format, la cadence, les légendes, le recadrage, le précontrôle et les commandes restent ceux du brouillon. Les contrôles conditionnels absents de cet état (Retirer, Ajouter un emplacement image, vidéo de fond, audio importé) ne sont pas rendus actifs.

## Layout implémenté

- Séparer les seuils selon la contrainte : contrôles catalogue compacts sous `760 pt`, corps de l’éditeur empilé sous `1040 pt`, rangée d’actions de slot compacte si l’éditeur est empilé **ou** si sa colonne fait moins de `600 pt`. À 420 pt, garder un panneau de contenu avec défilement vertical normal. Le seuil initial de 760 pt pour le passage en deux colonnes a été vérifié en fenêtre et coupait les actions vers 780 pt; [les captures du défaut intermédiaire](diagnostics/pre-fix-breakpoint/README.md) motivent le second seuil.
- Garder **Qualité de rendu**, **Rechercher**, **Toutes les catégories** et les trois commandes d’importation visibles. Donner au filtre et aux libellés longs leur propre rangée lorsque nécessaire.
- Afficher les trois options de collection sans les couper; en compact, placer l’option principale sur sa rangée et les deux options secondaires côte à côte. Conserver leur sélection et leur ordre. Le sélecteur de template prend la largeur disponible.
- Enrouler la description, le profil et les groupes **Entrées / Sorties automatiques / Paramètres** du panneau d’automatisation sur toute la largeur.
- Garder l’ordre métier : **Réglages de production** précède **Storyboard**, car la durée fixe le nombre d’emplacements. Afficher les deux groupes sur toute la largeur lorsque le panneau reste sous 1040 pt; passer côte à côte au-dessus de ce seuil.
- Dans chaque emplacement, garder le numéro, le rôle, l’état média et la légende. Faire passer `Choisir image`, la copie vérifiée conditionnelle, les commandes haut/bas, le retrait conditionnel et le recadrage sur une ou plusieurs rangées compactes. En largeur pleine, envelopper le nom média (jusqu’à 180 caractères) pour ne pas pousser les commandes hors panneau. Conserver les infobulles des flèches.
- Ne pas replier de section ni ajouter une nouvelle commande dans cette tranche. Aucun mouvement décoratif; le changement de largeur réorganise immédiatement le layout. Lors d’un redimensionnement, conserver le brouillon et vérifier le focus de l’élément actif.

## États illustrés

- [Haut de page — proposition compacte](proposal/templates-compact-top-proposal.png) : filtres, collections, template sélectionné et fiche d’automatisation.
- [Réglages et storyboard — proposition compacte](proposal/templates-compact-editor-proposal.png) : contrôles de production, premier et deuxième emplacement vide, états existants.
- [État compact avec média fourni et actions basses — fixture synthétique](proposal/templates-compact-provided-images-stress-proposal.png) : nom de média volontairement long, mode **Images fournies**, `Enregistrer copie…`, `Retirer`, ajout d’un emplacement, précontrôle et commandes de sortie. La note dans la zone navigateur est une annotation de revue, hors interface. Le nom de fichier et le draft à deux slots ne sont pas des données du projet. Le résumé d’images fournies est la correction métier prévue ci-dessus; dans le build de référence, ce même état afficherait incorrectement `cible 60`.

Les captures post-build montrent le brouillon en cadence fixe de 30 s, 60 emplacements vides et zéro image. La troisième image ne simule qu’un état logique possible à partir du contrat Rust : mode `provided-images`, un slot rempli et un slot vide. Elle aide à revoir les contrôles conditionnels, mais ne remplace pas une capture live. Le build de référence `13ce` affichait incorrectement `cible 60` dans cet état; le code post-build calcule désormais le nombre fourni, sans que ce cas ait été exercé en fenêtre. Aucun fichier média ni brouillon du projet n’a été créé ou modifié. Les compositions sont statiques et ne prétendent pas afficher 60 slots à la fois.

## Mapping des contrôles

Tous les contrôles restent propriétaires du code actuel; seules leur largeur et leur position changent.

| Contrôle actuel | Placement compact proposé |
|---|---|
| Qualité `Aperçu · 540p` / `Final · 1080p` | Rangée qualité pleine largeur |
| `Rechercher` et `Toutes les catégories` | Rangées distinctes, champs à largeur disponible |
| Importer plusieurs images / Vidéo de fond / Audio-narration | Rangs compacts, libellés complets |
| Templates Motion classiques / Chaînes multi-outils / Tout | Options complètes, toutes visibles |
| Sélecteur, description et profil de template | Pleine largeur avec texte long enveloppé |
| Fiche Automatisation | Entrées, sorties et paramètres empilés |
| Titre, durée, format, cadence, fond, sous-titre, couleurs, automatisation, repère/variante | Groupe Réglages pleine largeur, même ordre et valeurs |
| Storyboard, image manquante, choisir image, déplacer, copie, retirer, recadrage, légende | Liste pleine largeur; commandes de chaque slot réorganisées sans perte |
| Précontrôle, demande, manifeste, recette, historique, qualité et rendu | Après le storyboard; résumé du nombre d’images adapté au mode réel |

## Critères de revue

1. Aucun libellé, sélecteur, champ, état désactivé, condition média ou commande ne sort de la zone à 420 pt.
2. La recherche, le filtre de catégorie et les trois modes de collection restent visibles et atteignables au clavier.
3. Les contrôles catalogue passent en mode large à 760 pt; les sections de l’éditeur ne passent en deux colonnes qu’à 1040 pt; les commandes de slot sont compactes si l’éditeur est empilé ou si la colonne fait moins de 600 pt. Capturer juste sous/à/juste au-dessus des seuils et vérifier que les actions restent visibles.
4. Le brouillon `30 s / 60 emplacements / 0 image` ne change pas pendant le repli; le précontrôle signale les mêmes blocages.
5. Examiner en fenêtre les trois seuils; capturer au moins l’état cadence fixe vide, un média avec nom long en mode Images fournies, le précontrôle, les sorties, un champ texte/ComboBox/slider actif, un rendu en cours et une erreur. Confirmer que les commandes conditionnelles apparaissent au bon état.
6. Refaire une capture du build implémenté à 1280 × 820 avec dock ouvert, puis une capture pleine largeur; comparer source, proposition et résultat. Vérifier séparément clavier, focus et scroll : le PNG seul ne les prouve pas.

## À valider après implémentation

- Hauteurs/minima réels de la rangée d’actions des slots et de la sélection de recadrage.
- Préservation du focus, de la saisie et des positions de défilement pendant un redimensionnement continu; les IDs explicites des champs texte et captions sont en place, le focus slider/ComboBox reste à qualifier.
- Reflow live des noms de médias longs, des commandes `Enregistrer copie…` et `Retirer`, du précontrôle, des cinq commandes de sortie et de leur état actif/désactivé.
- Le calcul mode-aware et le reflow compact ont été observés sur une ancienne build, en cadence fixe vide à 420 pt. Le bundle `e5f35c4d` observe seulement le haut à ~790 pt; le bundle courant `6f7501ca` compile le wrap des noms longs sans capture. Les modes Images fournies et vidéo, les seuils exacts, le clavier, le focus/redimensionnement et la largeur pleine restent à valider.
