# Index des projets de contenu

Registre local des dossiers et de leur correspondance avec Track Content Studio et CapCut. Les identifiants sont la référence; le titre exact sert de contrôle de liaison. Voir [`AGENTS.md`](./AGENTS.md) avant toute création ou synchronisation.

## État du registre — 2026-09-25

| Mesure | Résultat observé |
|---|---:|
| Dossiers-projets à la racine | 4 |
| Projets Studio dans la base D1 locale | 4 |
| Projets CapCut trouvés sur le PC | 22 |
| Dossiers dont la correspondance Studio est documentée | 4 |

La parité numérique locale est de 4 dossiers pour 4 projets Studio. Les correspondances des deux premiers dossiers ont été attribuées une seule fois par ordre de création Studio, car leurs fichiers étaient vides; cette convention de migration ne prouve pas un ancien lien. Les dossiers `00000003` et `00000004` ont été créés avec leur projet Studio et leur brouillon CapCut sous le même titre exact, puis les identifiants ont été relus dans les services locaux. Les projets CapCut non liés ne sont pas des dossiers-projets supplémentaires.

## Dossiers locaux

| Dossier | Titre de production | `projectId` Studio | `draftId` CapCut | État |
|---|---|---|---|---|
| [00000001](./00000001/Info.md) | `0911` | `projet-9c0ae5ab-eac6-471d-81e9-21118276d66e` | `37142454-396E-4d38-960E-1AC0D24A69F8` | Studio ↔ CapCut vérifiée; attribution du dossier faite selon la convention de migration |
| [00000002](./00000002/Info.md) | `2` | `projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952` | `DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84` | Studio ↔ CapCut vérifiée; attribution du dossier faite selon la convention de migration |
| [00000003](./00000003/Info.md) | `Maison dans la forêt` | `projet-5c3f3d60-6c94-4061-af22-78567e96cd5c` | `7900113B-A39C-40E1-9791-198FD3D29032` | Studio ↔ CapCut vérifiée; brouillon CapCut vide créé localement, puis projet Studio enregistré par le flux API local pris en charge |
| [00000004](./00000004/Info.md) | `Formation Codex — prise en main en 1 minute` | `projet-d68a16ea-7372-4d4e-aaef-eb17a6561668` | `FB9D2FFD-4FD3-48BF-8838-41C894F49AEA` | Studio ↔ CapCut vérifiée; création locale par script |

## Projets Studio et CapCut observés dans la base locale

| Titre Studio = titre CapCut | `projectId` Studio | `draftId` CapCut | État |
|---|---|---|---|
| `Formation Codex — prise en main en 1 minute` | `projet-d68a16ea-7372-4d4e-aaef-eb17a6561668` | `FB9D2FFD-4FD3-48BF-8838-41C894F49AEA` | Actif |
| `Maison dans la forêt` | `projet-5c3f3d60-6c94-4061-af22-78567e96cd5c` | `7900113B-A39C-40E1-9791-198FD3D29032` | Actif |
| `2` | `projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952` | `DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84` | Actif |
| `0911` | `projet-9c0ae5ab-eac6-471d-81e9-21118276d66e` | `37142454-396E-4d38-960E-1AC0D24A69F8` | Actif |

## Mise à jour

Après toute modification, vérifier que chaque dossier apparaît une seule fois ici, que son `Info.md` contient une liaison vérifiée et que les nombres de dossiers et de projets Studio concordent. Garder les projets archivés dans l’index avec leur état; ne pas supprimer leur dossier.

## Compteur de dossiers

- Dernier identifiant attribué : `00000004`
- Prochain identifiant : `00000005`

Calcul : `prochain = max(dernier identifiant attribué, plus grand identifiant de dossier existant) + 1`. Le compteur ne baisse jamais, même si un dossier manque; les numéros archivés restent réservés.
