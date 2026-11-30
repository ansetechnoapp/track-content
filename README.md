# Track Content

Track Content est un espace de préparation et de production de contenu. Il
regroupe la planification éditoriale, les dossiers de production, les outils
vidéo et l’automatisation locale. La veille et l’analyse YouTube/TikTok sont
des fonctions d’appui. Le projet reste à budget nul et n’exige pas de clé API.

La route `/tools` est le point d’entrée des outils et du flux CapCut. CapCut
est l’éditeur de montage du projet; les scripts servent à préparer, convertir,
contrôler ou insérer des médias. La route `/studio` reste présente, mais ne
fait plus partie des surfaces à développer.

Pour la carte des dossiers, des données et des workflows, commencer par
[`docs/INDEX.md`](./docs/INDEX.md). Pour la matière éditoriale,
voir [`project/espace-editorial/README.md`](./project/espace-editorial/README.md). Les règles
complètes sont dans [`AGENTS.md`](./AGENTS.md).

## Démarrage

- Node.js `>=22.13.0`
- `pnpm` pour les dépendances et les commandes du projet; ne pas utiliser `npm`
- FFmpeg local ou `ffmpeg-static` pour les conversions et contrôles techniques

```bash
pnpm install --frozen-lockfile
pnpm run dev
```

`pnpm run dev:app` démarre seulement l’interface. `pnpm run dev` démarre aussi
les services locaux utilisés par certains outils vidéo et audio.

Le projet inclut `wrangler.jsonc` pour le Worker et son déclencheur gratuit
quotidien. Les bindings déclarés dans `.openai/hosting.json` restent simulés
localement par `vite.config.ts` ; en l’absence de binding D1, le démarrage échoue sauf opt-in explicite en développement (`ALLOW_MEMORY_D1_FALLBACK=1`).

La collecte automatique s’exécute chaque jour à 06:00 UTC, soit 07:00 en
Afrique de Porto-Novo. Une analyse manuelle ajoute également la chaîne à la
watchlist privée de l’utilisateur connecté. Les captures sont conservées
pendant un an et les chaînes, recherches et rapports sont isolés par identité
ChatGPT/Workspace.

## Matrice des surfaces

| Surface / Zone | Statut | Rôle |
| --- | --- | --- |
| `native/track-content-desktop/` | **Actif** | Studio de montage natif Rust (`eframe`/`egui` + CEF/WebView2), moteur principal |
| `app/tools/` (`/tools`) | **Maintenance uniquement** | Outils web locaux, automatisation vidéo et flux CapCut (`pnpm dev`) |
| `project/`, `medias/`, `tools/` | **Actif** | Registre canonique des projets, hub média hors Git et scripts agents |
| `worker/` & `/v1`, `/v2`, `/watch` | **Maintenance uniquement** | Veille publique YouTube/TikTok (cron `0 6 * * *`) tracée dans `cron_runs` |
| `app/studio/` (`/studio`, `/api/studio/projects`) | **Gelé** | Surface retirée du développement ; conservée uniquement pour compatibilité historique |

## Zones principales

- `native/track-content-desktop/` : application de bureau native Rust (`eframe`/`egui`)

- `app/tools/` : route `/tools` et outils de production
- `app/domain/`, `app/features/`, `app/server/` : règles métier, cas d’usage et orchestration
- `app/store/` : Redux Toolkit et RTK Query côté client
- `app/api/` : routes de l’interface et des outils locaux
- `tools/` : scripts réutilisables, CapCut, rendu et services locaux
- `tools/agent-script-registry.mjs` : registre des scripts exposés aux agents
- `scripts/` : guide central et raccourcis rapides de gestion des scripts
- `tools/video-production/README.md` : chaîne de préparation et d’insertion CapCut
- `project/` : dossiers de production individuels liés à Studio/CapCut
- `project/espace-editorial/` : pilotage éditorial et notes
- `memory/` : décisions et résolutions datées
- `db/`, `drizzle/`, `worker/` : persistance et Worker

Les analyses d’architecture et d’interopérabilité précédentes sont conservées
dans [`docs/archive/legacy-materials/`](./docs/archive/legacy-materials/). Elles
servent de contexte historique; suivre les règles et guides actifs ci-dessus.

## Limites assumées

Les données sont publiques, datées et parfois partielles, surtout pour TikTok.
Les métriques privées comme le CTR, la rétention, les impressions et les
revenus ne sont jamais inventées. Les tendances sont des signaux relatifs à
l’échantillon suivi, et l’analyse vidéo produit un plan d’adaptation original,
pas une méthode de duplication.

## Workspace Auth Headers

Signed-in visitors receive both `oai-authenticated-user-id` and `oai-authenticated-user-email`. Private Sites require every visitor to sign in; public Sites may also have anonymous visitors, for whom neither header is present.

The user ID is stable for the same user on the same Site and different across Sites. Email and name are intended for display or contact purposes.

SIWC-authenticated workspace sites may also receive
`oai-authenticated-user-full-name` when the user's SIWC profile has a non-empty
`name` claim. The full-name value is percent-encoded UTF-8 and is accompanied by
`oai-authenticated-user-full-name-encoding: percent-encoded-utf-8`.

Treat the full name as optional and fall back to email when it is absent:

```tsx
import { headers } from "next/headers";

export default async function Home() {
  const requestHeaders = await headers();
  const userId = requestHeaders.get("oai-authenticated-user-id");
  const email = requestHeaders.get("oai-authenticated-user-email");
  const encodedFullName = requestHeaders.get("oai-authenticated-user-full-name");
  const fullName =
    encodedFullName &&
    requestHeaders.get("oai-authenticated-user-full-name-encoding") ===
      "percent-encoded-utf-8"
      ? decodeURIComponent(encodedFullName)
      : null;

  const displayName = fullName ?? email;
  // ...
}
```

## Optional Dispatch-Owned ChatGPT Sign-In

Import the ready-to-use helpers from `app/chatgpt-auth.ts` when the site needs
optional or required ChatGPT sign-in:

- Use `getChatGPTUser()` for optional signed-in UI.
- Use `requireChatGPTUser(returnTo)` for server-rendered pages that should send
  anonymous visitors through Sign in with ChatGPT.
- Use `chatGPTSignInPath(returnTo)` and `chatGPTSignOutPath(returnTo)` for
  browser links or actions.
- Pass a same-origin relative `returnTo` path for the destination after sign-in
  or sign-out. The helper validates and safely encodes it.
- Mark protected pages with `export const dynamic = "force-dynamic"` because
  they depend on per-request identity headers.

Dispatch owns `/signin-with-chatgpt`, `/signout-with-chatgpt`, `/callback`, the
OAuth cookies, and identity header injection. Do not implement app routes for
those reserved paths. Routes that do not import and call the helper remain
anonymous-compatible.

SIWC establishes identity only; it does not prove workspace membership. Use the
Sites hosting platform's access policy controls for workspace-wide restrictions,
or enforce explicit server-side membership or allowlist checks.

Use SIWC for account pages, user-specific dashboards, saved records, and write
actions tied to the current ChatGPT user. Leave public content anonymous.

During `pnpm run dev`, requests served from `localhost` use a synthetic local
development identity only when `NODE_ENV=development` and `ENABLE_LOCAL_DEV_AUTH=1` are set, so the dashboard can be tested without the hosted
ChatGPT sign-in flow. This fallback is disabled in production; hosted requests
still require the injected identity headers above.

## Useful Commands

- `pnpm run dev`: start local development
- `pnpm run dev` démarre aussi les services locaux FFmpeg/inaSpeechSegmenter/whisper.cpp nécessaires au nettoyeur de paroles sur `127.0.0.1:8789`. Si `.venv-ina-speech` n’est pas encore complet, le moteur existant reste utilisable et le filtre INA s’active automatiquement dès que l’environnement Python 3.13 est disponible.
- `pnpm run dev:app` démarre uniquement l’interface ; le nettoyeur de paroles restera indisponible tant que `pnpm run speech:server` n’est pas lancé dans un autre terminal.
- `pnpm run speech:setup` prépare l’environnement Python 3.13 CPU de `inaSpeechSegmenter` ; l’installation peut télécharger plusieurs centaines de Mo de dépendances TensorFlow.
- Le nettoyeur prépare le montage : inaSpeechSegmenter classe parole/musique/bruit, puis Silero VAD et Whisper.cpp confirment les voix à proposer à la suppression ; musique, ambiance, bruit et transcriptions ambiguës restent protégés. L’export produit trois groupes OTIO alignés : version complète segmentée, passages parlés à supprimer et passages sans parole à conserver.
- Chaque vidéo importée par le nettoyeur devient un projet local indépendant dans `work/speech-projects/<project-id>/` avec sa source, `project.json`, les réglages, l’analyse et les décisions. Le dernier projet actif est restauré après un rechargement ; « Réinitialiser le projet » le retire de la reprise automatique sans supprimer automatiquement les fichiers locaux.
- Après validation, l’export télécharge un pack `.zip` contenant une timeline portable, le média source, un aperçu MP4, les sous-titres, les décisions et le manifeste. Le MP4 est un aperçu; le montage final reste dans CapCut.
- `pnpm run project:dossiers -- audit`: vérifier les dossiers de production et les liaisons locales Studio/CapCut. Les services locaux doivent répondre.
- `pnpm run project:dossiers -- preview --title "Titre exact"`: contrôler les préconditions avant une création.
- `pnpm run agent:scripts`: consulter le registre et exécuter les scripts agents disponibles.
- `pnpm run scripts:list`, `pnpm run scripts:commands` et `pnpm run scripts:find -- <mot>` : trouver une commande ou un script.
- `pnpm run scripts:doctor`: vérifier la cohérence des entrées, workflows et raccourcis.
- `pnpm run scripts:preflight`: auditer Studio/CapCut et contrôler les outils vidéo en lecture seule.
- Voir [`scripts/README.md`](./scripts/README.md) pour les raccourcis et la procédure d’ajout d’un script réutilisable.
- `pnpm run video:overlay-render -- --project <id>`: rendre les scènes d’un manifeste overlay.
- `pnpm run capcut:overlay-insert -- --manifest <chemin>`: insérer les médias du manifeste dans une nouvelle piste CapCut.
- `pnpm run video:overlay-preview -- --project <id>`: préparer un aperçu de contrôle.
- `pnpm run build`: verify the vinext build output
- `pnpm run typecheck`: vérifier les types TypeScript
- `pnpm test`: construire puis exécuter les tests de rendu, API et parsing local
- `pnpm run db:generate`: generate Drizzle migrations after schema changes
- `pnpm run schedule:dev`: démarrer le Worker local avec le support des événements planifiés
- `pnpm run schedule:types`: régénérer les types Wrangler si le binding Cloudflare change

## Learn More

- [vinext Documentation](https://github.com/cloudflare/vinext)
- [Drizzle D1 Guide](https://orm.drizzle.team/docs/get-started/d1-new)
