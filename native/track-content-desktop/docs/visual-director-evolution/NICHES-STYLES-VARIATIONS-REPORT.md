# Audit des niches : styles, variations et skills visuels

Contrôle effectué le 19 décembre 2026 avec le binaire précompilé
`native/track-content-desktop/target/debug/track-content-desktop.exe`.
Les styles et skills ont été relus après sauvegarde, les gabarits compilés et relus via la CLI.

| Niche | `channelId` | Titre | Version style | Statut | `domainArchetype` | `defaultWorldId` | `variationId` | Skill visuel | Version gabarit | Étapes |
|---|---|---|---:|---|---|---|---|---|---:|---:|
| #1 | `ch_0f59776a24104fa592f449b650392ae9` | Documentaire Business & Tech — Enquêtes & Stratégies | 4 | `ready` | `documentary_investigation` | `noir_investigation` | `archive-enquete`, `salle-blanche-tech`, `crise-geopolitique` | `docu-archives-shotlist` | 7 | 19 |
| #2 | `ch_497012770e2e45868cc1f3b02a1e0512` | Documentaire Cyber-Enquêtes & Défense Numérique | 3 | `ready` | `documentary_investigation` | `tech_neon` | `soc-terminal-forensics`, `dossier-cyber-enquete`, `social-engineering-ui` | `cyber-diagrams-ui-shotlist` | 4 | 19 |
| #3 | `ch_6d076c7ed7b44a35be4dfcd688b26542` | Documentaire Ingénierie, Énergie & Mégaprojets | 3 | `ready` | `documentary_investigation` | `doc_old_paper` | `blueprint-coupe-technique`, `atlas-infrastructures`, `echelle-couts-megaprojet` | `eng-blueprints-maps-shotlist` | 4 | 19 |

Pour les niches #2 et #3, le JSON de sauvegarde a conservé les champs métier relus et retiré uniquement `profileId`, `accountId`, `version`, `createdAtMs` et `updatedAtMs`. Les trois variations de chaque niche utilisent leur `defaultWorldId`. Les fichiers temporaires ont été écrits en UTF-8 sans BOM, puis le dossier `%TEMP%\tc-niches-variations\` a été supprimé.

## Vérification du câblage `visual_shot_list` — OK

Chaque Niche Skill a été relu avec `niche-forge skills list --phase visuals`, upserté sans perte de ses règles, paramètres ni `autoChecks`, puis recompilé. L’extension globale a été ajoutée sans doublon et sans dépasser quatre éléments.

| Niche | `skillSlug` de l’étape | `extendsGlobalSkills` ajouté | Commandes présentes dans le skill et le gabarit | Version gabarit | Étapes | Résultat |
|---|---|---|---|---:|---:|---|
| #1 | `docu-archives-shotlist` | `visual_production_director` | `editing-studio skills show visual_research visual_production_director` ; `editing-studio visual-formats recommend --intent <intent> --domain documentary_investigation` | 7 | 19 | **OK** |
| #2 | `cyber-diagrams-ui-shotlist` | `visual_production_director` | `editing-studio skills show visual_research visual_production_director` ; `editing-studio visual-formats recommend --intent <intent> --domain documentary_investigation` | 4 | 19 | **OK** |
| #3 | `eng-blueprints-maps-shotlist` | `visual_production_director` | `editing-studio skills show visual_research visual_production_director` ; `editing-studio visual-formats recommend --intent <intent> --domain documentary_investigation` | 4 | 19 | **OK** |

Le `skillSlug` de l’étape reste le skill visuel propre à chaque niche; `visual_production_director` est exposé par `extendsGlobalSkills` et sa commande `skills show`, tandis que la commande de recommandation des formats figure aussi parmi les commandes autorisées de l’étape.

La chaîne active a été restaurée sur la niche #1 (`ch_0f59776a24104fa592f449b650392ae9`). Les JSON de skills ont été écrits en UTF-8 sans BOM, puis `%TEMP%\tc-niches-skills\` a été supprimé. Aucun code source n’a été modifié par cette opération et aucune commande Cargo ou pnpm n’a été exécutée.
