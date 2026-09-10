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
- Le modèle `fullscreen-then-split-3s-v1` (« Plein écran puis comparaison ») est maintenant le modèle par défaut des nouveaux projets et des projets vierges via `DEFAULT_COMPARISON_TEMPLATE_ID` ; `COMPARISON_TIMELINE_PROFILE` reste la version historique du générateur CapCut pour préserver les brouillons existants.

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
- Régression après le changement de défaut : 9 tests du domaine, lint ciblé et `pnpm exec tsc --noEmit` réussis.

## Limites / risques

- Sans durées sources connues, les modèles V1 retombent sur la structure standard de 61 secondes et aux blocs de 3 secondes ; avec deux durées connues, le mode de couverture intégrale calcule la longueur réelle et le dernier reste.
- La création ou le rendu final reste effectué dans CapCut ; aucun nouveau projet CapCut n’a été créé par cette évolution d’interface.

## Complément — couverture intégrale des sources à durées variables

### Contexte

- Audit du comparateur A/B après observation d’un brouillon CapCut où les vidéos sources ne correspondaient pas à leurs découpes.
- Sources observées : environ 60,07 s pour A et 65,17 s pour B.

### Symptôme observé

- Dans les passages `source-a-full` ou `source-b-full`, une seule vidéo était écrite sur la timeline CapCut.
- Les offsets source continuaient pourtant à avancer de 3 s ; les portions de l’autre source entre deux plans visibles n’apparaissaient donc jamais dans le montage.
- Le brouillon de 53 s ne couvrait pas non plus la fin des sources et ne contenait pas la séquence texte finale prévue par le plan de 61 s.

### Cause confirmée

- `tools/capcut-comparison-service.mjs` supprimait le segment du rôle non affiché dans `makeRoleSegments`, au lieu de le conserver avec un affichage masqué.
- La timeline historique était fixe : `5 s + 16 × 3 s + 8 s = 61 s`, sans utiliser les durées réelles des deux MP4.

### Résolution

- Ajout du mode persistant `full-sources-aligned-v1` dans `app/domain/video-comparison.ts`.
- Quand les deux durées sont connues, la timeline couvre la partie commune par blocs de 3 s, autorise un dernier bloc partiel, puis ajoute le reste de la source la plus longue en plein écran jusqu’à sa vraie fin.
- Le générateur CapCut recalcule une seconde fois avec les durées réellement inspectées des médias, afin d’éviter une durée obsolète conservée dans le navigateur.
- Les segments de la source non affichée restent écrits dans sa piste avec `visible: false` ; leurs `source_timerange` restent contigus et aucun passage source n’est supprimé.
- Un nouveau fichier, un remplacement de source ou la récupération automatique d’un fichier recalcule la timeline. Les projets Studio sans brouillon CapCut lié sont aussi régularisés à leur ouverture ; les projets déjà liés restent inchangés jusqu’à une action explicite.
- Le plan Markdown et la checklist indiquent désormais que la durée cible est basée sur la plus longue source, plus l’introduction et la révélation finale.

### Prévention

- Ne jamais déduire la couverture d’une source uniquement de la visibilité du plan : une source peut être présente, masquée et toujours avancer dans sa chronologie.
- Pour deux vidéos en parallèle, la durée des sources dans la timeline est `max(durée A, durée B)`, pas leur somme ; la somme ne s’applique qu’à une lecture séquentielle.
- Une timeline manuelle (`custom`) reste respectée et n’est pas réécrite automatiquement.

### Validation

- Les 12 tests du domaine `tests/video-comparison.test.ts` passent.
- Les 3 tests CapCut ciblant la création comparative, le recalcul dynamique et l’intro motion passent avec un modèle isolé ; le test dynamique vérifie 20 s + 23 s → 36 s et la présence des segments masqués.
- `pnpm typecheck`, `pnpm lint` et `pnpm build` passent.

### Limites / risques

- La source non affichée est conservée dans la piste mais reste invisible pendant le plein écran de l’autre vidéo ; sa présence sert à préserver la couverture chronologique.
- Le brouillon CapCut déjà ouvert n’a pas été modifié pendant l’audit. La vérification complète des tests CapCut historiques nécessite de fermer CapCut pour éviter une écriture concurrente.
