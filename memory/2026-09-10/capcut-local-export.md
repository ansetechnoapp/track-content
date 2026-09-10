# Export local d’un projet CapCut — 10 septembre 2026

## Contexte

Un outil navigateur devait permettre de récupérer un MP4 depuis un projet CapCut local, avec `1-ready` comme preuve, sans abonnement ni dépense.

## Symptôme observé

CapCut expose un export vidéo dans son interface, mais l’option de suppression du filigrane est liée à l’offre Pro. Le projet `1-ready` contient une timeline verticale de 64,93 s, 1080×1920, 30 fps, 17 plans vidéo, 23 textes et une narration.

## Cause confirmée

Il n’existe pas de permission légitime permettant à un outil externe de déverrouiller les fonctions Pro de CapCut. Une reconstruction locale ne peut reproduire que les éléments lisibles de la timeline et ne peut pas effacer une marque déjà incrustée dans les pixels.

## Résolution

- Ajout de `tools/capcut-export-service.mjs` : découverte par `draftId`, pré-contrôle, audit senior du plan et du MP4, reconstruction FFmpeg locale, suivi de job, correction automatique bornée et annulation.
- Ajout des routes locales `/api/capcut/export/...`, des endpoints RTK Query et du module « Exporter un projet CapCut » dans le dashboard Outils.
- Le pré-contrôle bloque les effets, modèles, animations et autres groupes propriétaires non reconstruisibles ; le bouton exige une confirmation de droits sur les médias.
- En cas d’échec FFmpeg ou d’audit de sortie, une seule nouvelle tentative relit la timeline et utilise le mode d’encodage de compatibilité ; aucune correction ne supprime silencieusement les textes ou les médias.
- L’aperçu reste inline et le téléchargement utilise une réponse séparée `?download=1`.

## Prévention

Ne jamais présenter cet outil comme un déverrouillage de CapCut Pro, ne jamais retirer un filigrane ou une licence et ne jamais modifier le projet source. Conserver l’export dans le dossier local de travail et afficher les avertissements avant l’action.

## Validation

Le pré-contrôle de `1-ready` confirme une timeline compatible, sans blocker, avec 5/5 contrôles structurels validés (cuts, vitesse fixe, retournements, audio et sous-titres). Le rendu réel audité 720p standard a été terminé le 10 septembre : MP4 720×1280, 30 fps, 64,933 s, 50 098 495 octets ; les contrôles géométrie, durée, audio et première image sont passés, et la route d’aperçu répond 200 en inline. Les tests de contrat couvrent le câblage service/serveur/RTK/UI, le rejet des chevauchements et la présence de la correction automatique.

## Limites / risques

Les effets CapCut propriétaires, templates, transitions avancées, animations complexes, DRM et filigranes intégrés restent hors périmètre. Le rendu dépend des fichiers sources encore présents et de FFmpeg local.
