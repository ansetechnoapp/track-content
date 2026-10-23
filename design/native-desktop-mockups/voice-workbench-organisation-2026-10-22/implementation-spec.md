# Spécification — réorganisation de l’atelier Voix

## Portée et preuve

- Surface : application Windows native Rust/eframe/egui, `module:voice` seulement.
- Viewport de conception : 1920 × 1032 pixels, shell Windows et rail copiés depuis la capture native réelle.
- État : projet `projet-3f424433-6d23-4ac7-8b78-56d34be295d7`; narration Vivienne en attente; profil plus grave et profil plus clair cochés; aucune source; audition courte sélectionnée; texte vide; six réglages par défaut; aucune audition enregistrée.
- Baseline comportementale : `native/track-content-desktop/src/app/voice_ui.rs` et `voice_tts_editor_ui.rs`, confrontés à la capture native archivée sous `voice-narration-refonte-2026-10-22/`.
- Le binaire de cette capture précède les trois corrections textuelles récentes. Le delta source/capture est explicite : retrait de glyphes qui rendaient en carrés et suppression du préfixe de type dupliqué dans le titre de revue.
- Statut : maquette exacte et modification Rust terminées; compilation et capture natives en attente du scheduler partagé.

## Diagnostic de l’écran existant

`voice_module_screen` rend actuellement le titre, la revue, puis une paire de colonnes : profils et nettoyage avancé occupent 31 % à gauche; Edge TTS occupe le reste à droite. Les actions natives, le résultat de profils et l’historique suivent plus bas. La capture d’origine confirme déjà cette même paire de colonnes. Retirer la carte « Contexte Desktop » ne change donc pas la hiérarchie des tâches; c’est la raison documentée du rejet utilisateur.

Les propriétaires fonctionnels restent :

- `voice_ui.rs::render_voice_review_center` : registre, écoute, avertissement et décisions.
- `voice_ui.rs::render_voice_profiles_import` : cases, sélection de fichier/dossier, précontrôles et création des versions.
- `voice_ui.rs::render_voice_advanced_cleaning` : accordéon fermé par défaut.
- `voice_tts_editor_ui.rs::render_voice_tts_editor` : étape, batch, texte, sélecteurs, réglages numériques, préparation et précontrôle.
- `script_ui.rs::render_module_action_shortcuts` : raccourcis natifs existants, dont « Nettoyer un fichier audio local ».
- `voice_ui.rs::voice_module_screen` : ordre des zones, résultats conditionnels et historique.

## Disposition cible

### 1. Revue — pleine largeur, en premier

La section `À écouter et valider` reste immédiatement après le titre et sa description. `Actualiser` est aligné à droite du titre. Chaque choix en attente est organisé comme une carte de décision horizontale : nom et état à gauche; fichier, durée et écoute au centre; décisions à droite; avertissement sur une ligne dédiée en bas. `Décisions synchronisées (3)` reste replié sous la carte.

Dans la capture, `choice.title` contient déjà `Narration complète · Voix féminine · Vivienne`; le rendu le préfixait une deuxième fois avec `Narration complète`. Le texte cible n’affiche ce type qu’une seule fois. Le statut est textuel, sans glyphe non pris en charge.

### 2. Narration Edge TTS — atelier principal pleine largeur

Le panneau TTS suit la revue et prend toute la largeur utile. Son en-tête, sa description, `Étape`, `Audition courte`, `Narration complète` et la case batch gardent leur ordre. Sous cette rangée :

- Colonne de composition large, environ 62 % : libellé du texte, aide, zone vide de huit lignes et compteur.
- Colonne de réglages, environ 38 % : sélecteurs `Langue`, `Voix`, `Profil`; `Réglages vocaux`; les six champs numériques `Cadence`, `Tonalité`, `Volume`, `Graves`, `Présence`, `Brillance`.
- Les deux actions de préparation restent sous les colonnes. Dans l’état capturé, elles restent désactivées car le texte est vide.
- Le précontrôle et le résultat d’audition restent conditionnels et se placent dans le flux immédiatement après le poste TTS, avant le traitement local.

Les champs restent des `egui::DragValue` avec leurs bornes actuelles; aucune barre de réglage n’est ajoutée. En mode batch, les quatre groupes repliables et leurs réglages restent disponibles dans la colonne de réglages.

### 3. Prise locale — rangée secondaire équilibrée

Un intitulé de regroupement « Traitement d’un enregistrement local » sépare cette tâche de l’éditeur TTS. Deux colonnes de même poids remplacent la petite colonne gauche actuelle :

- Gauche : carte `Créer deux versions de ma voix`, cases existantes, choix d’enregistrement, choix du dossier, état vide, note MP3 et bouton désactivé `Créer les deux versions`.
- Droite : `Nettoyer un enregistrement sans changer le timbre · outil avancé` reste fermé; la carte `Actions natives déjà raccordées` et le bouton existant `Nettoyer un fichier audio local` lui sont adjacents.
- Le résultat conditionnel des profils reste après la rangée locale.

Aucune sélection, commande native ou génération n’est simulée par la maquette.

### 4. Historique — dernier

`Historique et comparaison simultanée` reste après les deux flux de travail. L’état vide, le compteur `0 audition(s) sélectionnée(s)` et les commandes `Préparer le comparatif`, `Tout écouter en même temps`, `Arrêter tout` et `Fermer les lecteurs` restent visibles et désactivés comme dans l’état de référence.

### Responsive

À partir de 1280 points utiles, le TTS utilise ses deux colonnes et les prises locales leurs deux cartes. Sous 1280, la zone de texte passe avant les réglages; les deux cartes locales s’empilent dans le même ordre. Tous les champs restent accessibles par défilement vertical. Le seuil est une proposition de layout à confirmer dans l’application native.

## Correspondance de l’état mockup

| Élément | Code/capture de référence | Cible |
|---|---|---|
| Projet | Projet actif dans le sélecteur global | Pas de carte projet répétée |
| Revue | Vivienne en attente, `v1.mp3`, 61.92 s, avertissement, écouter, valider/écarter | Même choix et états, regroupés horizontalement; titre sans préfixe répété |
| Profils locaux | Deux cases cochées, aucune source; dossier et création désactivés | Même statut, rangée locale pleine largeur |
| Nettoyage avancé | Accordéon fermé | Toujours fermé dans l’état montré |
| TTS | Audition courte, batch décoché, texte vide, auto/female/natural | Même état; texte à gauche, six champs numériques à droite |
| Préparation TTS | Deux actions désactivées | Toujours désactivées |
| Historique | Aucune audition; zéro sélection; quatre actions désactivées | Même état, dernier dans l’ordre de lecture |
| Thème | Thème clair actif de l’application | Conservé, sans changement de palette |

## Revue de l’exploration générée

L’exploration ImageGen a été comparée à la source et à la capture. Elle inventait six curseurs à la place des champs `DragValue`, activait les deux actions Edge TTS malgré le texte vide, ouvrait le nettoyage avancé et créait à cet endroit des contrôles fichier non visibles dans l’état de référence. Elle ajoutait également une phrase à l’historique vide. Ces écarts sont rejetés; ils ne sont pas passés au code.

La maquette finale `proposed-workbench-1920x1032.png` est rendue de façon déterministe sur la capture réelle du shell. Les libellés, valeurs et états conditionnels sont vérifiés visuellement; la grille est un design proposé, pas une capture native après implémentation.

## Motion conservé

- L’indicateur entre `Audition courte` et `Narration complète` garde son animation egui existante : 160 ms, `quadratic_out`.
- L’accordéon de nettoyage garde son interaction native egui.
- Aucun effet ni délai d’accès aux actions n’est ajouté.

## Audit code après implémentation

- `voice_module_screen` place désormais la revue, l’éditeur TTS, son résultat conditionnel, le traitement local et l’historique dans cet ordre. Le poste local s’empile sous 1 280 points et utilise deux colonnes au-dessus.
- `render_voice_tts_editor` garde le texte, les sélecteurs, les mêmes `DragValue`, les changements de demande, l’invalidation d’approbation, les gardes d’activation, le précontrôle et les messages. Les champs numériques non batch passent en deux colonnes; les groupes batch repliables gardent leurs valeurs.
- La revue affiche `choice.title` sans répéter le type quand celui-ci est déjà préfixé; le statut et les décisions utilisent les mêmes données et callbacks.
- `rustfmt --edition 2024 --check` et `git diff --check` ciblés passent. Aucun test n’a été ajouté ou lancé.
- La tentative de build via `tools/local-process.mjs` est restée en attente puis a expiré après 45 secondes. Le scheduler rapporte un bail vivant `cef-codecs-durable` à 8 threads CPU alors que le plafond local vaut 4; aucun build ni capture de cette nouvelle source n’est revendiqué.

## Critères de revue visuelle post-build

1. La revue reste la première action et conserve exactement ses gardes.
2. Le TTS est la zone dominante; texte et réglages sont dans deux colonnes sur largeur large.
3. Les six réglages sont des champs numériques, pas des curseurs.
4. Les boutons restent désactivés avec texte vide et le batch reste décoché.
5. Les tâches d’enregistrement local forment une rangée distincte après le TTS; l’accordéon reste fermé.
6. Les actions et leurs résultats restent associés à leurs tâches; l’historique reste à la fin.
7. Le thème courant, les labels, les conditions et le fonctionnement métier ne changent pas.
8. À reprendre : une capture native post-build doit comparer cette disposition au PNG, en large et au moins un viewport étroit, avant de revendiquer la fidélité visuelle.
