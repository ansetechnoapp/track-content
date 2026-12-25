# Index Edge du Coffre (Cloudflare Workers + D1, 0 €)

Ce Worker sert le manifeste `catalog-index.v1.json` depuis une base D1. Il est facultatif : le Coffre fonctionne aussi avec Hugging Face ou GitHub. Il ne stocke que l'index, jamais les fichiers.

Un compte Cloudflare gratuit suffit, sans carte bancaire. N'ajoutez pas de binding R2 : R2 exige un moyen de paiement.

## Déploiement

Dans ce dossier :

1. Copiez `wrangler.toml.example` en `wrangler.toml`.
2. Connectez-vous et créez la base :
   ```sh
   pnpm dlx wrangler login
   pnpm dlx wrangler d1 create tc-catalog
   ```
3. Reportez le `database_id` affiché dans `wrangler.toml`, puis créez les tables :
   ```sh
   pnpm dlx wrangler d1 execute tc-catalog --remote --file=schema.sql
   ```
4. Déployez, puis enregistrez un jeton long et aléatoire (16 à 200 caractères) :
   ```sh
   pnpm dlx wrangler deploy
   pnpm dlx wrangler secret put EDGE_ADMIN_TOKEN
   ```

Sans autre réglage, **la lecture du manifeste est publique**. Pour la réserver, ajoutez aussi le secret `EDGE_READ_TOKEN`. Le jeton d'administration donne accès à la lecture dans les deux cas.

## Dans Track Content

Ouvrez **Coffre Cloud 0 € → Clés & Paramètres** et enregistrez l'adresse `https://<nom>.<sous-domaine>.workers.dev` et le jeton. Le bouton `Pousser` publie le manifeste local. En ligne de commande :

```sh
track-content-desktop --compact editing-studio vault push-manifest --edge-url https://<nom>.<sous-domaine>.workers.dev --dry-run
```

## Routes

| Route | Rôle |
| :--- | :--- |
| `GET /v1/health` | État du service, sans lecture D1 |
| `GET /v1/manifest` | Manifeste avec `ETag` ; `304` si `If-None-Match` correspond, sans lire les actifs |
| `POST /v1/manifest` | Remplace tout le manifeste en une transaction (`Authorization: Bearer <EDGE_ADMIN_TOKEN>`) |

## Limites gratuites (relevées le 25 décembre 2026)

- **D1 :** 500 Mo par base, 5 Go par compte, 5 millions de lignes lues et 100 000 lignes écrites par jour. Au-delà, D1 renvoie des erreurs jusqu'à minuit UTC, sans facturation.
- **Workers :** 10 ms de calcul par requête. Un très gros manifeste peut dépasser ce délai à la publication ; l'ancien reste alors en place.

Sources : [limites D1](https://developers.cloudflare.com/d1/platform/limits/), [tarifs D1](https://developers.cloudflare.com/d1/platform/pricing/), [limites Workers](https://developers.cloudflare.com/workers/platform/limits/).
