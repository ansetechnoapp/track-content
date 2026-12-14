#!/usr/bin/env node
/**
 * Outil intégré de capture précise de Track Content Desktop (UI v2) pour agents IA.
 *
 * Exemples :
 *   node tools/ui-v2-capture.mjs --list
 *   node tools/ui-v2-capture.mjs --inspect --screen editing_studio --view montage_video
 *   node tools/ui-v2-capture.mjs --screen settings --settings-tab google_drive --viewport 1920x1028 --out work/settings.png
 *   node tools/ui-v2-capture.mjs --screen editing_studio --view montage_video --panel Texte --selector ".montage-left" --out work/panel-texte.png
 *   node tools/ui-v2-capture.mjs --preset all-screens --out-dir Ecran
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { acquireUiBridge } from './ui-v2-capture/bridge-session.mjs';
import { launchHeadlessBrowser } from './ui-v2-capture/cdp-client.mjs';
import { buildAllScreensPlan, getCatalogSummary } from './ui-v2-capture/catalog.mjs';

const REPO_ROOT = path.resolve(fileURLToPath(new URL('..', import.meta.url)));

function parseArgs(argv) {
  const opts = {
    list: false,
    inspect: false,
    preset: null,
    batch: null,
    out: null,
    outDir: null,
    receipt: false,
    executable: null,
    browser: null,
    noLive: false,
    devUrl: null,
    project: null,
    screen: null,
    view: null,
    plannerMode: null,
    activityDrawer: null,
    activityBarPosition: null,
    projectsTab: null,
    viewport: '1360x860',
    sidebar: null,
    dock: null,
    dockSide: null,
    dockExpanded: false,
    panel: null,
    libraryDrawer: false,
    expandedPreview: false,
    settingsTab: null,
    theme: 'light',
    density: null,
    popover: null,
    createModal: false,
    commandPalette: false,
    workspaceHubTab: null,
    jobsTray: false,
    clickText: [],
    clickSelector: [],
    selector: null,
    padding: 0,
    clip: null,
    waitMs: 180,
    keepToasts: false,
  };

  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    const next = () => {
      if (i + 1 >= argv.length) throw new Error(`Option manquante après ${arg}`);
      return argv[++i];
    };
    switch (arg) {
      case '--':
        break;
      case '--help':
      case '-h':
        printHelp();
        process.exit(0);
      case '--list':
        opts.list = true;
        break;
      case '--inspect':
        opts.inspect = true;
        break;
      case '--preset':
        opts.preset = next();
        break;
      case '--batch':
        opts.batch = next();
        break;
      case '--out':
        opts.out = next();
        break;
      case '--out-dir':
        opts.outDir = next();
        break;
      case '--receipt':
        opts.receipt = true;
        break;
      case '--executable':
        opts.executable = next();
        break;
      case '--browser':
        opts.browser = next();
        break;
      case '--no-live':
        opts.noLive = true;
        break;
      case '--dev-url':
        opts.devUrl = next();
        break;
      case '--project':
        opts.project = next();
        break;
      case '--screen':
        opts.screen = next();
        break;
      case '--view':
        opts.view = next();
        break;
      case '--planner-mode':
        opts.plannerMode = next();
        break;
      case '--activity-drawer':
        opts.activityDrawer = next();
        break;
      case '--activity-bar':
        opts.activityBarPosition = next();
        break;
      case '--projects-tab':
        opts.projectsTab = next();
        break;
      case '--viewport':
        opts.viewport = next();
        break;
      case '--sidebar':
        opts.sidebar = next();
        break;
      case '--dock':
        opts.dock = next();
        break;
      case '--dock-side':
        opts.dockSide = next();
        break;
      case '--dock-expanded':
        opts.dockExpanded = true;
        break;
      case '--panel':
        opts.panel = next();
        break;
      case '--library-drawer':
        opts.libraryDrawer = true;
        break;
      case '--expanded-preview':
        opts.expandedPreview = true;
        break;
      case '--settings-tab':
        opts.settingsTab = next();
        break;
      case '--theme':
        opts.theme = next();
        break;
      case '--density':
        opts.density = next();
        break;
      case '--popover':
        opts.popover = next();
        break;
      case '--create-modal':
        opts.createModal = true;
        break;
      case '--command-palette':
        opts.commandPalette = true;
        break;
      case '--workspace-hub':
        opts.workspaceHubTab = next();
        break;
      case '--jobs-tray':
        opts.jobsTray = true;
        break;
      case '--click-text':
        opts.clickText.push(next());
        break;
      case '--click-selector':
        opts.clickSelector.push(next());
        break;
      case '--selector':
        opts.selector = next();
        break;
      case '--padding':
        opts.padding = Number(next()) || 0;
        break;
      case '--clip':
        opts.clip = next();
        break;
      case '--wait-ms':
        opts.waitMs = Number(next()) || 180;
        break;
      case '--keep-toasts':
        opts.keepToasts = true;
        break;
      default:
        throw new Error(`Argument inconnu : ${arg} (utilisez --help)`);
    }
  }
  return opts;
}

function printHelp() {
  console.log(`Usage: node tools/ui-v2-capture.mjs [options]

Modes :
  --list                          Affiche le catalogue JSON des écrans, vues, panneaux et popovers
  --inspect                       Inspecte l’état et les zones DOM (landmarks) d’un écran
  --out <fichier.png>             Capture unitaire précise
  --batch <manifest.json>         Capture en lot depuis un fichier JSON
  --preset all-screens --out-dir <dossier>
                                  Capture tous les écrans sous tous les angles classés par dossier

Options de ciblage :
  --screen <id>                   Écran (editing_studio, home, planner_canvas, agent_scripts, production, settings, browser, motion, hyperframes_studio, projects, import)
  --view <id>                     Vue Studio (montage_video, reference_comparison, timeline, text_audio_workshop, audio_workshop, script_visuals, rhythm, code_artefacts, frame_review, video_review)
  --planner-mode <mode>           Mode Planificateur actif (channel, forge, plan)
  --activity-drawer <id>          Tiroir Barre d’activité (studio, projects, agents, workspaces, activity)
  --activity-bar <pos>            Position Barre d’activité (bottom, side, top, hidden)
  --projects-tab <tab>            Onglet Projets & Médias (projects, media, import)
  --project <folderId|projectId>  Projet actif (ex: 00000016)
  --viewport <WxH>                Résolution (défaut: 1360x860, ex: 1920x1028)
  --sidebar open|closed           État de la barre latérale
  --dock closed|home|dossier|terminal|ports|journal|media_viewer|browser
  --dock-side right|bottom        Ancrage du panneau partagé
  --dock-expanded                 Agrandir le panneau partagé
  --panel <nom>                   Onglet gauche Montage (Médias, Texte, Effects, Template, Skills, Séquences)
  --library-drawer                Ouvrir le tiroir Bibliothèque
  --settings-tab <id>             Onglet Paramètres (overview, google_drive, appearance, system)
  --theme light|dark|auto         Thème visuel (défaut: light)
  --density standard|compact      Densité UI
  --popover <kind>                Ouvrir un popover (app-menu, section-selector, create-menu, messages, studio-views, new-tab, drive, context, work-panel-add)
  --create-modal                  Ouvrir la modale Nouveau projet
  --click-text <texte>            Cliquer un bouton/onglet par son libellé (répétable)
  --click-selector <css>          Cliquer un sélecteur CSS (répétable)

Options de recadrage précis :
  --selector <css>                Capture uniquement le rectangle de cet élément DOM
  --padding <px>                  Marge autour de --selector (défaut: 0)
  --clip <x,y,w,h>                Recadrage pixel exact
  --wait-ms <ms>                  Attente de stabilisation après transition (défaut: 180)
  --receipt                       Écrire un reçu .json à côté du PNG
  --executable <chemin>           Chemin vers track-content-desktop*.exe
  --browser <chemin>              Chemin vers msedge.exe ou chrome.exe
  --no-live                       Ignorer une session live et démarrer un pont isolé`);
}

function parseViewport(spec) {
  const match = String(spec || '1360x860').match(/^(\d+)x(\d+)$/i);
  if (!match) throw new Error(`Viewport invalide "${spec}" (attendu WxH, ex: 1920x1028)`);
  return { width: Number(match[1]), height: Number(match[2]) };
}

function parseClip(spec) {
  const parts = String(spec).split(',').map((n) => Number(n.trim()));
  if (parts.length !== 4 || parts.some((n) => !Number.isFinite(n))) {
    throw new Error(`Clip invalide "${spec}" (attendu x,y,w,h)`);
  }
  return { x: parts[0], y: parts[1], width: parts[2], height: parts[3] };
}

async function waitForCaptureApi(cdp, timeoutMs = 20_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const hasApi = await cdp.evaluate('Boolean(window.__TC_CAPTURE__ && typeof window.__TC_CAPTURE__.ready === "function")');
    if (hasApi) {
      const ok = await cdp.evaluate('window.__TC_CAPTURE__.ready(15000)');
      if (ok) return;
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error('window.__TC_CAPTURE__ introuvable. Reconstruisez UI v2 (pnpm build dans native/track-content-desktop/resources/ui-v2).');
}

async function captureOne(cdp, { viewport, state, selector, padding = 0, clip, outPath, receipt = false }) {
  if (viewport) {
    await cdp.setViewport(viewport.width, viewport.height, 1);
  }
  const applyRes = await cdp.evaluate(`window.__TC_CAPTURE__.applyState(${JSON.stringify(state || {})})`);

  let finalClip = clip || null;
  if (!finalClip && selector) {
    const rect = await cdp.evaluate(`window.__TC_CAPTURE__.getElementRect(${JSON.stringify(selector)})`);
    if (!rect) {
      throw new Error(`Sélecteur introuvable ou invisible pour la capture : ${selector}`);
    }
    finalClip = {
      x: Math.max(0, rect.x - padding),
      y: Math.max(0, rect.y - padding),
      width: rect.width + padding * 2,
      height: rect.height + padding * 2,
    };
  }

  const png = await cdp.capturePng({ clip: finalClip });
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, png);

  const info = {
    path: outPath,
    bytes: png.length,
    viewport,
    clip: finalClip,
    warnings: applyRes?.warnings || [],
    clicked: applyRes?.clicked || [],
  };

  if (receipt) {
    const stateSnapshot = await cdp.evaluate('window.__TC_CAPTURE__.inspect()');
    fs.writeFileSync(`${outPath}.json`, JSON.stringify({ ...info, state: stateSnapshot }, null, 2));
  }
  return info;
}

function buildStateFromCli(opts) {
  const state = {
    theme: opts.theme,
    settleMs: opts.waitMs,
    keepToasts: opts.keepToasts,
  };
  if (opts.project) state.project = opts.project;
  if (opts.screen) state.screen = opts.screen;
  if (opts.view) state.studioView = opts.view;
  if (opts.plannerMode) state.plannerMode = opts.plannerMode;
  if (opts.activityDrawer) state.activityDrawer = opts.activityDrawer;
  if (opts.activityBarPosition) state.activityBarPosition = opts.activityBarPosition;
  if (opts.projectsTab) state.projectsTab = opts.projectsTab;
  if (opts.sidebar === 'open') state.sidebarOpen = true;
  if (opts.sidebar === 'closed') state.sidebarOpen = false;
  if (opts.dock === 'closed') {
    state.workPanelVisible = false;
  } else if (opts.dock) {
    state.workPanelVisible = true;
    state.workPanelTab = opts.dock;
  }
  if (opts.dockSide) state.workPanelDock = opts.dockSide;
  if (opts.dockExpanded) state.workPanelExpanded = true;
  if (opts.panel) state.leftTab = opts.panel;
  if (opts.libraryDrawer) state.libraryDrawerOpen = true;
  if (opts.expandedPreview) state.expandedPreviewOpen = true;
  if (opts.settingsTab) state.settingsTab = opts.settingsTab;
  if (opts.density) state.density = opts.density;
  if (opts.popover) state.popover = opts.popover === 'none' ? null : opts.popover;
  if (opts.createModal) state.createModalOpen = true;
  if (opts.commandPalette) state.commandPaletteOpen = true;
  if (opts.workspaceHubTab) state.workspaceHubTab = opts.workspaceHubTab;
  if (opts.jobsTray) state.jobsTrayOpen = true;
  if (opts.clickText.length > 0) state.clickText = opts.clickText;
  if (opts.clickSelector.length > 0) state.clickSelector = opts.clickSelector;
  return state;
}

function writeIndexMarkdown(outDir, manifest) {
  const lines = [
    '# Index des captures UI v2 — Track Content Desktop',
    '',
    `Généré automatiquement par \`tools/ui-v2-capture.mjs\` le ${manifest.generatedAt}.`,
    `Projet actif : \`${manifest.project || 'par défaut'}\` · Thème : \`${manifest.theme}\` · Total généré : **${manifest.totalCaptured}** captures.`,
    '',
    '> Note : le dossier `Montage vidéo/` existant (captures manuelles `1.png`–`12.png`) est conservé intact.',
    '',
  ];

  for (const group of manifest.groups) {
    lines.push(`## ${group.folder}`, '');
    lines.push('| Fichier | Résolution | Angle / État |');
    lines.push('|---|---|---|');
    for (const entry of group.captures) {
      lines.push(`| \`${entry.file}\` | ${entry.viewport.width}×${entry.viewport.height} | ${entry.label} |`);
    }
    lines.push('');
  }
  fs.writeFileSync(path.join(outDir, 'INDEX.md'), lines.join('\n'), 'utf8');
}

async function main() {
  const opts = parseArgs(process.argv.slice(2));

  if (opts.list) {
    console.log(JSON.stringify(getCatalogSummary(), null, 2));
    return;
  }

  if (!opts.inspect && !opts.out && !opts.batch && !opts.preset) {
    printHelp();
    process.exit(2);
  }

  const bridge = await acquireUiBridge({
    repoRoot: REPO_ROOT,
    executable: opts.executable,
    preferLive: !opts.noLive,
    devUrl: opts.devUrl,
  });

  const initialVp = parseViewport(opts.viewport);
  const browser = await launchHeadlessBrowser({
    browserPath: opts.browser,
    width: initialVp.width,
    height: initialVp.height,
  });

  try {
    await browser.cdp.send('Page.navigate', { url: bridge.entryUrl });
    await waitForCaptureApi(browser.cdp);

    if (opts.inspect) {
      const state = buildStateFromCli(opts);
      await browser.cdp.setViewport(initialVp.width, initialVp.height, 1);
      await browser.cdp.evaluate(`window.__TC_CAPTURE__.applyState(${JSON.stringify(state)})`);
      const snapshot = await browser.cdp.evaluate('window.__TC_CAPTURE__.inspect()');
      console.log(JSON.stringify({ ok: true, bridgeMode: bridge.mode, snapshot }, null, 2));
      return;
    }

    if (opts.out) {
      const outPath = path.resolve(opts.out);
      const result = await captureOne(browser.cdp, {
        viewport: initialVp,
        state: buildStateFromCli(opts),
        selector: opts.selector,
        padding: opts.padding,
        clip: opts.clip ? parseClip(opts.clip) : null,
        outPath,
        receipt: opts.receipt,
      });
      console.log(JSON.stringify({ ok: true, bridgeMode: bridge.mode, ...result }, null, 2));
      return;
    }

    if (opts.batch) {
      const manifestPath = path.resolve(opts.batch);
      const batchSpec = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
      const jobs = Array.isArray(batchSpec) ? batchSpec : batchSpec.captures || [];
      const results = [];
      for (const job of jobs) {
        const vp = typeof job.viewport === 'string' ? parseViewport(job.viewport) : job.viewport || initialVp;
        const outPath = path.resolve(job.out);
        const res = await captureOne(browser.cdp, {
          viewport: vp,
          state: { theme: opts.theme, settleMs: opts.waitMs, ...(job.state || {}) },
          selector: job.selector || null,
          padding: job.padding || 0,
          clip: job.clip ? (typeof job.clip === 'string' ? parseClip(job.clip) : job.clip) : null,
          outPath,
          receipt: Boolean(job.receipt || opts.receipt),
        });
        results.push(res);
      }
      console.log(JSON.stringify({ ok: true, bridgeMode: bridge.mode, count: results.length, results }, null, 2));
      return;
    }

    if (opts.preset === 'all-screens') {
      const outDir = path.resolve(opts.outDir || path.join(REPO_ROOT, 'Ecran'));
      fs.mkdirSync(outDir, { recursive: true });
      const groups = buildAllScreensPlan({
        project: opts.project,
        theme: opts.theme,
        includeMontagePanels: true,
      });

      const manifest = {
        schema_version: 1,
        generatedAt: new Date().toISOString(),
        bridgeMode: bridge.mode,
        browser: browser.browserExe,
        project: opts.project,
        theme: opts.theme,
        totalCaptured: 0,
        groups: [],
      };

      for (const group of groups) {
        const groupDir = path.join(outDir, group.folder);
        fs.mkdirSync(groupDir, { recursive: true });
        const groupRecord = { folder: group.folder, captures: [] };
        for (let idx = 0; idx < group.items.length; idx++) {
          const item = group.items[idx];
          const fileName = `${idx + 1}.png`;
          const outPath = path.join(groupDir, fileName);
          const res = await captureOne(browser.cdp, {
            viewport: item.viewport,
            state: { settleMs: opts.waitMs, ...item.state },
            outPath,
            receipt: opts.receipt,
          });
          groupRecord.captures.push({
            file: fileName,
            label: item.label,
            viewport: item.viewport,
            bytes: res.bytes,
            warnings: res.warnings,
          });
          manifest.totalCaptured += 1;
        }
        manifest.groups.push(groupRecord);
        process.stderr.write(`[ui-v2-capture] ${group.folder}: ${groupRecord.captures.length} captures\n`);
      }

      fs.writeFileSync(path.join(outDir, 'capture-manifest.json'), JSON.stringify(manifest, null, 2), 'utf8');
      writeIndexMarkdown(outDir, manifest);
      console.log(JSON.stringify({
        ok: true,
        bridgeMode: bridge.mode,
        outDir,
        groups: manifest.groups.length,
        totalCaptured: manifest.totalCaptured,
        indexPath: path.join(outDir, 'INDEX.md'),
        manifestPath: path.join(outDir, 'capture-manifest.json'),
      }, null, 2));
      return;
    }

    throw new Error(`Preset inconnu : ${opts.preset}`);
  } finally {
    await browser.close();
    await bridge.close();
  }
}

main().catch((err) => {
  console.error(JSON.stringify({ ok: false, error: err instanceof Error ? err.message : String(err) }));
  process.exit(1);
});
