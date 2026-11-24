# Timeline visible sans montage — 23 novembre 2026

## Décision

Afficher une structure de timeline vide dans les vues **Frame sélectionnée** et **Audio** quand le projet n’a aucune composition active. La timeline demeure visuellement présente; elle ne crée pas de composition et ne sauvegarde aucune donnée.

## Références

- Capture live Frame : [baseline-frame-selection-1920x1028.png](baseline-frame-selection-1920x1028.png)
- Capture live Audio : [baseline-audio-1920x1028.png](baseline-audio-1920x1028.png)
- Proposition Frame : [proposal-frame-selection-empty-timeline-1920x1028.png](proposal-frame-selection-empty-timeline-1920x1028.png)
- Proposition Audio : [proposal-audio-empty-timeline-1920x1028.png](proposal-audio-empty-timeline-1920x1028.png)
- Capture post-build Frame : [frame-selection-1920x1028.png](post-build/frame-selection-1920x1028.png), SHA-256 `B447C95064218F4609ECD10120F37AE64C549FE41001290C94DD74371E55E36D`.
- Capture post-build Audio : [audio-1920x1028.png](post-build/audio-1920x1028.png), SHA-256 `ED3FEFA7FC3D80FD000E39E7C712541E8734C44BBEEA52FBBE5D4A2EAF6732EB`.
- Contrat détaillé : [implementation-spec.md](implementation-spec.md)

## État d’implémentation

Les captures de référence viennent du framebuffer Desktop live en état `timeline.composition_id=null`. L’implémentation ajoute un renderer passif partagé pour la règle et les rangées vides; aucune composition n’est créée. Le message d’attente « Chargement de la timeline… » est conservé pour le panneau intégré. Les captures post-build au même viewport confirment la règle et les pistes dans les deux vues, sans message « Aucun montage actif » ni clip fictif. La référence CapCut est un guide officiel illustré d’un projet vide; elle ne démontre pas le comportement sans projet ouvert.

Les images de proposition remplacent uniquement les pixels de la zone timeline. Aucun autre libellé, panneau ou choix du logiciel n’est modifié dans la maquette. La capture Audio post-build contient la disposition supérieure du worktree courant, qui diffère de la baseline fournie; cette implémentation ne modifie pas ces panneaux.

## Statut

Implémentation compilée et revue sur captures live 1920 × 1028. Le comportement compact Audio n’a pas été capturé après le dernier build.
