# Versions des exécutions navigateur conservées à l’import

## Faits observés

- L’import navigateur de Desktop repère les exécutions déjà présentes par `operation_id`.
- L’ancienne branche considérait une opération réutilisable dès que `project_id` et `tool_id` correspondaient; elle retournait alors un succès sans comparer ni mettre à jour statut, sorties, réglages ou `updatedAt`.
- Le web garde le même `operationId` pendant l’évolution d’un run et réécrit les runs dans `track-content:tools-state:v1`; des exports différents peuvent donc contenir plusieurs versions d’une opération.

## Cause confirmée

L’identifiant de run servait à la fois de clé d’identité et de preuve d’égalité. Il identifie la même exécution, mais ne prouve pas que deux snapshots de cette exécution ont le même contenu.

## Résolution appliquée

- L’import calcule une empreinte du JSON complet du run.
- `outputs_json` conserve l’export courant sous `_browser_import` avec son empreinte, celle de l’archive source et la liste des versions antérieures.
- Un export strictement identique, courant ou déjà archivé, est un replay sans écriture.
- Pour un run divergent lié au même projet et outil, l’import ne fait avancer la version courante que si les deux `updatedAt` sont des horodatages UTC valides et que l’entrant est strictement plus récent. Il conserve l’autre version dans `previous_versions`. Si l’une des dates manque, est illisible ou à égalité, la version courante reste sélectionnée et l’entrant est archivé comme conflit.
- Les collisions de projet ou d’outil restent bloquées; l’archive navigateur brute et le compteur bloqué restent disponibles.
- Le reçu distingue les runs importés, les replays et les conflits/versionnements conservés.

## Prévention

Ne pas conclure à l’égalité d’un run depuis son seul identifiant ou sa portée projet/outil. Pour tout nouvel import de données évolutives, comparer l’empreinte de la charge et garder une représentation lisible de chaque version avant de faire avancer la version courante.

## Validation réalisée

- Ajout de tests source couvrant le rejeu identique dans une archive dont l’enveloppe a changé, l’arrivée d’une version plus récente, le rejeu d’une version déjà archivée et l’import d’une version plus ancienne sans régression de l’état courant.
- `git diff --check` ciblé passe.
- Aucun test ni Cargo n’a été exécuté, conformément à la consigne : le bail Cargo est détenu ailleurs.
