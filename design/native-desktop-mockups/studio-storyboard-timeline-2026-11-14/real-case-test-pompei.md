# Cas de recette réel — Pompéi (projet 00000013)

## Données de production retenues

- **Projet :** « Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi ».
- **projectId :** `projet-f51d50ce-4c24-470f-b11e-9aeceff8e95f`.
- **Cas métier :** une journée de travail fictive dans une boulangerie de Pompéi, interrompue par le tremblement de terre, l’éruption du Vésuve et les chutes de pierre ponce.
- **Planche :** une scène, douze images réelles, 16:9, silencieux, avec douze beats éditoriaux de deux secondes sur 24 secondes.
- **Sources canoniques :** [Info.md](C:/Users/kevin/Allproject/track_content/project/00000013/Info.md), [storyboard.md](C:/Users/kevin/Allproject/track_content/project/00000013/production/storyboard.md), [manifest de revue](C:/Users/kevin/Allproject/track_content/project/00000013/production/studio-review.json), et [planche contact](C:/Users/kevin/Allproject/track_content/project/00000013/production/storyboard-preview.jpg).

Les deux secondes par beat sont documentées dans le storyboard éditorial; elles ne sont pas les durées déjà enregistrées dans la nouvelle timeline. Pour essayer l’édition, charger une copie des douze PNG dans une fixture de diagnostic isolée par le parcours supporté. Ne pas publier le manifeste, saisir ces durées ou enregistrer des corrections dans le projet 00000013.

## Parcours d’essai

1. Dans **Studio de montage → Frame sélectionnée → Planche de conception**, vérifier la scène « La fournée interrompue — 24 secondes », les douze cartes et leur ordre F01 à F12.
2. Dans la fixture, définir 2,00 s pour chaque frame. **Ajuster** doit afficher l’étendue connue complète de 24,00 s. La rangée Scènes couvre 00:00.000–00:24.000 et les débuts de frames sont espacés de deux secondes.
3. Sélectionner F05, « Puis, le sol tremble. » : le playhead doit aller à 00:08.000 et l’aperçu, la carte et le panneau de commentaires doivent suivre F05.
4. Dans cette fixture seulement, raccourcir F05 de 2,00 s à 1,60 s. Résultat attendu : F06 commence à 00:09.600, F12 à 00:21.600, la durée totale devient 23,60 s. Annuler rétablit les 24,00 s et les débuts 00:10.000 / 00:22.000; Rétablir remet 23,60 s.
5. Revenir à la base 2,00 s/frame puis effacer la durée de F05. Le préfixe minuté s’arrête à F04, soit 8,00 s; F05 à F12 apparaissent **À caler**, sans timecodes fabriqués. Scrubber entre 0 et 8 s pour vérifier F01 à F04. En sélectionnant F06, l’image et la carte changent, mais le playhead reste à sa dernière position connue.
6. Recharger la fixture de base, puis vérifier qu’**Ajuster** et les contrôles restent visibles dans une fenêtre de 1280 × 820 points.

F05 est un bon point de trim parce que le récit bascule précisément du travail ordinaire au premier signe de danger. Le passage F05 → F06 permet aussi de vérifier un raccord narratif net, « le sol tremble » puis « le Vésuve entre en éruption ».

## État observé le 15 novembre 2026

La fenêtre Desktop a bien été ouverte sur le projet Pompéi, puis capturée en lecture seule. Le panneau **Frame sélectionnée** affichait « Aucune image de conception », « La planche doit contenir au moins une scène. 0 frames » et une timeline à `0.00 s connues · 0/0 durées définies`; l’état natif rapportait `board_revision=0`. La capture egui 1280 × 820 est conservée ici : [projet 00000013 — planche Desktop vide](real-case-project13-empty-board-live.png), SHA-256 `16ca83a3d5300ae64a9540126e3198e6436a7977f0bf262a4c16aefb19a90a07`.

Le manifeste de revue local annonce bien 12 frames et le reçu contient 12 présentations, mais ce contenu n’est pas chargé dans la base métier Desktop observée. L’écran réel prouve donc que le cas de production existe sur disque; il ne prouve pas encore que la timeline complète fonctionne avec ces données.

Le contrôle `project:registry-audit`, lancé depuis le worktree canonique `C:/Users/kevin/Allproject/track_content`, a trouvé 16 dossiers, 16 entrées d’index, 16 identités Desktop et 16 identités SQLite. Les services Studio/D1 et CapCut ne répondaient pas, donc leurs données métier et l’état actuel de liaison n’ont pas été revérifiés. Le reçu de revue est `in_review` avec `approvalCurrent=false`; le libellé « planche approuvée » du storyboard n’est pas utilisé comme précondition de ce test de durée.

**Aucune durée n’a été modifiée et aucun enregistrement n’a été fait dans le projet 00000013 ou dans CapCut.** La recette interactive complète commencera après chargement des images dans un espace diagnostique isolé, via un parcours de données pris en charge.
