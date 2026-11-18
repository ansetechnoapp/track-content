import { sites } from "@openai/sites-vite-plugin";
import vinext from "vinext";
import path from "node:path";
import { readFile } from "node:fs/promises";
import { defineConfig } from "vite";
import hostingConfig from "./.openai/hosting.json" with { type: "json" };

const SITE_CREATOR_PLACEHOLDER_DATABASE_ID =
  "00000000-0000-4000-8000-000000000000";

const { d1, r2 } = hostingConfig;

// macOS Seatbelt blocks FSEvents, so Codex previews need polling for HMR.
const isCodexSeatbeltSandbox = process.env.CODEX_SANDBOX === "seatbelt";

// Contenus locaux qui ne font pas partie du serveur web. Vite ne lit pas
// .gitignore et certains de ces dossiers contiennent des profils, médias et
// résultats volumineux. Le filtre compare le premier segment au checkout,
// qu'il reçoive un chemin relatif ou absolu; les routes homonymes sous `app/`
// restent donc surveillées.
const ignoredRootWorkspaceDirectoryNames = new Set(
  [
    ".local",
    ".next",
    ".tmp",
    ".vite",
    "Microsoft",
    "_site-publish",
    "analysis",
    "artifacts",
    "dist",
    "generated_images",
    "media",
    "outputs",
    "target",
    "tmp",
  ].map((name) => name.toLowerCase()),
);
const projectRoot = path.resolve(process.cwd());
const ignoreRootWorkspaceDirectory = (filePath: string) => {
  // Node/Chokidar may report extended Windows paths; path.relative cannot
  // compare `\\?\C:\...` with the normal checkout path until that prefix is
  // removed.
  const hasExtendedWindowsPrefix =
    filePath.startsWith("\\\\?\\") || filePath.startsWith("//?/");
  const normalizedPath = hasExtendedWindowsPrefix
    ? filePath.slice(4)
    : filePath;
  const relativePath = path.relative(
    projectRoot,
    path.resolve(projectRoot, normalizedPath),
  );
  const rootDirectoryName = relativePath.split(path.sep, 1)[0]?.toLowerCase();
  return rootDirectoryName
    ? rootDirectoryName.startsWith(".venv-") ||
      ignoredRootWorkspaceDirectoryNames.has(rootDirectoryName)
    : false;
};
const ignoreMemoryFilesExceptIndex = (filePath: string) => {
  const hasExtendedWindowsPrefix =
    filePath.startsWith("\\\\?\\") || filePath.startsWith("//?/");
  const normalizedPath = hasExtendedWindowsPrefix
    ? filePath.slice(4)
    : filePath;
  const relativePath = path
    .relative(projectRoot, path.resolve(projectRoot, normalizedPath))
    .replaceAll("\\", "/")
    .toLowerCase();
  if (relativePath === "memory") return false;
  return relativePath.split("/").includes("memory") && relativePath !== "memory/index.md";
};

// Le serveur de développement est installé à la racine du projet : le watcher
// de Vite suivrait sinon les productions locales (rendus HyperFrames, jobs de
// vectorisation, bundles, machine virtuelle Python d’InaSpeech, maquettes
// HTML). `native/` contient l’application de bureau Rust, indépendante des
// sources web. Le watcher ignore ces dossiers volumineux pour éviter les
// rechargements parasites. Un redémarrage peut aussi déclencher une course
// connue dans @cloudflare/vite-plugin (« fetch failed / ECONNRESET » sur
// workerd) et arrêter `vinext dev`.
const ignoredWatchGlobs = [
  "**/.venv-video-tools/**",
  "**/.venv-ina-speech/**",
  "**/native/**",
  "**/models/**",
  "**/project/**",
  "**/work/**",
  "**/design/**",
  "**/.wrangler/**",
  "**/.vinext/**",
  "**/node_modules/**",
  "**/.git/**",
];

const serverConfig = {
  strictPort: true,
  watch: {
    ignored: [
      ignoreRootWorkspaceDirectory,
      ignoreMemoryFilesExceptIndex,
      ...ignoredWatchGlobs,
    ],
    ...(isCodexSeatbeltSandbox
      ? { useFsEvents: false, usePolling: true }
      : {}),
  },
};

const localBindingConfig = {
  main: "./worker/index.ts",
  compatibility_flags: ["nodejs_compat"],
  vars: (process.env.TRACK_WORKTREE_ID
    ? { TRACK_WORKTREE_ID: process.env.TRACK_WORKTREE_ID }
    : {}) as Record<string, string>,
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
      {
        name: "track-memory-index-text",
        enforce: "pre",
        async load(id: string) {
          // Vinext's RSC invalidation also loads this dependency without ?raw.
          // Both module IDs must keep the same Markdown-as-text contract.
          const [file, query = ""] = id.split("?", 2);
          if (new URLSearchParams(query).has("url")
            || path.resolve(file) !== path.join(projectRoot, "memory", "index.md")) return null;
          const content = await readFile(path.join(projectRoot, "memory", "index.md"), "utf8");
          return `export default ${JSON.stringify(content)};`;
        },
      },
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
