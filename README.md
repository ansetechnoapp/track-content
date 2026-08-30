# Track / Content

Plateforme gratuite d’intelligence concurrentielle YouTube et TikTok pour
sauvegarder plusieurs profils, comparer leur évolution, rechercher des
mots-clés et tendances, générer des idées, auditer des chaînes et analyser la
structure de vidéos publiques. Le projet fonctionne sans abonnement et sans
clé API obligatoire : il utilise les pages publiques, le flux RSS YouTube et
des analyses locales ou relatives.

L’architecture et la feuille de route sont documentées dans
[`ARCHITECTURE.md`](./ARCHITECTURE.md). Les outils vidéo retenus doivent rester
compatibles avec le budget de 0 € et sont listés dans
[`OUTILS_VIDEO_OPEN_SOURCE.md`](./OUTILS_VIDEO_OPEN_SOURCE.md).
La comparaison des logiciels de montage, des formats d’échange et du workflow
OTIO est conservée dans [`INTEROPERABILITE_MONTAGE_VIDEO.md`](./INTEROPERABILITE_MONTAGE_VIDEO.md).

## Prerequisites

- Node.js `>=22.13.0`
- Python `3.13` uniquement pour les outils vidéo isolés (`.venv-otio` et
  éventuellement `.venv-ina-speech`)
- FFmpeg local ou le binaire `ffmpeg-static` inclus pour les traitements vidéo locaux
- Kdenlive ou un éditeur compatible pour le montage final, installé séparément sur Windows

## Quick Start

```bash
pnpm install --frozen-lockfile
pnpm run video:setup-kdenlive
pnpm run video:setup-otio
pnpm run video:check
pnpm run dev
pnpm run build
```

`video:setup-otio` installe gratuitement OpenTimelineIO dans un environnement
Python local au projet. Il ne modifie pas le Python global. `video:check`
vérifie Kdenlive, FFmpeg et OpenTimelineIO avant un export de timeline.

Le projet inclut `wrangler.jsonc` pour le Worker et son déclencheur gratuit
quotidien. Les bindings déclarés dans `.openai/hosting.json` restent simulés
localement par `vite.config.ts`, avec un repli mémoire si D1 n’est pas présent.

La collecte automatique s’exécute chaque jour à 06:00 UTC, soit 07:00 en
Afrique de Porto-Novo. Une analyse manuelle ajoute également la chaîne à la
watchlist privée de l’utilisateur connecté. Les captures sont conservées
pendant un an et les chaînes, recherches et rapports sont isolés par identité
ChatGPT/Workspace.

## Structure principale

- `app/components/track-dashboard.tsx` : watchlist et tableau principal
- `app/components/insight-workspace.tsx` : comparaison, recherche et laboratoire vidéo
- `app/features/tracking/` : hook, client API, formatage et état client
- `app/domain/channel.ts` : contrat métier partagé
- `app/domain/youtube-url.ts` : normalisation et validation des URL de chaîne
- `app/domain/platform.ts` : contrat commun YouTube/TikTok
- `app/server/tracking-service.ts` : orchestration serveur de la collecte
- `app/lib/youtube.ts` : adaptateur de source publique YouTube
- `app/lib/tiktok.ts` : adaptateur public TikTok à données partielles
- `app/lib/platform-adapters.ts` : sélection des adaptateurs de plateforme
- `app/lib/youtube-parsers.ts` : parseurs purs testables hors réseau
- `app/lib/snapshots.ts` : persistance D1 avec repli mémoire local
- `app/lib/tracked-channels.ts` : watchlist et état des dernières captures
- `app/server/scheduler-service.ts` : capture planifiée des chaînes suivies
- `app/server/public-analysis-service.ts` : comparaison et audit public
- `app/server/research-service.ts` : mots-clés, suggestions et tendances relatives
- `app/server/ideas-service.ts` : génération déterministe et persistance des idées
- `app/features/ideas/content-library.ts` : bibliothèque initiale de 60 idées séparées par piste éditoriale
- `app/server/video-analysis-service.ts` : rapport d’inspiration vidéo
- `app/server/studio-project-service.ts` : bibliothèque privée des plans Studio
- `db/schema.ts` : schéma Drizzle/D1
- `CONTENT_METHOD.md` : méthode de transformation, garde-fous et pipeline local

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
development identity so the dashboard can be tested without the hosted
ChatGPT sign-in flow. This fallback is disabled in production; hosted requests
still require the injected identity headers above.

## Useful Commands

- `pnpm run dev`: start local development
- `pnpm run dev` démarre aussi les services locaux FFmpeg/inaSpeechSegmenter/whisper.cpp nécessaires au nettoyeur de paroles sur `127.0.0.1:8789`. Si `.venv-ina-speech` n’est pas encore complet, le moteur existant reste utilisable et le filtre INA s’active automatiquement dès que l’environnement Python 3.13 est disponible.
- `pnpm run dev:app` démarre uniquement l’interface ; le nettoyeur de paroles restera indisponible tant que `pnpm run speech:server` n’est pas lancé dans un autre terminal.
- `pnpm run speech:setup` prépare l’environnement Python 3.13 CPU de `inaSpeechSegmenter` ; l’installation peut télécharger plusieurs centaines de Mo de dépendances TensorFlow.
- Le nettoyeur prépare le montage : inaSpeechSegmenter classe parole/musique/bruit, puis Silero VAD et Whisper.cpp confirment les voix à proposer à la suppression ; musique, ambiance, bruit et transcriptions ambiguës restent protégés. L’export produit trois groupes OTIO alignés : version complète segmentée, passages parlés à supprimer et passages sans parole à conserver.
- Chaque vidéo importée par le nettoyeur devient un projet local indépendant dans `work/speech-projects/<project-id>/` avec sa source, `project.json`, les réglages, l’analyse et les décisions. Le dernier projet actif est restauré après un rechargement ; « Réinitialiser le projet » le retire de la reprise automatique sans supprimer automatiquement les fichiers locaux.
- Après validation, l’export télécharge un pack `.zip` contenant `timeline-kdenlive.otio`, une timeline OTIO portable, `timeline.otioz`, le média source, un `preview.mp4`, `subtitles.srt`, les décisions, le manifeste et un README. Le MP4 est un aperçu éditorial ; les titres, effets et l’export final restent dans Kdenlive ou l’éditeur choisi.
- `pnpm run build`: verify the vinext build output
- `pnpm run typecheck`: vérifier les types TypeScript
- `pnpm test`: construire puis exécuter les tests de rendu, API et parsing local
- `pnpm run db:generate`: generate Drizzle migrations after schema changes
- `pnpm run schedule:dev`: démarrer le Worker local avec le support des événements planifiés
- `pnpm run schedule:types`: régénérer les types Wrangler si le binding Cloudflare change

## Learn More

- [vinext Documentation](https://github.com/cloudflare/vinext)
- [Drizzle D1 Guide](https://orm.drizzle.team/docs/get-started/d1-new)
