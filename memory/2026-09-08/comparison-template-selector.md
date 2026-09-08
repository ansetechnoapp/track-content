# Sélecteur de modèles du comparateur — 8 septembre 2026

## Contexte

- Interface du comparateur A/B sur `/studio?environment=tools&tool=comparison`.
- Demande de remplacer l’étape de lecteur « Prévisualisation » par un choix de modèles de montage, sans retirer les aperçus des sources.

## Symptôme observé

- L’étape 5 affichait deux lecteurs vidéo et un sélecteur de plan, alors que la décision attendue portait sur l’ordre des plans CapCut.
- Le modèle actuel était décrit en dur dans plusieurs zones de l’interface.

## Cause confirmée

- `app/components/video-comparison-builder.tsx` rendait le lecteur de l’étape 5 à partir de `previewSegmentId`, `previewVideoA` et `previewVideoB`.
- `app/domain/video-comparison.ts` ne possédait qu’une timeline par défaut et aucun identifiant de modèle persistant.

## Résolution

- Ajout de quatre modèles prédéfinis : alternance classique, plein écran puis comparaison, alternance inversée et duel plein écran.
- Ajout de `comparisonTemplateId`, d’un générateur de timeline standardisée de 61 secondes et d’une détection de modèle pour les anciennes fiches.
- Remplacement de l’étape 5 par quatre cartes radio, une description de séquence et une timeline textuelle de 18 blocs.
- Les plans manuels existants sont détectés comme `custom` et restent conservés ; aucun éditeur personnalisé supplémentaire n’a été ajouté.
- Toute modification, insertion ou suppression depuis l’éditeur détaillé marque immédiatement le plan `custom`, sans attendre un rechargement.
- Le choix d’une carte radio est persisté immédiatement en plus de l’autosave différé, afin qu’un changement d’étape rapide ne perde pas le modèle.
- Le panneau latéral, la checklist CapCut et le Markdown copiable indiquent désormais le modèle réellement sélectionné.
- Le changement de modèle passe par `markDraftEdited` et invalide le résultat CapCut précédent sans supprimer les médias ni détacher automatiquement une liaison existante.

## Prévention

- Toute nouvelle variante doit être ajoutée au registre `comparisonTemplates` et générer une timeline contiguë avec accroche, blocs de 3 secondes et fin textuelle.
- La détection legacy compare aussi les légendes normalisées ; une légende changée manuellement doit faire basculer le projet vers `custom`.
- Ne pas remettre de lecteur vidéo dans l’étape « Modèle de montage » ; les aperçus des sources, audio et intro restent dans leurs étapes respectives.
- Conserver `capcutTimelineProfile` comme version du générateur CapCut et utiliser `comparisonTemplateId` pour l’identité éditoriale du modèle.
- L’éditeur détaillé doit conserver `comparisonTemplateId: "custom"` dès qu’un segment est modifié manuellement afin que le badge et la checklist restent cohérents.
- Les décisions discrètes de modèle doivent être flushées immédiatement ; l’autosave temporisé reste réservé aux saisies continues.

## Validation

- Tests domaine et compatibilité : 30 tests ciblés réussis.
- Validation complète : build réussi et 189 tests réussis avec `pnpm test`.
- Lint ciblé, lint complet (`pnpm run lint`) et `pnpm run typecheck` réussis.
- Contrôle navigateur : 4 radios, 18 blocs de timeline textuelle, zéro `<video>` dans `#comparison-step-panel-5` et aucun débordement horizontal.

## Limites / risques

- Les modèles V1 sont limités à la structure standard de 61 secondes et aux blocs de 3 secondes.
- La création ou le rendu final reste effectué dans CapCut ; aucun nouveau projet CapCut n’a été créé par cette évolution d’interface.
