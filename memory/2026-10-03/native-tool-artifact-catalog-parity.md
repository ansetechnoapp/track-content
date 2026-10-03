# Parité du catalogue de résultats d’outils dans Desktop et l’application web

## Faits observés

- `tools/tool-artifact-service.mjs` accepte 18 `toolId`; `native/track-content-desktop/src/tool_catalog.rs` déclare également ces 18 modules.
- Le test `tests/tool-artifact-catalog.test.mjs` comparait le service et le catalogue Rust, mais ne contrôlait pas le type partagé TypeScript ni les libellés des panneaux de résultats.
- `app/domain/tools-workspace.ts` ne déclarait que 15 valeurs dans `ToolId`. Les valeurs absentes étaient `scripts`, `dossiers` et `media`.
- `tools-result-center.tsx` et `tools-operations-panel.tsx` n’avaient pas de libellé pour ces trois modules. Le centre des résultats pouvait afficher un libellé vide pour un enregistrement de l’un de ces modules.

## Cause confirmée

La liste d’acceptation du service avait été étendue sans étendre le type consommé par l’interface ni ajouter les entrées aux deux tables de libellés. Le test existant ne comparait que les identifiants serveur et Rust; il laissait donc dériver silencieusement les contrats TypeScript et GUI.

## Résolution appliquée

- `ToolId` inclut maintenant les 18 identifiants.
- Les panneaux Opérations et Derniers résultats affichent les libellés `Scripts agents`, `Dossiers et prompts` et `Classification des médias`.
- La table de libellés de Derniers résultats est typée comme `Record<ToolArtifact["toolId"], string>` afin que tout nouvel identifiant manquant produise une erreur de type.
- Le test de catalogue compare désormais la liste service/Rust au type TypeScript et aux identifiants couverts par chaque table de libellés.

## Prévention à conserver

Toute modification du catalogue des outils doit garder les 18 identifiants alignés entre le service d’artefacts, le catalogue Rust, `ToolId` et les libellés GUI. Le contrat Node est le garde de dérive; le typage `Record` ajoute une seconde garde à la compilation pour le centre des résultats.

## Validation réalisée

- `pnpm exec node --test tests/tool-artifact-catalog.test.mjs` : 2/2 tests réussis, sous un bail du scheduler de 256 Mio et 1 thread CPU.
- `pnpm exec node --test tests/tools-cockpit-contract.test.mjs` : 7/7 tests réussis, sous un bail du scheduler de 256 Mio et 1 thread CPU; l’un d’eux confirme que les 18 cartes web `/tools` sont présentes exactement une fois dans les groupes du tableau de bord, dont Audio et Médias.
- `pnpm typecheck` : réussi, sous un bail du scheduler de 2 048 Mio et 2 threads CPU.
- Le paquet Desktop, les actions complètes des 18 modules et leur validation GUI ne sont pas couverts par cette correction.
