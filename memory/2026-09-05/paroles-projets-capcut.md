# Bibliothèque CapCut de l’outil Paroles et humains — 5 septembre 2026

## Contexte

- Correction de la bibliothèque affichée sous « Repérer les paroles et les humains. ».
- Objectif : distinguer les vrais brouillons CapCut locaux des espaces de travail créés par cet outil et des écritures réalisées depuis cet outil.

## Symptôme observé

- La section nommée « Tous tes projets CapCut » affichait uniquement les espaces de travail du nettoyeur de paroles issus de `/api/speech/projects`.
- Elle ne représentait donc pas l’inventaire réel des brouillons CapCut découvert par la page Transitions.
- La sélection d’un brouillon CapCut existant n’était pas proposée directement dans cette bibliothèque.

## Cause confirmée

- Le composant `app/components/capcut-speech-studio.tsx` utilisait la liste des projets vidéo du service speech comme source unique.
- L’inventaire réel est fourni séparément par `/api/capcut/control/projects`, qui réutilise `discoverCapcutProjects()` et les dossiers CapCut locaux.
- Les résumés des espaces speech ne retournaient pas encore de métadonnées minimales sur l’origine de la fiche ni sur les opérations CapCut vérifiées depuis la page.

## Résolution

- La bibliothèque charge maintenant l’inventaire CapCut réel depuis `/api/capcut/control/projects`.
- Les espaces de travail créés depuis la page restent listés dans un groupe séparé, sans être présentés comme des brouillons CapCut.
- Chaque brouillon réel peut être sélectionné directement ; son chemin est injecté dans la destination CapCut et le contrôle préalable devient disponible après analyse.
- Les brouillons réels liés à un espace de cette page reçoivent le badge `LIÉ À CETTE PAGE`.
- Les brouillons ayant reçu une écriture CapCut vérifiée reçoivent le badge `MODIFIÉ ICI` et apparaissent aussi dans le groupe historique dédié.
- `tools/speech-removal-server.mjs` expose dans les résumés les champs `createdFromSpeechTool`, `capcutOperationCount`, `capcutLastOperationAt` et `capcutLastOperationMode`.
- Les libellés « Nouvel espace », « Espace de travail » et « Nom de l’espace » évitent la confusion avec un brouillon CapCut.

## Prévention

- Ne jamais alimenter « Tous les projets CapCut » avec les fiches de travail speech seules.
- Pour l’inventaire des brouillons réels, réutiliser `discoverCapcutProjects()` via `/api/capcut/control/projects`.
- Conserver trois catégories visibles : CapCut réel détecté, espace créé depuis cette page et modification écrite depuis cette page.
- Une association à cette page doit reposer sur le chemin CapCut normalisé ; ne pas déduire une association uniquement à partir d’un nom de fichier ambigu.
- Une modification ne doit être marquée qu’après une entrée d’historique `apply` au statut `verified`.

## Validation

- Instance fraîche du service speech : 9 brouillons CapCut réels détectés et 6 espaces speech retournés avec les nouvelles métadonnées.
- Navigateur local : la page affiche les 9 brouillons réels, les 6 espaces séparés et les trois catégories ; la sélection d’un brouillon renseigne le chemin CapCut et affiche le bouton de contrôle préalable.
- `pnpm typecheck` : réussi.
- ESLint ciblé sur `app/components/capcut-speech-studio.tsx` : réussi.
- `pnpm build` : réussi.
- `pnpm test` : 133 tests réussis.
- Contrat speech CapCut ciblé : 3 tests réussis.

## Limites / risques

- Un brouillon CapCut n’est marqué comme lié à cette page qu’après qu’un chemin réel a été enregistré par le preflight ; les anciennes fiches dont le chemin est absent ou obsolète restent volontairement non liées.
- La création depuis cette page crée un espace de travail speech local ; elle ne fabrique pas automatiquement un nouveau brouillon CapCut. La sélection d’un brouillon CapCut existant et son écriture restent protégées par le preflight et les garde-fous locaux.
