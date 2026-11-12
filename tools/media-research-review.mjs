import { access, mkdir, readFile, realpath, stat, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runLocalCommand } from './local-process.mjs';
import { acquireAsset, confinedPath, parseSrt, planCuts, sha256File, validateAsset } from './media-research-core.mjs';

const repo = fileURLToPath(new URL('../', import.meta.url));
const args = process.argv.slice(2);
const argument = key => args[args.indexOf(key) + 1];
if (!args.includes('--manifest')) throw new Error('Utilisation : --manifest <recherche.json> [--acquire]');
const manifestPath = confinedPath(repo, argument('--manifest'));
const realManifest = await realpath(manifestPath);
confinedPath(repo, realManifest);
const root = path.dirname(realManifest);
const manifest = JSON.parse(await readFile(realManifest, 'utf8'));
const acquire = args.includes('--acquire') || (args.includes('--mode') && argument('--mode') === 'acquire');
const acquireOnly = args.includes('--acquire-only');
if (args.includes('--mode') && !['review', 'acquire'].includes(argument('--mode'))) throw new Error('Mode review ou acquire requis.');
if (acquireOnly && !acquire) throw new Error('--acquire-only exige aussi --acquire.');
if (manifest.format !== 'track-content-media-acquisition-v1' || manifest.schemaVersion !== 1 || !Array.isArray(manifest.assets) || manifest.assets.length > 20) throw new Error('Manifeste acquisition v1 requis, 20 médias maximum.');
const ids = new Set();
// Validate every entry before any acquisition or output.
for (const asset of manifest.assets) {
  validateAsset(asset, root);
  if (ids.has(asset.id)) throw new Error('Identifiant média dupliqué.');
  ids.add(asset.id);
}
if (acquireOnly) {
  const acquired = [];
  for (const asset of manifest.assets) {
    const local = validateAsset(asset, root);
    let receipt = null;
    try { await access(local); }
    catch (error) {
      if (error.code !== 'ENOENT') throw error;
      await mkdir(path.dirname(local), { recursive: true });
      confinedPath(root, path.join(await realpath(path.dirname(local)), '.media-research-path-check'));
      receipt = await acquireAsset(asset, local);
      await writeFile(local + '.receipt.json', JSON.stringify({ assetId: asset.id, sourceUrl: asset.sourceUrl, ...receipt }, null, 2), { flag: 'wx' });
    }
    confinedPath(root, await realpath(local));
    const digest = await sha256File(local);
    if (asset.sha256 && asset.sha256 !== digest) throw new Error('Empreinte différente : ' + asset.id);
    acquired.push({ id: asset.id, localPath: path.relative(root, local).replaceAll('\\', '/'), bytes: (await stat(local)).size, sha256: digest, ...(receipt || {}) });
  }
  console.log(JSON.stringify({ acquisitionOnly: true, manifest: path.relative(repo, realManifest).replaceAll('\\', '/'), assets: acquired }));
  process.exit(0);
}
const runtime = path.resolve(repo, 'native/track-content-desktop/runtime');
const ffprobe = process.env.TRACK_CONTENT_DESKTOP_FFPROBE_PATH || path.join(runtime, 'ffprobe.exe');
const ffmpeg = process.env.TRACK_CONTENT_DESKTOP_FFMPEG_PATH || path.join(runtime, 'ffmpeg.exe');
await Promise.all([access(ffprobe), access(ffmpeg)]);
const output = path.join(root, 'review');
await mkdir(output, { recursive: true });
const reviewed = [];
for (const asset of manifest.assets) {
  const local = validateAsset(asset, root);
  let receipt = null;
  try { await access(local); }
  catch (error) {
    if (error.code !== 'ENOENT' || !acquire) throw error;
    await mkdir(path.dirname(local), { recursive: true });
    confinedPath(root, path.join(await realpath(path.dirname(local)), '.media-research-path-check'));
    receipt = await acquireAsset(asset, local);
    // Persist receipt before inspection so an interrupted run remains traceable.
    await writeFile(local + '.receipt.json', JSON.stringify({ assetId: asset.id, sourceUrl: asset.sourceUrl, ...receipt }, null, 2), { flag: 'wx' });
  }
  confinedPath(root, await realpath(local));
  const digest = await sha256File(local);
  if (asset.sha256 && asset.sha256 !== digest) throw new Error('Empreinte différente : ' + asset.id);
  const probe = await runLocalCommand(ffprobe, ['-v', 'error', '-show_entries', 'format=duration:stream=codec_type,codec_name,width,height,avg_frame_rate', '-of', 'json', local], { timeoutMs: 15000 });
  if (probe.code) throw new Error(probe.stderr);
  const metadata = JSON.parse(probe.stdout);
  if (!metadata.streams?.some(stream => stream.codec_type === 'video')) throw new Error('Aucune image décodable : ' + asset.id);
  const preview = path.join(output, asset.id + '.jpg');
  const snapshot = await runLocalCommand(ffmpeg, ['-hide_banner', '-y', ...(asset.kind === 'video' ? ['-ss', '0'] : []), '-threads', '2', '-i', local, '-frames:v', '1', '-vf', 'scale=640:-2', '-threads', '2', preview], { timeoutMs: 30000, resources: { profile: 'render', memoryMiB: 512, cpuThreads: 2, locks: ['heavy-render'] } });
  if (snapshot.code) throw new Error(snapshot.stderr);
  reviewed.push({ ...asset, ...receipt, bytes: (await stat(local)).size, sha256: digest, probe: metadata, preview: path.relative(root, preview).replaceAll('\\', '/') });
}
const transcriptResults = [];
for (const transcript of manifest.transcripts || []) {
  const source = confinedPath(root, transcript.localPath);
  confinedPath(root, await realpath(source));
  const cues = parseSrt(await readFile(source, 'utf8'));
  const result = { ...transcript, sha256: await sha256File(source), cueCount: cues.length, cues, cuts: transcript.query ? planCuts(cues, transcript.query, transcript.handles || {}) : [] };
  transcriptResults.push(result);
}
const report = { ...manifest, reviewedAt: new Date().toISOString(), assets: reviewed, transcripts: transcriptResults };
await writeFile(path.join(output, 'report.json'), JSON.stringify(report, null, 2));
const escape = value => String(value).replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const timecode = value => { const ms = Math.round(value); return [Math.floor(ms / 3600000), Math.floor(ms / 60000) % 60, Math.floor(ms / 1000) % 60].map(v => String(v).padStart(2, '0')).join(':') + ',' + String(ms % 1000).padStart(3, '0'); };
const cards = reviewed.map(asset => `<article><h2>${escape(asset.title)}</h2>${asset.kind === 'video' ? `<video controls preload="metadata" poster="/${escape(asset.preview)}" src="/${escape(asset.localPath)}"></video>` : `<img alt="${escape(asset.title)}" src="/${escape(asset.localPath)}">`}<p>${escape(asset.creator)} · ${escape(asset.licenseName)}<br>${asset.usage === 'reference_only' ? 'Référence personnelle — droits de publication non établis' : 'Candidat de production — vérifier les conditions pour le montage choisi'}</p>${asset.licenseVerificationBasis ? `<p>${escape(asset.licenseVerificationBasis)}</p>` : ''}${asset.attribution ? `<p>${escape(asset.attribution)}</p>` : ''}${asset.provider === 'blender' ? '<p>Extrait de Sintel — Blender Foundation / équipe Durian, CC BY 3.0. Coupe et réduction à 960 px. Conserver le générique demandé par l’auteur avant publication.</p>' : ''}<a href="/${escape(asset.localPath)}" download>Télécharger le fichier</a> · <a href="${escape(asset.sourceUrl)}" target="_blank" rel="noreferrer">Source</a> · <a href="${escape(asset.licenseUrl)}" target="_blank" rel="noreferrer">Licence</a></article>`).join('');
const transcripts = transcriptResults.map(t => `<article><h2>${escape(t.title)}</h2><p>${t.cueCount} segments · ${t.timecodeBasis === 'full_author_movie' ? 'timecodes du film complet' : 'timecodes du clip téléchargé'}</p><a href="/${escape(t.localPath)}" download>Télécharger le SRT</a>${t.cuts.map(cut => `<p><strong>${escape(cut.text)}</strong><br>Coupe : ${timecode(cut.startMs)} → ${timecode(cut.endMs)}<br>À écouter et à revoir avant montage.</p>`).join('')}${t.timingNote ? '<p>Écart constaté : le SRT Clip.Cafe est décalé de 0,5 s par rapport à la page. Vérifier l’alignement sonore.</p>' : ''}</article>`).join('');
const html = `<!doctype html><html lang="fr"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Tests B-roll — Track Content</title><style>body{margin:0;background:#10191a;color:#eef4ef;font:16px system-ui;padding:28px}main{max-width:1200px;margin:auto}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(290px,1fr));gap:20px}article{padding:20px;background:#20312b;border-radius:16px}h2{font-size:20px}video,img{width:100%;height:250px;object-fit:contain;background:#000;border-radius:8px}a{color:#b8edb6}pre{white-space:pre-wrap;overflow-wrap:anywhere}p{line-height:1.5}</style><main><h1>Tests réels de recherche B-roll</h1><p>${escape(manifest.topic)} · sources, fichiers contrôlés et coupes proposées</p><p><a href="/review/report.json" download>Télécharger le manifeste et les contrôles</a>${manifest.youtubeTranscript ? ` · <a href="/${escape(manifest.youtubeTranscript)}" download>Transcription YouTube timecodée</a>` : ''}</p><section class="grid">${cards}${transcripts}</section></main></html>`;
await writeFile(path.join(output, 'gallery.html'), html);
console.log(JSON.stringify({ report: path.join(output, 'report.json'), gallery: path.join(output, 'gallery.html'), assets: reviewed.length, transcriptFiles: transcriptResults.length }));
