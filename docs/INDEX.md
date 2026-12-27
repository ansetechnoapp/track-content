# Index du dépôt

Track Content sert à préparer, produire et contrôler du contenu avec le logiciel de bureau. L’application web a été retirée le 27 décembre 2026 (étiquette Git `archive-web-app`).

## Entrées rapides

| Besoin | Point d’entrée |
|---|---|
| Comprendre les règles de travail | [`../AGENTS.md`](../AGENTS.md) |
| Démarrer le logiciel et trouver ses commandes | [`../README.md`](../README.md) |
| Trouver, préparer ou lancer les scripts rapidement | [`../scripts/README.md`](../scripts/README.md) |
| Utiliser l’espace éditorial  | [`../project/espace-editorial/README.md`](../project/espace-editorial/README.md) |
| Créer ou auditer un dossier de production | [`../project/AGENTS.md`](../project/AGENTS.md), puis [`../project/Index.md`](../project/Index.md) |
| Reprendre une décision ou une résolution déjà connue | Chercher le sujet dans [`../memory/index.md`](../memory/index.md), puis lire le compte rendu daté |
| Préparer un montage réutilisable pour CapCut | [`../tools/video-production/README.md`](../tools/video-production/README.md) |
| Vérifier les capacités et l’inventaire de la machine | [`OUTILS_VIDEO_OPEN_SOURCE.md`](OUTILS_VIDEO_OPEN_SOURCE.md) |
| Comprendre les contrats de données de production | [`PRODUCTION_COMMUNE.md`](PRODUCTION_COMMUNE.md) |
| Suivre les priorités de qualité, de découpage et de gestion des erreurs | [`quality-review-2026-10-04.md`](quality-review-2026-10-04.md) |
| Consulter la proposition du logiciel de production natif | [`../project/espace-editorial/00_PILOTAGE/Inbox/proposition-logiciel-production-natif.md`](../project/espace-editorial/00_PILOTAGE/Inbox/proposition-logiciel-production-natif.md) |
| Analyser l’interface native et préparer les maquettes UI/UX | [`../native/track-content-desktop/docs/interface-ui-ux-reference.md`](../native/track-content-desktop/docs/interface-ui-ux-reference.md) |
| Retrouver les anciens documents et captures | [`archive/README.md`](archive/README.md) |
| Reprendre une note de travail non triée | [`backlog/README.md`](backlog/README.md) |
| Retrouver les archives ou sondes techniques déplacées hors de la racine | [`../artifacts/README.md`](../artifacts/README.md) |

## Règles de navigation

- Le logiciel de bureau est la seule application. `/tools`, `/studio` et les bases D1 n’existent plus ; les documents qui les citent décrivent l’historique.
- CapCut reste l’éditeur de montage. Les scripts externes servent à préparer, convertir, contrôler ou insérer des médias selon leurs gardes.
- `docs/OUTILS_VIDEO_OPEN_SOURCE.md` conserve un inventaire technique historique. Il ne remplace pas ces règles actuelles et ne rouvre pas les choix d’éditeur déjà arrêtés.
- Les dossiers `project/00000001`, `project/00000002`, etc. sont les dossiers de production liés au logiciel et à CapCut. Ils se créent avec le Desktop (voir [`../project/AGENTS.md`](../project/AGENTS.md)).
- `project/espace-editorial/` contient la matière éditoriale et les notes . Il ne remplace pas le registre technique `project/`.
- La configuration  est à la racine; les nouveaux documents et pièces jointes sont rangés sous `project/espace-editorial/00_PILOTAGE/Inbox/` et `project/espace-editorial/99_ASSETS/`.
- `memory/index.md` est l’index historique des décisions opérationnelles; `docs/INDEX.md` est la carte des fichiers et responsabilités du dépôt.
- `.tmp/`, les environnements Python, `node_modules/`, `target/` et `runtime/` contiennent des états temporaires ou générés. Ne pas les traiter comme source éditoriale.

## Carte du code

| Zone | Responsabilité |
|---|---|
| `native/track-content-desktop/` | Logiciel de bureau : Rust, CEF, interface Svelte, commandes agent |
| `backend/domain/` | Contrats et règles métier pures partagés avec les scripts |
| `backend/domain/*-hyperframes/` | Compositions HyperFrames modulaires: props, timing, markup, styles et animation |
| `tools/` | Scripts vidéo, passerelles locales, services CapCut et utilitaires agents |
| `tools/agent-script-registry.mjs` | Registre des scripts réutilisables disponibles aux agents |
| `scripts/` | Guide et alias rapides qui pointent vers le registre et les commandes pnpm |
| `tests/` | Contrats et tests automatisés existants |

## Zones de contenu et données

| Zone | Usage |
|---|---|
| `project/<id>/` | Brief, plan, retours utilisateur, prompts et livrables d’un projet précis |
| `project/espace-editorial/` | Idées, scripts, recherches, préparation et publication éditoriales |
| `memory/YYYY-MM-DD/` | Comptes rendus opérationnels conservés par date |
| `medias/` | Hub média partagé, hors Git |
| `native/track-content-desktop/resources/demos/` | Aperçus et rendus de démonstration |
| `artifacts/` | Archives et sorties de diagnostic qui ne font pas partie du code applicatif |
| `docs/archive/` | Documents de contexte anciens, conservés comme historique |
| `docs/backlog/` | Notes à trier; elles ne sont pas des décisions de produit |

## Parcours d’une nouvelle production

1. Lire `AGENTS.md`, puis `project/AGENTS.md` et `project/Index.md`. Chercher le sujet dans `memory/index.md`.
2. Créer ou reprendre le projet avec les commandes `projects preview-create` puis `projects create` du Desktop, puis compléter `Info.md`, `plan.md` et les documents créatifs.
3. Réutiliser les scripts du registre et les modèles du guide vidéo; suivre les obligations de contribution de [`memory/agents/02-budget-automatisation.md`](../memory/agents/02-budget-automatisation.md).
4. Monter dans le Studio ou CapCut et vérifier les rendus dans le logiciel.
5. Relancer l’audit du dossier (`pnpm run project:dossiers -- audit`) et consigner toute résolution importante dans `memory/`.
