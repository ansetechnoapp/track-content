# Portes de validation remises au vert — 27 septembre 2026

## Contexte

Après la mise en place du type de contenu comme vue (`content-type-is-a-view-not-a-folder.md`), l’utilisateur a demandé « audit + correction en cas d’erreur ». Quatre familles de défauts ont été trouvées, toutes antérieures à cette session et issues des refactors d’autres sessions (fusion `espace-editorial`, dashboard `/tools`, chaîne overlay).

## Faits observés

- Audit du registre : vert dès le premier passage (`errors: []`, 5 ↔ 5, 23 brouillons, prochain `00000006`).
- `node --test tests/*.test.mjs` : 330 tests, **2 échecs**.
  - `tests/speech-remover-contract.test.mjs` exigeait `aperçu éditorial` dans le `README.md` racine ; la phrase est devenue « Le MP4 est un aperçu » lors de la réécriture du README (règle « CapCut seul éditeur », suppression de Kdenlive).
  - `tests/studio-navigation-contract.test.mjs` exigeait `aria-label={(hasProject ? "Ouvrir " : "Configurer ") + item.label}` ; `unified-studio-shell.tsx` n’a **aucun diff vs HEAD** et utilise `usable` (= `hasProject || standalone`, pour que l’outil « Dossiers » s’ouvre sans projet).
- `tsc --noEmit` : 4 erreurs `TS2339` (`fps`, `width`, `height` introuvables) dans `remotion/overlay-illustrations-index.tsx`, cause : le type de props du conteneur était **dupliqué** dans `OverlayIllustrationsComposition.tsx` (annotation inline `{ scenes, sceneIndex }`) et dans le fichier d’entrée, donc désynchronisé.
- `eslint app tools tests` : 7 erreurs — 5 variables mortes (`copyFile`, `stat`, `inside` dans `render-overlay-illustrations.mjs` ; `nested` dans `capcut-overlay-insert.mjs` ; `category` dans `project-dossier-manager.mjs`) et 2 `react-hooks/set-state-in-effect` dans `project-dossier-panel.tsx`.
- Faute de frappe réelle dans le `README.md` racine : « matière éditoriale , » (espace avant la virgule).

## Cause confirmée

Aucun de ces échecs n’est une régression de comportement : ce sont des **contrats qui n’ont pas suivi la source** et du code mort laissé par des sessions antérieures. Le cas `hasProject` → `usable` est particulièrement révélateur : le code est correct depuis un commit déjà intégré (l’`aria-label` doit décrire le bouton réellement cliquable), seule la garde textuelle du test avait gelé l’ancienne forme. Le `tsc` du dépôt peut donc être cassé tout en ayant un `git status` propre sur le fichier fautif — la contre-vérification utile est `git diff HEAD -- <fichier>`, pas seulement « mes fichiers à moi ».

## Résolution appliquée

- `tests/speech-remover-contract.test.mjs` : assertion remplacée par deux guards qui disent la même intention avec les mots d’aujourd’hui (`/Le MP4 est un aperçu/` + `/espace-editorial/`) ; aucune assertion supprimée sans remplacement.
- `tests/studio-navigation-contract.test.mjs` : patron mis à jour sur `usable`, conforme à la source et à l’accessibilité réelle.
- `remotion/OverlayIllustrationsComposition.tsx` : le composant **possède** désormais `export type OverlayRenderProps` (scène + canevas) documenté ; `overlay-illustrations-index.tsx` l’importe au lieu de le redéclarer. Type uniquement, zéro changement de comportement (le renderer passait déjà `fps`/`width`/`height` en `inputProps`).
- Code mort retiré : imports `copyFile`/`stat`, `const nested`, `const category`. Vérification préalable : `category` était un reliquat figé (« architecture / construction ») que `metadata.category` — option officielle du CLI et champ Studio `niche` — rendait contraire à la règle « ne pas figer un projet dans un outil générique » ; `inside()` n’avait rien à protéger (identifiant validé par `^\d{8,}$`, nom de fichier construit localement, aucun chemin issu du manifeste).
- `app/components/project-dossier-panel.tsx` : les deux effets suivent l’idiome déjà en place dans `capcut-control-room.tsx` (`window.setTimeout(…, 0)` + `clearTimeout` au nettoyage), sans `eslint-disable` ni contournement de garde ; l’annulation `cancelled` est conservée.
- `README.md` : virgule corrigée.

## Prévention à conserver

- Toute réécriture de documentation surveillée par un contrat (README, `AGENTS.md`) impose de relire les tests qui assertent sur ce texte ; sinon le test devient un gardien de libellé mort.
- Avant de « corriger » un test qui échoue, trancher par `git diff HEAD -- <source>` : source engagée + test rouge ⇒ le test est périmé ; source modifiée + test rouge ⇒ la source a régressé. Ne jamais relâcher une garde sans la remplacer par une affirmation équivalente.
- Ne pas masquer une règle lint par un commentaire `disable` : réutiliser l’idiome local validé (`setTimeout(…, 0)` pour l’effet qui déclenche un fetch).
- Un type de props ne doit exister qu’à un seul endroit ; la duplication composant/entrée est la cause directe de `TS2339` fantômes.
- `pnpm` reste interdit par le sandbox : `node node_modules/typescript/bin/tsc --noEmit`, `node node_modules/eslint/bin/eslint.js app tools tests`, `node --test-concurrency=1 --experimental-strip-types --test tests/*.test.mjs`, et vérifier `$LASTEXITCODE` (un pipeline `Select-String` peut masquer le code de sortie).

## Validation réalisée

- `node tools/project-dossier-manager.mjs audit` : `errors: []`, `checkedAt 2026-09-27T14:36Z`, 5 dossiers ↔ 5 projets Studio ↔ 23 brouillons CapCut, prochain `00000006`.
- `node --test tests/*.test.mjs` : **330/330** (328 + les 2 remis au vert).
- `tsc --noEmit` : `TSC_EXIT=0` (4 erreurs → 0).
- `eslint app tools tests` : `LINT_EXIT=0` (7 erreurs → 0).
