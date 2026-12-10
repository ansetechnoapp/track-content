import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { defineConfig, type Plugin } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

/**
 * UiBridgeServer sert `dist/` depuis le disque et embarque `dist/index.html`
 * dans le binaire (`include_str!`). Un bundle multi-fichiers casserait ce
 * repli autonome : ce plugin inline les assets de l'entrée dans index.html.
 * Il échoue explicitement si un chunk séparé subsiste, pour ne jamais livrer
 * silencieusement une UI incomplète.
 */
function inlineEntryAssets(): Plugin {
  let outDir = 'dist';
  return {
    name: 'track-content-inline-entry-assets',
    apply: 'build',
    configResolved(config) {
      outDir = resolve(config.root, config.build.outDir);
    },
    async closeBundle() {
      const indexPath = join(outDir, 'index.html');
      if (!existsSync(indexPath)) return;
      let html = readFileSync(indexPath, 'utf8');

      const inlinedScripts = new Set<string>();
      html = html.replace(
        /<script([^>]*?)\ssrc="\.?\/?(assets\/[^"]+\.js)"([^>]*)><\/script>/g,
        (_match, before: string, file: string, after: string) => {
          const code = readFileSync(join(outDir, file), 'utf8').replace(/<\/script/gi, '<\\/script');
          inlinedScripts.add(file);
          const isModule = /type="module"/.test(`${before} ${after}`);
          return `<script${isModule ? ' type="module"' : ''}>\n${code}\n</script>`;
        },
      );

      html = html.replace(
        /<link([^>]*?)\shref="\.?\/?(assets\/[^"]+\.css)"([^>]*)>/g,
        (match, before: string, file: string, after: string) => {
          if (!/rel="stylesheet"/.test(`${before} ${after}`)) return match;
          const css = readFileSync(join(outDir, file), 'utf8');
          return `<style>\n${css}\n</style>`;
        },
      );

      html = html.replace(/\s*<link[^>]*rel="modulepreload"[^>]*>/g, '');

      const leftover = [...html.matchAll(/(?:src|href)="\.?\/?(assets\/[^"]+)"/g)].map((m) => m[1]);
      if (leftover.length > 0) {
        throw new Error(
          `Build non autonome : assets encore référencés (${leftover.join(', ')}). ` +
            'Éviter les imports dynamiques pour garder un dist/index.html embarquable.',
        );
      }

      for (let attempt = 0; ; attempt++) {
        try {
          writeFileSync(indexPath, html);
          break;
        } catch (err) {
          const code = (err as NodeJS.ErrnoException)?.code;
          if (attempt < 5 && (code === 'UNKNOWN' || code === 'EBUSY' || code === 'EPERM' || code === 'EACCES')) {
            await new Promise((r) => setTimeout(r, 50 * (attempt + 1)));
            continue;
          }
          throw err;
        }
      }
      console.log(`[ui-v2] index.html autonome (${inlinedScripts.size} script(s) inliné(s))`);
    },
  };
}

export default defineConfig({
  plugins: [svelte(), inlineEntryAssets()],
  base: './',
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    assetsDir: 'assets',
    target: 'es2022',
    sourcemap: false,
  },
});
