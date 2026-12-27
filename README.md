# Track Content

Track Content est un logiciel de bureau pour préparer et produire du contenu :
planification éditoriale, dossiers de production, montage, outils vidéo et
automatisation locale. Le projet reste à budget nul et n’exige pas de clé API.

L’application web (`/tools`, `/studio`, D1) a été retirée le 27 décembre 2026.
Son code se retrouve sous l’étiquette Git `archive-web-app`.

Pour la carte des dossiers, des données et des workflows, commencer par
[`docs/INDEX.md`](./docs/INDEX.md). Pour la matière éditoriale,
voir [`project/espace-editorial/README.md`](./project/espace-editorial/README.md). Les règles
complètes sont dans [`AGENTS.md`](./AGENTS.md).

## Démarrage

- Node.js `>=22.13.0`
- `pnpm` pour les dépendances et les commandes du projet; ne pas utiliser `npm`
- FFmpeg local ou `ffmpeg-static` pour les conversions et contrôles techniques
- Rust pour construire le logiciel

```bash
pnpm install --frozen-lockfile
```

Le logiciel se lance depuis son raccourci du menu Démarrer. Sa ligne de
commande est décrite dans
[`agent-first-cli.md`](./native/track-content-desktop/docs/agent-first-cli.md).

## Zones principales

- `native/track-content-desktop/` : logiciel de bureau (Rust, CEF, interface Svelte)
- `backend/domain/` : règles métier partagées avec les scripts
- `tools/` : scripts réutilisables, CapCut, rendu et services locaux
- `tools/agent-script-registry.mjs` : registre des scripts exposés aux agents
- `scripts/` : guide central et raccourcis rapides de gestion des scripts
- `tools/video-production/README.md` : chaîne de préparation et d’insertion CapCut
- `project/` : dossiers de production individuels, registre canonique des identités
- `project/espace-editorial/` : pilotage éditorial et notes
- `medias/` : hub média partagé, hors Git
- `memory/` : décisions et résolutions datées

Les analyses d’architecture et d’interopérabilité précédentes sont conservées
dans [`docs/archive/legacy-materials/`](./docs/archive/legacy-materials/). Elles
servent de contexte historique; suivre les règles et guides actifs ci-dessus.

## Nettoyeur de paroles

Le nettoyeur prépare le montage et exporte un pack portable (timeline, média,
aperçu MP4, sous-titres, décisions, manifeste). Le MP4 est un aperçu; le montage
final reste dans CapCut.

## Limites assumées

Les métriques privées comme le CTR, la rétention, les impressions et les
revenus ne sont jamais inventées. Les tendances sont des signaux relatifs à
l’échantillon suivi, et l’analyse vidéo produit un plan d’adaptation original,
pas une méthode de duplication.

## Commandes utiles

- `pnpm run project:dossiers -- audit` : vérifier les dossiers de production et les liaisons CapCut.
- `pnpm run agent:scripts` : consulter le registre et exécuter les scripts agents disponibles.
- `pnpm run scripts:list`, `pnpm run scripts:commands` et `pnpm run scripts:find -- <mot>` : trouver une commande ou un script.
- `pnpm run scripts:doctor` : vérifier la cohérence des entrées, workflows et raccourcis.
- `pnpm run scripts:preflight` : auditer les projets et contrôler les outils vidéo en lecture seule.
- `pnpm run speech:server` : lancer le service local de paroles et de voix.
- `pnpm run speech:setup` : préparer l’environnement Python 3.13 CPU de `inaSpeechSegmenter` (plusieurs centaines de Mo).
- `pnpm run typecheck` et `pnpm test` : vérifier les types et les contrats.
- `pnpm run desktop:e2e` : parcours de bout en bout de l’interface.

Voir [`scripts/README.md`](./scripts/README.md) pour les raccourcis et la procédure d’ajout d’un script réutilisable.
