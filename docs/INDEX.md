# Index du dépôt

Track Content sert d’abord à préparer, produire et contrôler du contenu. Les outils de recherche et d’analyse de chaînes complètent ce flux.

## Entrées rapides

| Besoin | Point d’entrée |
|---|---|
| Comprendre les règles de travail | [`../AGENTS.md`](../AGENTS.md) |
| Démarrer l’application et trouver ses commandes | [`../README.md`](../README.md) |
| Trouver, préparer ou lancer les scripts rapidement | [`../scripts/README.md`](../scripts/README.md) |
| Utiliser l’espace éditorial  | [`../project/espace-editorial/README.md`](../project/espace-editorial/README.md) |
| Créer ou auditer un dossier de production | [`../project/AGENTS.md`](../project/AGENTS.md), puis [`../project/Index.md`](../project/Index.md) |
| Reprendre une décision ou une résolution déjà connue | Chercher le sujet dans [`../memory/index.md`](../memory/index.md), puis lire le compte rendu daté |
| Préparer un montage réutilisable pour CapCut | [`../tools/video-production/README.md`](../tools/video-production/README.md) |
| Vérifier les capacités et l’inventaire de la machine | [`../OUTILS_VIDEO_OPEN_SOURCE.md`](../OUTILS_VIDEO_OPEN_SOURCE.md) |
| Comprendre les contrats de données de production | [`PRODUCTION_COMMUNE.md`](PRODUCTION_COMMUNE.md) |
| Suivre les priorités de qualité, de découpage et de gestion des erreurs | [`quality-review-2026-10-04.md`](quality-review-2026-10-04.md) |
| Consulter la proposition du logiciel de production natif | [`../project/espace-editorial/00_PILOTAGE/Inbox/proposition-logiciel-production-natif.md`](../project/espace-editorial/00_PILOTAGE/Inbox/proposition-logiciel-production-natif.md) |
| Analyser l’interface native et préparer les maquettes UI/UX | [`../native/track-content-desktop/docs/interface-ui-ux-reference.md`](../native/track-content-desktop/docs/interface-ui-ux-reference.md) |
| Retrouver les anciens documents et captures | [`archive/README.md`](archive/README.md) |
| Reprendre une note de travail non triée | [`backlog/README.md`](backlog/README.md) |
| Retrouver les archives ou sondes techniques déplacées hors de la racine | [`../artifacts/README.md`](../artifacts/README.md) |

## Règles de navigation

- `/tools` reste la surface de maintenance prioritaire de l’application web existante. Le nouveau produit cible est un logiciel de bureau natif, décrit dans la proposition liée ci-dessus.
- `/studio` existe encore, mais son parcours est déclaré en échec. Ne pas y ajouter de fonctions.
- CapCut reste l’éditeur de montage. Les scripts externes servent à préparer, convertir, contrôler ou insérer des médias selon leurs gardes.
- `OUTILS_VIDEO_OPEN_SOURCE.md` conserve un inventaire technique historique. Il ne remplace pas ces règles actuelles et ne rouvre pas les choix d’éditeur déjà arrêtés.
- Les dossiers `project/00000001`, `project/00000002`, etc. sont les dossiers de production liés à Studio et CapCut. Le script `pnpm run project:dossiers -- preview` puis `create` est le chemin de création.
- `project/espace-editorial/` contient la matière éditoriale et les notes . Il ne remplace pas le registre technique `project/`.
- La configuration  est à la racine; les nouveaux documents et pièces jointes sont rangés sous `project/espace-editorial/00_PILOTAGE/Inbox/` et `project/espace-editorial/99_ASSETS/`.
- `memory/index.md` est l’index historique des décisions opérationnelles; `docs/INDEX.md` est la carte des fichiers et responsabilités du dépôt.
- `work/`, `.tmp/`, `.next/`, `dist/`, les environnements Python et `node_modules/` contiennent des états temporaires ou générés. Ne pas les traiter comme source éditoriale.
- `public/demos/` contient les aperçus utilisés par l’interface. Avant de déplacer un aperçu, vérifier les liens d’interface et du manifeste qui le publient.

## Carte du code

| Zone | Responsabilité |
|---|---|
| `app/tools/` et `app/components/` | Interface `/tools` et espaces de travail utilisateur |
| `app/api/` | Routes HTTP de l’application et des outils locaux |
| `app/domain/` | Contrats et règles métier pures |
| `app/features/` | Cas d’usage client et fonctions regroupées par domaine |
| `app/server/` | Orchestration et persistance côté serveur |
| `app/store/` | Store Redux Toolkit, slices, thunks et RTK Query côté client |
| `db/`, `drizzle/`, `worker/` | Schéma, migrations et exécution Worker |
| `tools/` | Scripts vidéo, passerelles locales, services CapCut et utilitaires agents |
| `tools/agent-script-registry.mjs` | Registre des scripts réutilisables disponibles aux agents |
| `scripts/` | Guide et alias rapides qui pointent vers le registre et les commandes pnpm |
| `app/domain/*-hyperframes/` | Compositions HyperFrames modulaires: props, timing, markup, styles et animation |
| `tests/` | Contrats et tests automatisés existants |

## Zones de contenu et données

| Zone | Usage |
|---|---|
| `project/<id>/` | Brief, plan, retours utilisateur, prompts et livrables d’un projet Studio/CapCut précis |
| `project/espace-editorial/` | Idées, scripts, recherches, préparation et publication éditoriales |
| `memory/YYYY-MM-DD/` | Comptes rendus opérationnels conservés par date |
| `assets/`, `generated_images/`, `analysis/` | Ressources de contenu et travaux d’analyse; conserver leur contexte avant tout déplacement |
| `media/` | Espace local pour médias intermédiaires |
| `public/demos/` | Extraits et aperçus accessibles à l’interface |
| `artifacts/` | Archives et sorties de diagnostic qui ne font pas partie du code applicatif |
| `docs/archive/` | Documents de contexte anciens, conservés comme historique |
| `docs/backlog/` | Notes à trier; elles ne sont pas des décisions de produit |

## Parcours d’une nouvelle production

1. Lire `AGENTS.md`, puis `project/AGENTS.md` et `project/Index.md`. Chercher le sujet dans `memory/index.md`.
2. Prévisualiser le titre exact et le prochain identifiant avec `pnpm run project:dossiers -- preview --title "Titre exact"`.
3. Créer ou reprendre le projet avec `pnpm run project:dossiers -- create --title "Titre exact"`, puis compléter `Info.md`, `plan.md` et les documents créatifs.
4. Réutiliser les scripts du registre et les modèles du guide vidéo; suivre les obligations de contribution de [`memory/agents/02-budget-automatisation.md`](../memory/agents/02-budget-automatisation.md).
5. Monter dans CapCut et rendre les images, prompts, aperçus ou téléchargements nécessaires disponibles depuis `/tools`.
6. Relancer l’audit du dossier quand les services locaux sont disponibles et consigner toute résolution importante dans `memory/`.
