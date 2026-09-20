# Vinext / Miniflare — registre de debug périmé

## Faits observés

- Le démarrage de `bun run dev` atteignait `@cloudflare/vite-plugin` puis échouait dans `fetchWorkerExportTypes` avec `TypeError: fetch failed` et `ECONNRESET`.
- `.wrangler/registry/track-content` conservait un endpoint de debug `127.0.0.1:54331` provenant d'une ancienne instance workerd.
- Une instance Vinext restait active mais n'écoutait plus sur le port 3100, ce qui produisait ensuite le message « Another vinext dev server is already running ».

## Cause confirmée

Le registre Miniflare partagé pouvait réutiliser le port de debug d'un workerd arrêté. Le plugin Cloudflare tentait alors de récupérer les types d'exports via une connexion locale fermée.

## Résolution appliquée

`vite.config.ts` utilise maintenant `.wrangler/registry/dev-<pid>` par processus. Le registre est ainsi neuf à chaque démarrage et ne modifie pas l'état durable Wrangler/D1. Les protections existantes contre les rechargements parasites et le fetch `Request.cf` restent actives.

## Prévention

Conserver un registre Miniflare isolé par processus et éviter de relancer plusieurs `vinext dev` dans le même projet. En cas de processus bloqué, arrêter l'ancienne instance avant de relancer `bun run dev`.

## Validation

- `bun run typecheck` : OK.
- Démarrage avec un registre neuf : l'exception `ECONNRESET` n'est plus apparue pendant l'initialisation observée.
- Validation complète du port 3100 différée car une ancienne instance Vinext restait active.
