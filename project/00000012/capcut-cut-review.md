# Vérification et correction des coupes CapCut

Projet : `Expérience avec une bouteille Mirinda`  
Source de comparaison : [source-analysis.md](./source-analysis.md)  
Manifeste appliqué : [capcut-cut-repair.json](./production/capcut-cut-repair.json)  
Date du contrôle : 2026-10-25

## Résultat

La correction est appliquée au brouillon CapCut 9.5.0 (30 i/s). L’inspection structurelle finale indique 143,233332 s, 10 pistes vidéo et 11 segments. Les miroirs de timeline sont synchronisés, sans erreur de validation; les clips se suivent sans trou dans la timeline. CapCut était fermé lors de l’écriture. Le contrôle porte sur la structure du projet et les timecodes analysés; aucune relecture visuelle finale dans l’interface CapCut n’a été effectuée.

| Piste | Source | Timeline | Repère |
|---:|---:|---:|---|
| 0 | 00:00.000–00:08.967 | 00:00.000–00:08.967 | — |
| 1 | 00:09.000–00:17.300 | 00:08.967–00:17.267 | Fin de l’essai à l’éponge |
| 2 | 00:17.300–00:20.367 | 00:17.267–00:20.333 | Début du ballon |
| 3 | 00:20.400–00:28.433 | 00:20.333–00:28.367 | — |
| 4 | 00:28.467–00:34.300 | 00:28.367–00:34.200 | — |
| 5 | 00:34.333–00:58.900 | 00:34.200–00:58.767 | — |
| 6 | 01:04.000–01:10.600 | 00:58.767–01:05.367 | Après la première plage retirée |
| 7 | 01:10.600–01:38.300 | 01:05.367–01:33.067 | — |
| 8A | 01:45.200–01:50.000 | 01:33.067–01:37.867 | Fin de l’essai avec la pochette |
| 8B | 01:50.000–02:25.367 | 01:37.867–02:13.233 | Début du plan avec la bouteille Mirinda |
| 9 | 02:25.367–02:35.367 | 02:13.233–02:23.233 | — |

## Décisions et coupes

- La piste de l’essai à l’éponge se termine à la transition `00:17.300`; la piste du ballon commence au même timecode. Cela préserve la fin du soulèvement de l’éponge et ferme le trou de deux frames présent dans l’ancienne timeline.
- La piste qui contenait deux objets est scindée à `01:50.000`, au début du plan centré sur la bouteille Mirinda.
- Les suppressions `00:58.900–01:04.000` et `01:38.300–01:45.200` sont conservées, conformément à la décision de l’utilisateur. Les intervalles source `00:58.900–01:04.000` et `01:38.300–01:45.200` restent absents de la timeline.
- Les autres repères déjà proches des changements visuels sont conservés; aucun décalage additionnel n’a été introduit.

## Sauvegarde et validation

L’application gérée a mis à jour les quatre miroirs de timeline et les deux métadonnées de durée ensemble. Sauvegarde préalable du brouillon : `C:\Users\kevin\Allproject\track_content\work\capcut-cut-repair\4F048783-0AEA-4825-B93A-A474CA3B9D4C\4fa344a7-5775-4e9d-ace6-0cfacc98b83b`.

- Le gestionnaire a confirmé le projet `projet-777d310e-93ff-4e7c-b546-838c5ce79553`, le brouillon `4F048783-0AEA-4825-B93A-A474CA3B9D4C` et le titre canonique.
- Inspection après écriture : `mirrors_in_sync: true`, `validation_errors: []`, durée 143,233332 s et 11 segments.
- Le précontrôle répété a répondu `already-applied` sans écriture, ce qui confirme l’idempotence du manifeste.
- `pnpm run project:registry-audit` rapporte `État: synchronisé`.
- Les 23 tests de l’adaptateur CapCut sont passés; la syntaxe Node et le JSON du manifeste/paquet ont aussi été contrôlés.
- Une première tentative avait été restaurée automatiquement après échec du contrôle de durée de l’inventaire. La résolution et la preuve de restauration sont consignées dans [la note opérationnelle](../../memory/2026-10-25/capcut-cut-repair-9-5-duration-metadata.md).
