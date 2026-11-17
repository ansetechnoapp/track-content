# Réforme de la recherche visuelle, du B-roll et du montage dans le Studio

Date : 2026-11-17
Contexte : Analyse d’incident et retour utilisateur sur le projet 16 (`L'énigme de Chevaline`).

## 1. Contexte de l'incident (Projet 16)

Sur une tâche de recherche de B-rolls et d'éléments visuels pour une vidéo d'enquête de 15 minutes 42, l'agent a présenté un écran **Visuels** composé de 19 cartes vides :
- Les fiches étaient de type `Idée` (texte sans média) ou `Référence` (URL web distante sans fichier local téléchargé), générant de grands rectangles gris sans vignette.
- Le statut des fiches était bloqué sur `À vérifier · transfert bloqué`.
- Le nombre de placements était nul (`0 placements`), laissant la piste Visuels de la timeline totalement vide.
- L'écran `Visuels` ne disposant d'aucun moteur de transport audio/vidéo (play/pause), l'utilisateur n'avait aucun moyen d'écouter ou de visualiser le résultat.

L'agent a pourtant conclu avec assurance que son travail était valide car l'appel CLI `editing-studio script-visuals import` et le linter `structurally_valid` renvoyaient `true`.

## 2. Causes racines identifiées dans les règles et le code

1. **Règle trompeuse dans `10-recherche-medias-broll.md` :**
   Le document indiquait textuellement : *« Studio de montage → Visuels est la surface de livraison... L’Agent ne modifie ni le script ni la composition, n’approuve pas les placements et ne transfère rien vers Montage vidéo. »*
   Cette formulation incitait directement l'agent à déposer des fiches de texte dans le sas Visuels et à s'arrêter là, en croyant que le montage final appartenait à l'utilisateur.

2. **Comportement du code natif (`native/track-content-desktop`) :**
   - Dans `gallery.rs`, si `media_path` est vide, la carte peint un fond gris neutre et écrit `Idée` ou `Référence`.
   - Dans `script_visuals.rs`, le code impose `declared_use: String::new()`, interdisant à l'agent de déclarer les droits, ce qui bloque le transfert automatique dans l'UI (`À vérifier · transfert bloqué`).
   - Dans `script_visuals_transfer.rs`, seuls les types `Image` et `Video` locaux sont transférables; les `Idea` et `Reference` sont strictement rejetées par le code.
   - L'écran `Visuels` est une vue de métadonnées `egui` sans lecteur de composition ni transport de lecture (situés dans `Montage vidéo`).

## 3. Décisions prises et modifications apportées aux règles permanentes

1. **Suppression de la consigne de blocage dans `10-recherche-medias-broll.md` :**
   - `Visuels` est redéfini comme un sas de catalogage intermédiaire, **jamais comme le livrable final d'une tâche d'illustration ou de réalisation vidéo**.
   - Interdiction formelle d'utiliser les types `idea` ou `reference` sans fichier local pour clore une tâche de recherche visuelle.
   - Obligation d'acquérir les médias réels locaux dans le hub du projet (`media_path` et `media_sha256`).

2. **Obligation de calage et d'intégration dans `Montage vidéo` :**
   - Fin des `0 placements` : chaque média doit porter des timecodes précis calés sur la narration.
   - Les médias et leurs placements doivent être intégrés dans la `Composition` active de **Montage vidéo** pour que les pistes soient peuplées.
   - L'utilisateur doit pouvoir ouvrir l'onglet **Montage vidéo** et appuyer sur Play/Espace pour visionner le résultat immédiatement.

3. **Obligation du rendu de contrôle (« Eye-test ») dans `03-video-capcut-medias.md` :**
   - Interdiction de déclarer une passe visuelle terminée sans avoir produit et inspecté un export MP4 (au palier 240p/360p) sur au moins le premier acte / les 2 à 3 premières minutes.
   - En cas de limite de durée du moteur de prévisualisation, obligation de découper le rendu par tranches/actes plutôt que d'abandonner l'export.

4. **Améliorations logicielles cibles identifiées :**
   - Ajouter un transfert en lot (batch transfer) direct vers la composition pour les médias libres certifiés (Pexels, Pixabay, Flow) déjà téléchargés.
   - Charger automatiquement un aperçu/vignette local en tâche de fond pour toute URL saisie afin de supprimer les boîtes grises.
   - Ajouter une commande de lecture audio synchronisée dans la timeline de `Visuels` pour tester le rythme sans devoir changer d'onglet.
