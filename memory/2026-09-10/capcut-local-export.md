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
- L’audit senior contrôle désormais les bornes source, la cohérence vitesse/source/cible, les plages texte/audio, la géométrie des médias, les trous et chevauchements de timeline, le conteneur MP4, la cadence de sortie et le décodage complet vidéo/audio.
- Les seules corrections automatiques autorisées sont numériques et réversibles au niveau créatif : recalage sub-frame, fermeture d’un micro-trou, bornage d’une plage source de quelques millisecondes et nouvelle tentative FFmpeg de compatibilité. Les chevauchements réels, médias absents et fonctionnalités propriétaires restent bloquants.
- Chaque reprise compare l’empreinte de la timeline ; si le brouillon change pendant l’export, la reprise est arrêtée pour éviter de mélanger deux versions. Les jobs terminés restent récupérables après redémarrage du service grâce à leur `job.json`.
- En cas d’échec FFmpeg ou d’audit de sortie, une seule nouvelle tentative relit la timeline et utilise le mode d’encodage de compatibilité ; aucune correction ne supprime silencieusement les textes ou les médias.
- L’aperçu reste inline et le téléchargement utilise une réponse séparée `?download=1`.

## Prévention

Ne jamais présenter cet outil comme un déverrouillage de CapCut Pro, ne jamais retirer un filigrane ou une licence et ne jamais modifier le projet source. Conserver l’export dans le dossier local de travail et afficher les avertissements avant l’action.

## Validation

Le contrôle approfondi de `1-ready` lit 17 plans vidéo, 23 textes, 1 piste audio et 7 fichiers sources sur 64,933 s en 720×1280/30 fps. Deux dépassements source de 13 ms et 20 ms ainsi que deux chevauchements inférieurs à une image sont techniquement réparables, mais le projet reste honnêtement bloqué par un effet visuel CapCut, un modèle de texte propriétaire et une animation active référencés par la timeline. Le MP4 720p déjà produit a passé 8 contrôles de sortie, dont le conteneur, la cadence et le décodage complet vidéo/audio : 720×1280, 30 fps, 64,930 s, 50 098 495 octets. Les tests complets passent à 227/227.

## Limites / risques

Les effets CapCut propriétaires, templates, transitions avancées, animations complexes, DRM et filigranes intégrés restent hors périmètre. Le rendu dépend des fichiers sources encore présents et de FFmpeg local.
