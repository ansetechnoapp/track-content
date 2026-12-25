# Index des projets de contenu

Registre local des dossiers et de leur correspondance avec Track Content Studio et CapCut. Les identifiants sont la référence; le titre exact sert de contrôle de liaison. Voir [`AGENTS.md`](./AGENTS.md) avant toute création ou synchronisation.

Le classement par type de contenu est une **vue calculée** de ce registre : l'autorité du type est le champ `Type de contenu` du projet Studio, recopié dans chaque `Info.md`. Aucun dossier-projet n'est déplacé, renommé ou regroupé physiquement selon son type; les dossiers restent des identifiants numériques immuables à la racine. Les paragraphes qui suivent sont rédigés à la main ; tout le reste de la page est généré par `tools/project-dossier-manager.mjs`.

## État du registre — 2026-12-21

| Mesure | Résultat observé |
|---|---:|
| Dossiers-projets à la racine | 20 |
| Projets Studio dans la base D1 locale | 16 |
| Projets CapCut trouvés sur le PC | 36 |
| Dossiers dont la correspondance Studio est documentée | 20 |
| Dossiers avec un brouillon CapCut lié | 13 |
| Dossiers dont le type de contenu est confirmé | 7 |

La note de migration ci-dessous décrit l’état historique des six premiers dossiers; elle ne remplace pas les mesures actuelles du tableau. Les correspondances des deux premiers dossiers avaient été attribuées une seule fois par ordre de création Studio, car leurs fichiers étaient vides; cette convention de migration ne prouve pas un ancien lien. Les dossiers `00000003` et `00000004` ont été créés avec leur projet Studio et leur brouillon CapCut sous le même titre exact, puis les identifiants ont été relus dans les services locaux. Le 26 septembre 2026, l’audit a confirmé 5 dossiers ↔ 5 projets Studio sans erreur.

Le 27 septembre 2026, la relecture en direct des services locaux a confirmé la parité et deux faits supplémentaires : le projet Studio `Formation Codex — prise en main en 1 minute` est **archivé** dans D1 (sa ligne « Projets Studio » le indiquait « Actif » avant correction), et les types de contenu déclarés dans les `Info.md` étaient du texte libre plutôt que les valeurs de la typologie. Les types de `00000003` et `00000004` ont été normalisés par `tools/project-content-type-reconcile.mjs` (écriture Studio via l’API locale, puis relecture), les descriptions libres d’origine étant conservées sur la ligne « Sujet confirmé », sans perte de contenu. `00000005` porte un type personnalisé déjà conforme des deux côtés. `00000002` a été classé « Transformation avant / après » sur preuve lue dans son brouillon CapCut (99,3 s tirées d’une seule vidéo source de chantier, 82 segments, aucune piste de texte ni d’audio), et `00000001` reste volontairement non classé : son honnête étiquette est un type personnalisé que seul le navigateur peut déclarer dans Studio (voir son `Info.md`), comme `00000006` faute d’information. Les projets CapCut non liés ne sont pas des dossiers-projets supplémentaires.

Le dossier `00000006` (titre `0927`) est apparu le 27 septembre 2026 vers 15:55 (heure locale), créé à la main sans identifiants de liaison. Il a été adopté le même jour vers 16:10 par `pnpm run project:dossiers -- create --title "0927"` : brouillon CapCut exact préexistant et non lié réutilisé (`4BAA8E76-…`), projet Studio créé et lié (`projet-7ff0f8c8-…`), fichiers de base initialisés, aucune écriture manuelle dans D1 ni dans les tables d’`Index.md`. L’audit qui a suivi est vert : 6 dossiers ↔ 6 projets Studio, `errors: []`.

Les tables « Dossiers locaux », « Répertoire par type », « Projets Studio et CapCut observés dans la base locale », les mesures ci-dessus et les deux identifiants du compteur sont **régénérés** : après un changement de type, lancer `pnpm run project:dossiers -- index` (l’audit refuse désormais une vue obsolète).

## Dossiers locaux

| Dossier | Titre de production | Type de contenu | `projectId` Studio | `draftId` CapCut | État |
|---|---|---|---|---|---|
| [00000001](./00000001/Info.md) | `0911` | Non classé | `projet-9c0ae5ab-eac6-471d-81e9-21118276d66e` | `37142454-396E-4d38-960E-1AC0D24A69F8` | Studio ↔ CapCut vérifiée; attribution du dossier faite selon la convention de migration |
| [00000002](./00000002/Info.md) | `La discipline bat la motivation` | Transformation avant / après | `projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952` | `DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84` | Studio ↔ CapCut vérifiée au titre exact; identifiants conservés, attribution du dossier faite selon la convention de migration |
| [00000003](./00000003/Info.md) | `Maison dans la forêt` | Transformation avant / après | `projet-5c3f3d60-6c94-4061-af22-78567e96cd5c` | `7900113B-A39C-40E1-9791-198FD3D29032` | titre exact corrigé sur demande explicite; projectId/draftId conservés, inventaire CapCut et Studio/D1 concordants. Les pistes et médias sont inchangés. |
| [00000004](./00000004/Info.md) | `Formation Codex — prise en main en 1 minute` | Tutoriel | `projet-d68a16ea-7372-4d4e-aaef-eb17a6561668` | `FB9D2FFD-4FD3-48BF-8838-41C894F49AEA` | Studio archivé/D1 confirme l’archivage; le brouillon CapCut est absent de l’inventaire local au 2026-10-04. Identité conservée, aucun brouillon de remplacement créé; remplacement en attente d’une décision explicite. |
| [00000005](./00000005/Info.md) | `0925` | Vidéo explainer avec illustrations et animations synchronisées au discours | `projet-2152ed50-75a9-479e-91f4-1517190770c9` | `AC58AB6D-0E56-48b5-AF45-E4E7A58BF8CD` | Studio ↔ CapCut vérifiée; brouillon CapCut exact préexistant réutilisé |
| [00000006](./00000006/Info.md) | `0927` | Réaction documentée | `projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d` | `4BAA8E76-A93B-438a-9657-D2B1F4A18A4A` | Studio ↔ CapCut vérifiée; brouillon CapCut exact préexistant réutilisé |
| [00000007](./00000007/Info.md) | `Le buffet du raton laveur` | Non classé | `projet-ca9c7ef9-bc08-4380-8806-57d02259d6b6` | `B9F6C8CE-CD4E-4660-96E1-27EC142AA80F` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000008](./00000008/Info.md) | `A calm product promo animation for Claude- a Fable 5.5 video` | Non classé | `projet-7364f9b0-7114-43cd-87ce-2e768c5039eb` | `297D66A0-CA21-447D-818A-5EA881DC02EB` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000009](./00000009/Info.md) | `Une minute pour commencer` | Non classé | `projet-3f424433-6d23-4ac7-8b78-56d34be295d7` | `94D1C057-99FA-46FE-BF50-E5D052FBC705` | les `projectId` et `draftId` canoniques ont été conservés; l’audit du registre du 2026-10-12 confirme la synchronisation globale et `projects list` indique `verified: true`. |
| [00000010](./00000010/Info.md) | `Le poisson qui produit de la foudre` | Non classé | `projet-caa5e6a8-846d-4cde-973d-711446f8faae` | `9D0FD859-5389-488C-A0AE-F95CBC786442` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000011](./00000011/Info.md) | `Une minute pour prendre soin de soi` | Non classé | `projet-06f032ea-6442-4af3-a2f4-1b32d7269746` | `D168F97A-4F41-4FC4-ACD2-04D873B8D806` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000012](./00000012/Info.md) | `Expérience avec une bouteille Mirinda` | Non classé | `projet-777d310e-93ff-4e7c-b546-838c5ce79553` | `4F048783-0AEA-4825-B93A-A474CA3B9D4C` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000013](./00000013/Info.md) | `Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi` | Non classé | `projet-f51d50ce-4c24-470f-b11e-9aeceff8e95f` | `65883386-9ACC-498E-9364-946278D1B06F` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000014](./00000014/Info.md) | `60 secondes pour commencer` | Non classé | `projet-33d9a771-485a-485a-ad2b-e2cfff921104` | `6B51DAEF-6F73-4014-9145-EA874FA6C492` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000015](./00000015/Info.md) | `Les mots prennent le rythme` | Démonstration | `projet-67646b26-ebf9-4cc2-8572-e635d36b6073` | `223E5020-29C4-4913-9620-855C86DB224A` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000016](./00000016/Info.md) | `L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile` | Récit documentaire | `projet-93c33ff9-7199-4c6b-9bac-4342b2502069` | `0A6785C7-AD27-4875-83E4-18B98475B878` | Studio ↔ CapCut vérifiée; création locale par script |
| [00000017](./00000017/Info.md) | `EP01 — ASML : Le monopole invisible de l'IA` | Non classé | `projet-495c77b5-9bb0-400f-a755-23a2c328536b` | `À renseigner` | Natif Desktop (création locale Rust) |
| [00000018](./00000018/Info.md) | `EP01 — Stuxnet : L'arme numérique sans Internet` | Non classé | `projet-e791b6da-d0f4-4677-b8a7-f424e6417768` | `À renseigner` | Natif Desktop (création locale Rust) |
| [00000019](./00000019/Info.md) | `EP01 — Les câbles sous-marins : L'artère d'Internet` | Non classé | `projet-e05858f6-d400-4223-a048-acde7c298b17` | `À renseigner` | Natif Desktop (création locale Rust) |
| [00000020](./00000020/Info.md) | `EP01 — BenchLab : n8n vs Make vs Zapier` | Non classé | `projet-7bac5dc2-caf7-4bd8-9f8e-3fabab83de38` | `À renseigner` | Natif Desktop (création locale Rust) |

## Répertoire par type

Vue générée à partir de la colonne « Type de contenu » ci-dessus; elle n’implique aucun déplacement de dossier.

| Type de contenu | Statut | Dossiers |
|---|---|---|
| Démonstration |  | [00000015](./00000015/Info.md) |
| Réaction documentée |  | [00000006](./00000006/Info.md) |
| Récit documentaire |  | [00000016](./00000016/Info.md) |
| Transformation avant / après |  | [00000002](./00000002/Info.md), [00000003](./00000003/Info.md) |
| Tutoriel |  | [00000004](./00000004/Info.md) |
| Vidéo explainer avec illustrations et animations synchronisées au discours |  | [00000005](./00000005/Info.md) |
| Non classés | type à confirmer | [00000001](./00000001/Info.md), [00000007](./00000007/Info.md), [00000008](./00000008/Info.md), [00000009](./00000009/Info.md), [00000010](./00000010/Info.md), [00000011](./00000011/Info.md), [00000012](./00000012/Info.md), [00000013](./00000013/Info.md), [00000014](./00000014/Info.md), [00000017](./00000017/Info.md), [00000018](./00000018/Info.md), [00000019](./00000019/Info.md), [00000020](./00000020/Info.md) |

## Projets Studio et CapCut observés dans la base locale

| Titre Studio = titre CapCut | `projectId` Studio | `draftId` CapCut | État |
|---|---|---|---|
| `0911` | `projet-9c0ae5ab-eac6-471d-81e9-21118276d66e` | `37142454-396E-4d38-960E-1AC0D24A69F8` | Actif |
| `0925` | `projet-2152ed50-75a9-479e-91f4-1517190770c9` | `AC58AB6D-0E56-48b5-AF45-E4E7A58BF8CD` | Actif |
| `0927` | `projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d` | `4BAA8E76-A93B-438a-9657-D2B1F4A18A4A` | Actif |
| `60 secondes pour commencer` | `projet-33d9a771-485a-485a-ad2b-e2cfff921104` | `6B51DAEF-6F73-4014-9145-EA874FA6C492` | Actif |
| `A calm product promo animation for Claude- a Fable 5.5 video` | `projet-7364f9b0-7114-43cd-87ce-2e768c5039eb` | `297D66A0-CA21-447D-818A-5EA881DC02EB` | Actif |
| `Expérience avec une bouteille Mirinda` | `projet-777d310e-93ff-4e7c-b546-838c5ce79553` | `4F048783-0AEA-4825-B93A-A474CA3B9D4C` | Actif |
| `Formation Codex — prise en main en 1 minute` | `projet-d68a16ea-7372-4d4e-aaef-eb17a6561668` | `FB9D2FFD-4FD3-48BF-8838-41C894F49AEA` | Archivé |
| `L'énigme de Chevaline : 8 minutes, 25 douilles, 0 mobile` | `projet-93c33ff9-7199-4c6b-9bac-4342b2502069` | `0A6785C7-AD27-4875-83E4-18B98475B878` | Actif |
| `La discipline bat la motivation` | `projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952` | `DED06DD1-9616-4ac0-AB0B-E3DDF4A78D84` | Actif |
| `Le buffet du raton laveur` | `projet-ca9c7ef9-bc08-4380-8806-57d02259d6b6` | `B9F6C8CE-CD4E-4660-96E1-27EC142AA80F` | Actif |
| `Le poisson qui produit de la foudre` | `projet-caa5e6a8-846d-4cde-973d-711446f8faae` | `9D0FD859-5389-488C-A0AE-F95CBC786442` | Actif |
| `Les mots prennent le rythme` | `projet-67646b26-ebf9-4cc2-8572-e635d36b6073` | `223E5020-29C4-4913-9620-855C86DB224A` | Actif |
| `Maison dans la forêt` | `projet-5c3f3d60-6c94-4061-af22-78567e96cd5c` | `7900113B-A39C-40E1-9791-198FD3D29032` | Actif |
| `Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi` | `projet-f51d50ce-4c24-470f-b11e-9aeceff8e95f` | `65883386-9ACC-498E-9364-946278D1B06F` | Actif |
| `Une minute pour commencer` | `projet-3f424433-6d23-4ac7-8b78-56d34be295d7` | `94D1C057-99FA-46FE-BF50-E5D052FBC705` | Actif |
| `Une minute pour prendre soin de soi` | `projet-06f032ea-6442-4af3-a2f4-1b32d7269746` | `D168F97A-4F41-4FC4-ACD2-04D873B8D806` | Actif |

## Mise à jour

Après toute modification, vérifier que chaque dossier apparaît une seule fois ici, que son `Info.md` contient une liaison vérifiée et que les nombres de dossiers et de projets Studio concordent. Garder les projets archivés dans l’index avec leur état; ne pas supprimer leur dossier. La colonne « Type de contenu » et le « Répertoire par type » sont régénérés par le gestionnaire de dossiers à partir des `Info.md` : ne pas les tenir à la main après un changement de type, lancer `pnpm run project:dossiers -- audit` puis `node tools/project-content-type-reconcile.mjs`.

## Compteur de dossiers

- Dernier identifiant attribué : `00000020`
- Prochain identifiant : `00000021`

Calcul : `prochain = max(dernier identifiant attribué, plus grand identifiant de dossier existant) + 1`. Le compteur ne baisse jamais, même si un dossier manque; les numéros archivés restent réservés.

## Préparation éditoriale et dossier historique

- Le fichier de référence [`TYPOLOGIE_CONTENU_VIDEO.md`](./TYPOLOGIE_CONTENU_VIDEO.md) (typologie du contenu vidéo vérifiée dans `app/domain/` le 27 septembre 2026) est documenté à la racine sur demande explicite de l’utilisateur, aux côtés de `AGENTS.md` et `Index.md`. Ce n’est ni un dossier-projet ni un livrable de production ; il ne compte pas dans la parité du registre.

- L’espace éditorial en amont, fusionné sous [`espace-editorial/`](./espace-editorial/README.md) le 27 septembre 2026 (ex-`ESPACE_CONTENU/` à la racine du dépôt), reste distinct du registre : ses idées, recherches et scripts pointent vers le dossier de production lorsqu’un projet est confirmé et ne comptent pas comme dossiers-projets.
- L’ancien dossier [`espace-editorial/PROJECT/0001`](./espace-editorial/PROJECT/0001/00_FICHE_PRODUCTION.md) porte le titre exact `Le buffet du raton laveur` et est relié au dossier canonique [`00000007`](./00000007/Info.md). L’aperçu a confirmé zéro projet Studio et zéro brouillon CapCut existants à ce titre; la paire a ensuite été créée par `project:dossiers` et l’audit a confirmé 7 dossiers ↔ 7 projets Studio, zéro erreur.
- Les sources de `PROJECT/0001` restent dans l’espace éditorial comme archives non modifiées. Elles contiennent deux directions incompatibles (test muet de 10 secondes et narration de 67 secondes); le plan du dossier `00000007` garde cette décision ouverte et relie les sources sans les confondre.
