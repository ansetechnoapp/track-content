import { sites } from "@openai/sites-vite-plugin";
import vinext from "vinext";
import path from "node:path";
import { defineConfig } from "vite";
import hostingConfig from "./.openai/hosting.json" with { type: "json" };

const SITE_CREATOR_PLACEHOLDER_DATABASE_ID =
  "00000000-0000-4000-8000-000000000000";

const { d1, r2 } = hostingConfig;

// macOS Seatbelt blocks FSEvents, so Codex previews need polling for HMR.
const isCodexSeatbeltSandbox = process.env.CODEX_SANDBOX === "seatbelt";

// Le serveur de développement est installé à la racine du projet : le watcher
// de Vite suivrait sinon les productions locales (rendus HyperFrames, jobs de
// vectorisation, bundles, machine virtuelle Python d’InaSpeech, maquettes
// HTML). Chaque fichier touché déclenche un rechargement parasite, et un
// redémarrage du serveur provoque une course connue dans
// @cloudflare/vite-plugin (« fetch failed / ECONNRESET » sur workerd) qui
// arrête `vinext dev`. Ces dossiers sont des sorties, jamais des sources.
const ignoredWatchGlobs = [
  "**/.venv-video-tools/**",
  "**/.venv-ina-speech/**",
  "**/native/**/target/**",
  "**/native/**/runtime/**",
  "**/models/**",
  "**/project/**",
  "**/work/**",
  "**/design/**",
  "**/memory/**",
  "**/.wrangler/**",
  "**/.vinext/**",
  "**/node_modules/**",
  "**/.git/**",
];

const serverConfig = {
  watch: {
    ignored: ignoredWatchGlobs,
    ...(isCodexSeatbeltSandbox
      ? { useFsEvents: false, usePolling: true }
      : {}),
  },
};

const localBindingConfig = {
  main: "./worker/index.ts",
  compatibility_flags: ["nodejs_compat"],
  d1_databases: d1
    ? [
        {
          binding: d1,
          database_name: "site-creator-d1",
          database_id: SITE_CREATOR_PLACEHOLDER_DATABASE_ID,
        },
      ]
    : [],
  r2_buckets: r2
    ? [
        {
          binding: r2,
          bucket_name: "site-creator-r2",
        },
      ]
    : [],
};

export default defineConfig(async () => {
  // Keep Wrangler and Miniflare state project-local. These are non-secret tool
  // settings; application environment belongs in ignored `.env*` files.
  process.env.WRANGLER_WRITE_LOGS ??= "false";
  process.env.WRANGLER_LOG_PATH ??= ".wrangler/logs";
  // Le registre global peut conserver le port de debug d'un ancien workerd.
  // Au redémarrage, @cloudflare/vite-plugin réutilise alors ce port fermé et
  // `fetchWorkerExportTypes` échoue avec ECONNRESET. Un registre isolé par
  // processus force Miniflare à publier un endpoint neuf sans toucher à
  // l'état durable Wrangler/D1 du projet.
  process.env.MINIFLARE_REGISTRY_PATH ??= path.join(
    process.cwd(),
    ".wrangler",
    "registry",
    `dev-${process.pid}`,
  );

  // Miniflare télécharge les métadonnées `Request.cf` depuis
  // https://workers.cloudflare.com/cf.json à chaque démarrage (cache expiré
  // après 30 jours). Hors réseau ou derrière un pare-feu, le fetch expire après
  // 3 s et vinext affiche « Unable to fetch the `Request.cf` object » avant
  // de retomber sur un placeholder. L'application ne lit jamais `request.cf`,
  // donc le fetch est désactivé : Miniflare utilise directement le placeholder.
  process.env.CLOUDFLARE_CF_FETCH_ENABLED ??= "false";

  // Wrangler snapshots its log path while the Cloudflare plugin is imported.
  const { cloudflare } = await import("@cloudflare/vite-plugin");

  return {
    server: serverConfig,
    plugins: [
      vinext(),
      sites(),
      cloudflare({
        viteEnvironment: { name: "rsc", childEnvironments: ["ssr"] },
        config: localBindingConfig,
        inspectorPort: false,
      }),
    ],
  };
});
