#!/usr/bin/env node
// Relève dans le code Rust toutes les actions du pont interne de l’interface.
// `--write` met à jour schemas/ui-rpc-methods.v1.json; sans option, vérifie.
import { readdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
export const catalogPath = path.join(root, 'schemas/ui-rpc-methods.v1.json');

// Ces actions remplacent un choix de l’utilisateur : approuver, trancher, publier un accord.
const USER_DECISIONS = new Set([
  'active_planner.apply_review_batch', 'active_planner.review_policy.set', 'autopilot.decisions.resolve',
  'production.decide_review', 'scripts.approve_and_run', 'studio.audio.project_result_review',
  'studio.audio.voice.sessions.review', 'studio.design.approve_board', 'studio.timeline_diff.resolve',
  'studio.video_review.correction_review', 'workspace.lease.force_unlock',
  'studio.design.accept_correction', 'studio.design.dismiss_comment', 'studio.design.request_rework',
  'studio.storyboard.accept_correction', 'studio.storyboard.approve_act', 'studio.storyboard.approve_all',
  'studio.storyboard.dismiss_comment', 'studio.storyboard.reopen_comment', 'studio.storyboard.request_rework',
  'studio.storyboard.set_pause_policy', 'studio.storyboard.set_verdict', 'vision.apply', 'vision.policy.set',
]);
// Le montage a un historique d’annulation : ses suppressions de clips restent libres.
const UNDOABLE = /^studio\.(composition\.(?!delete$)|adjustment_layer\.|stage\.|sequence\.remove_clip|text_audio\.|transcript\.)/;
const IRREVERSIBLE = /\.(delete|purge|hard_delete|disconnect|delete_api_key)$|^creators\.remove$|^studio\.media\.proxies\.clear$|\.retention\.cleanup$/;

function gate(method) {
  if (USER_DECISIONS.has(method)) return 'user_decision';
  return IRREVERSIBLE.test(method) && !UNDOABLE.test(method) ? 'irreversible' : null;
}

async function rustFiles(directory) {
  const entries = await readdir(directory, { withFileTypes: true, recursive: true });
  return entries.filter((entry) => entry.isFile() && entry.name.endsWith('.rs') && !/tests?\.rs$/.test(entry.name))
    .map((entry) => path.join(entry.parentPath, entry.name)).sort();
}

const withoutTests = (source) => source.split(/\n#\[cfg\(test\)\]\nmod /)[0];

function paramsIn(source) {
  const names = new Set();
  for (const pattern of [/\.get\(\s*"([A-Za-z][A-Za-z0-9_]*)"\s*\)/g, /\bparams,\s*"([A-Za-z][A-Za-z0-9_]*)"/g]) {
    for (const [, name] of source.matchAll(pattern)) names.add(name);
  }
  // Plusieurs orthographes acceptées : la première est la forme de référence.
  for (const [, name] of source.matchAll(/\bparams,\s*&\[\s*"([A-Za-z][A-Za-z0-9_]*)"/g)) names.add(name);
  return names;
}

export async function buildCatalog() {
  const sources = [];
  for (const file of await rustFiles(path.join(root, 'src/ui_bridge'))) {
    sources.push(withoutTests((await readFile(file, 'utf8')).replaceAll('\r\n', '\n')));
  }
  const bodies = new Map();
  for (const source of sources) {
    const starts = [...source.matchAll(/^(?:pub(?:\([^)]*\))? )?fn ([a-z_0-9]+)/gm)];
    starts.forEach((match, index) => {
      const known = bodies.get(match[1]) ?? '';
      bodies.set(match[1], known + source.slice(match.index, starts[index + 1]?.index));
    });
  }
  const methods = new Map();
  for (const source of sources) {
    const arms = [...source.matchAll(/^ +((?:\| )?"[a-z_0-9]+(?:\.[a-z_0-9]+)+"(?:\s*\|\s*"[a-z_0-9.]+")*)\s*(?:if [^=]+)?=>/gm)];
    arms.forEach((arm, index) => {
      const body = source.slice(arm.index + arm[0].length, arms[index + 1]?.index);
      const params = paramsIn(body);
      for (const [, name] of body.matchAll(/\b([a-z_0-9]+)\(/g)) {
        if (/^(handle|rpc)_/.test(name)) for (const param of paramsIn(bodies.get(name) ?? '')) params.add(param);
      }
      for (const [, method] of arm[1].matchAll(/"([^"]+)"/g)) {
        methods.set(method, new Set([...(methods.get(method) ?? []), ...params]));
      }
    });
  }
  return {
    schema_version: 1,
    methods: [...methods].sort(([a], [b]) => (a < b ? -1 : 1))
      .map(([method, params]) => ({ method, params: [...params].sort(), gate: gate(method) })),
  };
}

const render = (catalog) => `{\n  "schema_version": 1,\n  "methods": [\n${
  catalog.methods.map((entry) => `    ${JSON.stringify(entry)}`).join(',\n')}\n  ]\n}\n`;

export async function checkCatalog() {
  const expected = render(await buildCatalog());
  const current = (await readFile(catalogPath, 'utf8').catch(() => '')).replaceAll('\r\n', '\n');
  return { expected, current, fresh: expected === current };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { expected, fresh } = await checkCatalog();
  if (process.argv.includes('--write')) {
    await writeFile(catalogPath, expected, 'utf8');
    console.log(`${JSON.parse(expected).methods.length} actions écrites dans ${path.relative(root, catalogPath)}.`);
  } else if (!fresh) {
    console.error('Catalogue des actions périmé : lancer « pnpm run desktop:rpc-catalog ».');
    process.exitCode = 1;
  }
}
