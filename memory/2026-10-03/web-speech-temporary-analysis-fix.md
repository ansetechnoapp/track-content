# Correction de l’analyse Paroles sur vidéo importée

## Faits observés

- Dans `app/components/capcut-speech-studio.tsx`, sélectionner un fichier efface le `draftId` CapCut et crée une `analysisSession` temporaire.
- Le bouton d’analyse était accessible pour cette session, et le composant possédait déjà une requête vers `/api/capcut/control/analysis-sessions/:id/analyze`.
- La garde initiale de `analyzeSpeech()` exigeait pourtant à la fois `studioProjectId` et `projectId`; elle retournait donc avant la requête de session. Un projet Studio actif reste requis pour enregistrer le résultat, mais un brouillon CapCut n’est pas requis pour analyser une session temporaire.
- Le type `ToolContext` requiert `draftId: string`; Vectorize utilise déjà une chaîne vide pour une exécution sans brouillon CapCut.

## Cause confirmée

La validation confondait l’identifiant du projet Studio, destination obligatoire du rapport, et le `draftId` CapCut, qui est absent pendant l’analyse d’une vidéo temporairement importée. Le chemin de requête de session existait, mais était rendu inaccessible par la première garde.

## Résolution appliquée

- La garde du composant exige maintenant le projet Studio actif, puis exige soit un brouillon, soit une session temporaire. La voie brouillon exige toujours un média explicitement sélectionné.
- Le choix de route et la construction du corps HTTP sont isolés dans `app/lib/speech-analysis-request.ts`. Les tests simulent `fetch` et vérifient séparément la session temporaire et le parcours CapCut existant.
- Pour le reçu d’opération d’une session sans brouillon, `draftId` prend le sentinelle vide déjà utilisé par Vectorize; l’identifiant de session est conservé dans les empreintes d’entrée.

## Prévention

Garder `projectId` (projet Studio) et `draftId` (brouillon CapCut) séparés dans les gardes, les reçus d’opération et les requêtes. Tester le parcours temporaire sans `draftId` en plus du parcours d’un brouillon avec `mediaId`.

## Validation

- `pnpm exec node --experimental-strip-types --test tests/speech-automation-contract.test.mjs` : 7 tests réussis, 0 échec, 0 ignoré.
- `pnpm typecheck` : réussi après correction du `draftId` nullable détecté au premier passage.
- Limite restante : ce correctif répare la route Web existante. L’import temporaire → analyse → création différée de brouillon n’est pas encore implémenté dans Desktop; cette parité reste ouverte.
