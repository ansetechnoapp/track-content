import { existsSync, readdirSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { defineConfig, type Plugin } from 'vite';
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
      console.log(`[ui-v2] build multi-chunks: ${assets.length} fichiers dans dist/assets/`);
    },
  };
}

export default defineConfig({
  plugins: [svelte(), verifyMultiChunkBuild()],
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
          if (id.includes('/node_modules/svelte/') || id.includes('\\node_modules\\svelte\\')) {
            return 'vendor-svelte';
          }
        },
      },
    },
  },
});
