# Index de l’espace éditorial

`project/espace-editorial/` est l’espace éditorial : il accueille les idées, la recherche, les scripts et le pilotage commun. Lorsqu’un contenu devient une production liée à Studio et CapCut, son dossier de référence est créé dans [`project/Index.md`](../../project/Index.md). Les deux espaces sont reliés par le parcours et des liens : leurs rôles et leurs identifiants restent distincts.

## Parcours éditorial

| Étape | Espace | Utilisation |
|---|---|---|
| Pilotage et inbox | [`00_PILOTAGE/`](00_PILOTAGE/) | Accueil, décisions éditoriales et notes à classer |
| Idées | [`01_IDEES/`](01_IDEES/) | Idées qualifiées et index des brouillons |
| Scripts | [`02_SCRIPTS/`](02_SCRIPTS/) | Narrations et scripts en préparation |
| Recherche | [`03_RECHERCHE/`](03_RECHERCHE/) | Sources, observations et angles à vérifier |
| Production, montage et publication | [`project/Index.md`](../../project/Index.md) | Dossier individuel lié à un projet Studio et à son brouillon CapCut |
| Pièces jointes Obsidian | `project/espace-editorial/99_ASSETS/` | Destination configurée dans [`.obsidian/app.json`](../../.obsidian/app.json); elle peut être créée au premier ajout de pièce jointe |

## Passage à une production

1. Relier l’idée à sa recherche et à son script, sans dupliquer les notes sources.
2. Quand une production précise est décidée, lire [`project/AGENTS.md`](../../project/AGENTS.md), [`project/Index.md`](../../project/Index.md) et les comptes rendus trouvés en cherchant dans [`memory/index.md`](../../memory/index.md).
3. Vérifier le titre exact et l’identité Studio/CapCut; prévisualiser puis créer ou reprendre le dossier avec `pnpm run project:dossiers -- preview` et `pnpm run project:dossiers -- create`.
4. Relier le script éditorial au dossier obtenu. Garder dans ce dossier le plan, les prompts, les médias propres à la production et les livrables; consulter et récupérer les résultats destinés à l’utilisateur depuis `/tools`.
5. Faire le montage final dans le brouillon CapCut lié. Garder les informations de destination et de publication avec le dossier de production correspondant.

Les nouvelles productions ne se créent pas manuellement dans `project/espace-editorial/PROJECT/`. Les dossiers Studio/CapCut et leurs identifiants sont gérés par le registre canonique `project/`.

## Espaces existants à préserver

- [`MES_IDEES/README.md`](MES_IDEES/README.md) indexe 144 notes sources historiques. Leurs numéros sont des identifiants stables; une note utile est reliée à une fiche dans `01_IDEES/` ou `03_RECHERCHE/`.
- [`arbreDePenserBroullion/README.md`](arbreDePenserBroullion/README.md) pointe vers les brouillons et leur archive. Une note reste dans les brouillons jusqu’à sa mise au propre et son organisation.
- [`PROJECT/0001/00_FICHE_PRODUCTION.md`](PROJECT/0001/00_FICHE_PRODUCTION.md) conserve les sources historiques de « Le buffet du raton laveur ». Après vérification du titre exact et création de sa paire par le gestionnaire canonique, ce contenu est maintenant référencé par le dossier [`00000007`](../00000007/Info.md). Les sources restent en place et les deux anciennes directions contradictoires sont décrites dans le [plan actuel](../00000007/plan.md); ne pas utiliser leur numéro historique `0001` comme identifiant Studio/CapCut.
- Les modèles partagés sont dans [`../../_templates/`](../../_templates/).
