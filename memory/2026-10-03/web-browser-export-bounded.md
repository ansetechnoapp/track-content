# Export navigateur borné avant sérialisation — 2026-10-03

## Cause confirmée

L’export `/tools` lisait chaque object store avec `getAllKeys()` et `getAll()` puis gardait toutes les valeurs en mémoire. Il construisait ensuite les valeurs sérialisées, les chaînes base64, le JSON complet et le `Blob` final avant de vérifier la limite de 512 Mio. Une archive qui dépassait la limite pouvait donc provoquer les allocations coûteuses avant d’être refusée.

L’exporteur existe déjà : le composant [tools-browser-storage-export.tsx](../../app/components/tools-browser-storage-export.tsx) propose le téléchargement `track-content-browser-export-*.json` dans la page `/tools`; il n’existe pas d’appel CLI ou API à cet exporteur. L’audit des profils locaux n’a trouvé ni archive déjà téléchargée ni IndexedDB Track Content exploitable. Aucun export réel n’a été lancé.

## Correction appliquée

- Remplacement des appels `getAllKeys()`/`getAll()` par des curseurs dans une transaction `readonly` unique par base; les entrées gardent l’ordre des clés du curseur.
- Ajout d’une estimation incrémentale de la taille JSON qui comprend localStorage, les métadonnées base/store et les lignes, en particulier la longueur base64 projetée des `Blob`, `File`, buffers et vues.
- Le contrôle des chaînes suit la représentation exacte de `JSON.stringify` pour les cinq échappements courts (`\b`, `\t`, `\n`, `\f`, `\r`), les autres contrôles, les paires UTF-16 et les caractères Unicode; cela évite un faux rejet près du plafond.
- Chaque ligne est refusée avant `arrayBuffer()` ou l’encodage base64 si l’estimation dépasse 512 Mio. Le JSON final reçoit un contrôle UTF-8 avant la construction du `Blob`, puis la taille réelle du `Blob` reste contrôlée comme dernière garde.
- Le format d’archive version 1, les noms de propriétés et les métadonnées restent identiques pour les exports acceptés.

## Validation

- `pnpm exec node --experimental-strip-types --test tests/browser-storage-export.test.ts` : 7/7 réussis, dont l’égalité de l’estimation JSON aux octets `TextEncoder(JSON.stringify(...))`, l’archive normale, l’ordre/transaction `readonly` et un `Blob` synthétique de 402 Mio refusé avant toute lecture binaire et avant le constructeur du `Blob` final.
- ESLint ciblé sur `browser-storage-export.ts` et `browser-storage-export.test.ts` : réussi.
- `pnpm exec tsc --noEmit` : réussi.
- Validation finale des tests, ESLint et typecheck exécutée sous bail `light`, 3072 Mio, 1 thread, verrou `track-content:browser-storage-export-validation`; `git diff --check` passe sous le même bail et le scheduler ne garde ensuite aucun bail actif.
- Deux premières enveloppes Node inline ont échoué avant leur vérification à cause des guillemets consommés par PowerShell lors du passage `node -e`. Les vérifications ont été reprises depuis des fichiers `.mjs` temporaires; `git diff --check` a ensuite été lancé directement depuis le runner, sans `node -e`. Un premier `tsc` a aussi été démarré une fois sans bail; le contrôle complet a été répété et réussi sous le bail requis.
- La revue croisée QA a repéré la surestimation des cinq échappements courts; la formule a été corrigée et son test de parité ajouté avant la validation finale.

## Prévention et limites

- Pour tout export séquentiel, estimer et vérifier la taille avant de convertir les valeurs binaires et avant de créer l’archive finale.
- Le contrôle utilise des fixtures synthétiques; il n’atteste pas l’accès aux données d’un ancien profil navigateur. L’exporteur reste déclenchable uniquement depuis `/tools` dans un profil où Track Content a réellement stocké ces données.
- Le snapshot D1 local fournit un chemin de récupération différent avec un aperçu Desktop déjà réalisé. Aucun import D1 ou browser n’a été appliqué par cette correction.

## Proposition de ligne pour `memory/index.md`

`- 2026-10-03 — [Export navigateur borné avant sérialisation](2026-10-03/web-browser-export-bounded.md) : lectures IndexedDB par curseurs et estimation avant base64/Blob; test 6/6, ESLint ciblé et typecheck passent sous bail. Le bouton export n’existe que dans `/tools`; aucun export réel n’a été trouvé ou produit.`
