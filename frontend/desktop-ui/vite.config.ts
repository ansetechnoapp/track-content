import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { build, defineConfig, type Plugin } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

function verifyMultiChunkBuild(): Plugin {
  let outDir = 'dist';
  return {
    name: 'track-content-verify-multi-chunk-build',
    apply: 'build',
    configResolved(config) {
      outDir = resolve(config.root, config.build.outDir);
    },
    closeBundle() {
      const indexPath = join(outDir, 'index.html');
      const assetsDir = join(outDir, 'assets');
      if (!existsSync(indexPath) || !existsSync(assetsDir)) {
        throw new Error('[ui-v2] build incomplet: dist/index.html ou dist/assets/ manquant.');
      }

      const assets = readdirSync(assetsDir).filter((file) => statSync(join(assetsDir, file)).isFile());
      if (!assets.some((file) => file.endsWith('.js'))) {
        throw new Error('[ui-v2] build incomplet: aucun chunk JavaScript dans dist/assets/.');
      }
      const html = readFileSync(indexPath, 'utf8');
      const entryMatch = html.match(/<script\b[^>]*\bsrc=["']([^"']+\.js)["']/i);
      if (!entryMatch) {
        throw new Error('[ui-v2] build incomplet: chunk JavaScript d’entrée introuvable dans dist/index.html.');
      }
      const entryPath = resolve(outDir, entryMatch[1].replace(/^\.\//, ''));
      if (!existsSync(entryPath)) {
        throw new Error(`[ui-v2] build incomplet: chunk JavaScript d’entrée absent: ${entryMatch[1]}`);
      }
      const entryJsBytes = statSync(entryPath).size;
      if (entryJsBytes > 205 * 1024) {
        throw new Error(`[ui-v2] chunk d’entrée trop volumineux: ${entryJsBytes} octets (limite 205 KB).`);
      }
      console.log(`[ui-v2] build multi-chunks: ${assets.length} fichiers dans dist/assets/`);
    },
  };
}

/**
 * Second produit du même code source : le moteur de scène en un seul fichier, sans Svelte.
 * L’export le charge dans `tc-osr-stage.html`, donc il dessine comme l’aperçu par construction.
 */
function buildSceneEngine(): Plugin {
  let root = '.';
  return {
    name: 'track-content-build-scene-engine',
    apply: 'build',
    configResolved(config) {
      root = config.root;
    },
    async closeBundle() {
      // Le moteur de scène est livré avec le Desktop, hors du dossier de l’interface.
      const desktopRoot = ['../../backend/desktop', '../../native/track-content-desktop']
        .map((candidate) => resolve(root, candidate))
        .find((candidate) => existsSync(join(candidate, 'Cargo.toml')));
      if (!desktopRoot) throw new Error('[ui-v2] dossier Desktop introuvable à côté de l’interface.');
      const outDir = join(desktopRoot, 'resources', 'motion-runtimes');
      await build({
        configFile: false,
        root,
        publicDir: false,
        logLevel: 'warn',
        build: {
          outDir,
          emptyOutDir: false,
          target: 'es2022',
          sourcemap: false,
          minify: 'esbuild',
          lib: {
            entry: resolve(root, 'src/lib/scene-engine/stageRuntime.ts'),
            formats: ['iife'],
            name: 'TrackContentSceneEngine',
            fileName: () => 'tc-scene-engine.js',
          },
        },
      });
      const bytes = statSync(join(outDir, 'tc-scene-engine.js')).size;
      console.log(`[ui-v2] moteur de scène partagé: ${bytes} octets dans motion-runtimes/tc-scene-engine.js`);
    },
  };
}

export default defineConfig({
  plugins: [svelte(), verifyMultiChunkBuild(), buildSceneEngine()],
  base: './',
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    assetsDir: 'assets',
    target: 'es2022',
    sourcemap: false,
    chunkSizeWarningLimit: 500,
    rollupOptions: {
      output: {
        manualChunks(id) {
          const normalizedId = id.replaceAll('\\', '/');
          if (normalizedId.includes('/node_modules/svelte/')) {
            return 'vendor-svelte';
          }
          if (
            [
              '/src/lib/studio.svelte.ts',
              '/src/lib/autopilot.svelte.ts',
              '/src/lib/workspaceHub.svelte.ts',
              '/src/lib/workspaceLeases.svelte.ts',
              '/src/lib/creatorsRadar.svelte.ts',
              '/src/lib/skillsHub.svelte.ts',
              '/src/lib/voiceStudio.svelte.ts',
              '/src/lib/comparison.svelte.ts',
            ].some((suffix) => normalizedId.endsWith(suffix))
          ) {
            return 'ui-shell-stores';
          }
        },
      },
    },
  },
});
