# Adoption du dossier stub `00000006` (« 0927 ») et conversion de ses légendes Pro

Date : 2026-09-27 · Domaine : registres Studio/CapCut, orchestrateur de dossiers, automatisation CapCut

## Faits observés

- `project/00000006/` existait avec un seul fichier, `Info.md`, portant le titre exact `0927` et aucun `projectId` ni `draftId`. `plan.md`, `Prompts.md` et `users.md` étaient absents; le dossier n’était pas dans la table des dossiers d’`Index.md`.
- `pnpm run project:dossiers -- audit` bloquait avec trois écarts : ligne d’`Index.md` manquante, `Info.md` sans les trois identifiants/titre, « Il existe plus de dossiers que de projets Studio ».
- `preview --title "0927"` échouait sur le même audit bloqué : aucune issue de reprise n’était prévue pour ce cas.
- Inventaire relu par les services locaux (port 8789, les deux services répondants) : 24 brouillons CapCut dont `0927` (`4BAA8E76-A93B-438a-9657-D2B1F4A18A4A`, chemin `…\com.lveditor.draft\0927`), aucun projet Studio sous ce titre, donc brouillon **non lié**. Processus CapCut : 0.
- Contenu réel du brouillon : canevas 1920 × 1080 (16:9), 30 i/s, schéma 360000, durée 1 155,933 s, **0 segment vidéo et 0 segment audio**, une piste de textes de 609 segments couvrant toute la timeline (21 442 caractères, style unique corps 80, blanc sur noir, centré 960 × 972).
- Pré-contrôle de conversion : `captionMaterialCount: 609`, `existingTrackId: ""`, `needsSimpleTextRepair: false`, `capcut.open: false`, `ready: true` → légendes Pro jamais converties.

## Cause confirmée

- Le précontrôle de `create` dans `tools/project-dossier-manager.mjs` ne connaissait qu’un seul cas de reprise : « un projet Studio unique sans dossier local » (`error === "1 projet(s) Studio n’ont pas encore de dossier local."`). Le cas inverse — un **dossier précréé sans projet Studio**, pourtant explicitement décrit dans `project/AGENTS.md` (« Si un dossier n’a pas de projet Studio… ») — n’avait pas de chemin, et l’`Info.md` précréé faisait en plus échouer la garde d’écriture (`existe déjà avec d’autres identifiants`).
- Conséquence : le flux canonique était inutilisable, ce qui invitait précisément au contournement interdit (écriture SQL ou JSON manuelle).
- Hasard de session vérifié : `tools/project-dossier-manager.mjs` a été réécrit plusieurs fois pendant l’intervention par un autre processus agent (fonction `index`, contrôle d’obsolescence de vue), laissant un instant des parenthèses déséquilibrées dans ma fonction `isRecoverableByCreate`. Les deux jeux de modifications ont coexisté sans collision de contenu; la syntaxe a été revérifiée à chaque passe (`node --check`).

## Résolution appliquée

- Contrat du gestionnaire corrigé (aucun contournement, aucune écriture directe) :
  - `isStubInfo(folder, title)` : un dossier est un stub reprise seulement si son titre est exactement demandé et qu’il ne porte **ni** `projectId` **ni** `draftId`;
  - `createPlan` attribue `localId` au dossier stub avant tout nouveau numéro et annonce la reprise (réutilisation du brouillon exact ou création d’un brouillon vide);
  - `isRecoverableByCreate` remplace la comparaison à une seule chaîne : ligne d’`Index.md` manquante, stub sans identifiants, « plus de dossiers que de projets », un projet Studio sans dossier, vue générée obsolète. Un écart d’identité (doublon, `draftId` déjà lié, titre divergent, dossier inattendu) reste bloquant;
  - la garde d’écriture n’initialise un `Info.md` existant que dans le cas stub; ailleurs elle échoue comme avant;
  - `preview` accepte ces écarts (lecture seule qui doit rester exploitable) et le tableau `writes` annonce le dossier réellement visé;
  - commande `index` documentée dans `project/AGENTS.md` (elle existait côté outil).
- Création canonique exécutée : `create --title "0927"` → `status: completed`, dossier `00000006`, `projectId` `projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d`, `draftId` `4BAA8E76-A93B-438a-9657-D2B1F4A18A4A` réutilisé, audit final `errors: []`, 6 dossiers ↔ 6 projets Studio, 24 brouillons, prochain `00000007`.
- Conversion automatique des légendes Pro effectuée comme l’exige `AGENTS.md` : `POST /api/capcut/caption-conversion/projects/<draftId>/apply` → opération `caption-conversion-8308ab9c-5895-4cbf-81b1-e81f30e41a70`, piste `Track Content · Textes standards · 19a3d8f5f3be` créée (609 segments), marqueurs Pro effacés, légendes sources masquées et conservées, miroirs synchronisés. Relecture : `existingTrackId` rempli, `needsSimpleTextRepair: false` → conversion appliquée, ne pas relancer.
- Documents du dossier complétés avec les faits relus, jamais inventés : `Info.md` (sujet observé, canevas observé, couverture temporelle, particularité « aucune piste média »), `plan.md` (état vérifié du brouillon, preuve de conversion, étapes 1a/1b cochées, cinq décisions ouvertes), `Prompts.md` (corpus de calage, carte narrative de 16 fenêtres horodatées lues dans la piste de textes, convention 12 prompts image / clip de 8 s, modes de réalisation à arbitrer). `users.md` reste vierge.
- Nouveau contrat de test : `tests/project-dossier-stub-adoption-contract.test.mjs` vérifie la reprise de stub **et** le maintien des gardes (liste fermée des écarts résorbables, `Info.md` à autres identifiants, brouillon déjà lié, titre en doublon).

## Prévention

- Un dossier apparu à la main n’est pas une raison de contourner `project.dossier-create` : corriger le contrat du gestionnaire, puis relancer `preview` et `create` avec le même titre exact.
- Ne jamais déduire qu’un brouillon CapCut est « vide » à sa seule présence dans l’inventaire : lire les compteurs de segments. `0927` porte 609 textes et zéro média, ce qui change entièrement le plan de montage possible.
- Traiter la conversion des légendes Pro comme une étape automatique de reprise, après pré-contrôle (`existingTrackId`, `needsSimpleTextRepair`, CapCut fermé), et ne pas la relancer une fois appliquée.
- Cette arborescence peut être modifiée par un autre agent en parallèle : vérifier la date d’écriture et `node --check` avant et après chaque passe sur un script partagé, et relire plutôt que supposer.
- Les durées/format d’un dossier restent « À préciser » tant que l’utilisateur n’a pas exposé son montage : ici le canevas observé est 16:9 alors que la convention de montage final du dépôt est le 9:16; l’écart est une décision, pas une correction automatique.

## Validation réalisée

- `node tools/project-dossier-manager.mjs audit` : `errors: []`, 6 dossiers ↔ 6 projets Studio, 24 brouillons CapCut, prochain `00000007`.
- `node tools/project-dossier-manager.mjs index` : `index-deja-a-jour`, `written: false`, écarts tolérés vides (idempotence de la vue confirmée après mes modifications de prose).
- `pnpm run typecheck` : `TSC_EXIT=0`. `pnpm run lint` : `LINT_EXIT=0`. `pnpm test` : 414 tests, 414 passés, 0 échec, `TEST_EXIT=0`.
- `node --test` ciblé : `project-dossier-stub-adoption-contract` + `project-type-view-contract` → 6/6.
- Relecture service de dossiers (port 8790) : `GET /api/project-dossiers` liste `00000006 | 0927`; `GET /api/project-dossiers/00000006` renvoie `Info.md`, `plan.md`, `Prompts.md`, `users.md` plus un `usersSha256` → documents consultables, copiables et téléchargeables depuis `/tools`.
- Réserve consignée : l’inspecteur `capcut_split.py` annonce `adapter: null` pour CapCut 9.5.0 (schéma 360000) et signale le bloquant « Aucun segment vidéo visible n’a été trouvé ». Ces faits sont lus en lecture seule uniquement; aucune écriture directe de brouillon n’a été tentée.
