# Cockpit `/tools` modulaire et indépendant

## Contexte

Le 12 septembre 2026, la surface `/tools` a été transformée conformément à la décision de périmètre : `/studio` reste conservé mais déclaré en échec, tandis que `/tools` devient le point d’entrée prioritaire pour les outils vidéo, l’automatisation et CapCut.

## Symptôme observé

Les outils partageaient le shell et le contexte de production, mais l’interface pouvait afficher un projet ou un brouillon CapCut différent de la cible réellement utilisée. Les résultats de capture et les opérations n’étaient pas regroupés dans un centre durable, et le mode sans projet n’était pas explicite.

## Cause confirmée

Le shell utilisait des fallbacks implicites vers le premier projet ou le premier brouillon disponible. Les résultats et opérations étaient principalement conservés dans l’état local des composants, sans registre commun persistant et sans garde de contexte explicite.

## Résolution

Le domaine `app/domain/tools-workspace.ts` définit `ToolContext`, `MediaAsset`, `ToolRun` et les métadonnées sérialisables. Redux conserve les registres légers, tandis que le service local `tools/tool-artifact-service.mjs` persiste les résultats récupérables par propriétaire et dossier. `/tools` expose maintenant un mode projet ou rapide, une santé des services, un journal d’opérations et un centre de résultats. Les outils restent exécutables seuls avec import direct ; aucun outil ne déclenche automatiquement un autre. Les sélections CapCut sont explicites et ne retombent plus sur un brouillon arbitraire. Capture, comparaison, voix, transitions, réutilisation et Motion publient leurs opérations ou résultats lorsqu’ils produisent une sortie.

## Prévention

Ne jamais déduire silencieusement un projet ou un brouillon. Un nouvel outil doit accepter un `ToolContext`, rester fonctionnel sans autre outil, conserver uniquement des métadonnées dans Redux et publier les fichiers ou rapports utiles dans le centre de résultats. Les recettes guidées peuvent orchestrer des `ToolRun`, mais ne doivent pas devenir une dépendance d’exécution. Maintenir un seul traitement CPU lourd et un verrou unique pour les écritures CapCut avant d’ajouter une file plus ambitieuse.

## Validation

- 40 contrats ciblés liés au contexte, à la navigation et au cockpit réussis.
- Suite applicative complète après mise à jour du contrat obsolète : 247/247 tests réussis.
- `pnpm run typecheck` réussi.
- ESLint ciblé réussi sans erreur ni avertissement sur les fichiers du cockpit.
- `pnpm run build` réussi avec les routes `/tools`, `/api/tools/artifacts`, `/api/tools/artifacts/:artifactId` et `/api/tools/health`.
- Le contrôle navigateur local reste limité par l’authentification de la build de production et le démarrage Vinext local ; aucun bypass d’authentification n’a été ajouté.

## Limites / risques

Le registre d’artefacts est actuellement un stockage local JSON protégé et borné ; il constitue un socle fiable pour la récupération mais pas encore une file distribuée. Le centre de résultats ne remplace pas la validation humaine des choix créatifs, des voix, des transitions, des droits et du contrôle visuel final. Les anciennes surfaces Studio restent présentes mais hors périmètre.
