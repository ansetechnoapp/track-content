/**
 * Track Content — Module d'Audit DOM / Optique Pré-Rendu LiveScene 30 fps (Lot M3-v1).
 * Extrait de studio-motion-craft-render.mjs, zéro dépendance externe.
 *
 * Couvre :
 *  1) Éditabilité granulaire (`auditEditability` sur custom_html)
 *  2) Intégrité médias (`BROKEN_IMAGE`)
 *  3) Boîtes hors cadre, zone basse réservée, collisions et marges 5 % (avec exemption `#mc-speaker` / `overriddenElementIds`)
 *  4) Contraste perceptuel APCA 0.0.98G-4g calibré sur DesignTokens::default()
 *  5) Plancher typographique mobile (`custom_html` uniquement, préserve les 8 composants intégrés)
 *  6) Densité texte & CPS effectif (`custom_html` uniquement)
 *  7) Budget chromatique & Anti-Slop (`allowNeonGlow`, `maxNestedBoxes`, teintes saturées)
 *  8) Ratio géométrique d'espace négatif DOM (< 3 ms, remplace Subband Entropy en v1)
 *  9) Living Hold / Dead Zone (scènes >= 3 s)
 * 10) Sonde aller-retour déterministe DOM (< 10 ms) + pixel WebGL conditionnelle (`useThree` / `<canvas>`)
 * 11) Sécurité flash WCAG 2.3.1 CSS/GSAP (échantillonnage 15 fps, > 3 reversals/s)
 */

const EDITABILITY_CODES = new Set(['DUPLICATE_TC_ID', 'UNEDITABLE_CUSTOM_HTML']);
const HUMAN_ACCEPTABLE_CODES = new Set([
  'OUT_OF_FRAME',
  'BOTTOM_SAFE_ZONE_INTRUSION',
  'BOX_COLLISION',
  'SAFE_MARGIN_INTRUSION',
]);

// --- APCA 0.0.98G-4g (perceptual lightness contrast) ---
export function parseCssColor(raw) {
  if (!raw || typeof raw !== 'string') return null;
  const s = raw.trim().toLowerCase();
  if (s === 'transparent') return { r: 0, g: 0, b: 0, a: 0 };
  const m = s.match(/^rgba?\(\s*([0-9.]+)\s*,\s*([0-9.]+)\s*,\s*([0-9.]+)(?:\s*,\s*([0-9.]+))?\s*\)$/);
  if (m) {
    return {
      r: Number(m[1]),
      g: Number(m[2]),
      b: Number(m[3]),
      a: m[4] !== undefined ? Number(m[4]) : 1,
    };
  }
  const hex = s.match(/^#([0-9a-f]{6})$/);
  if (hex) {
    const n = parseInt(hex[1], 16);
    return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255, a: 1 };
  }
  return null;
}

export function rgbToHex({ r, g, b }) {
  const hex = (v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0');
  return `#${hex(r)}${hex(g)}${hex(b)}`;
}

export function computeApcaLc(txtRgb, bgRgb) {
  const srgbToY = ({ r, g, b }) =>
    0.2126729 * Math.pow(Math.max(0, Math.min(255, r)) / 255, 2.4)
    + 0.7151522 * Math.pow(Math.max(0, Math.min(255, g)) / 255, 2.4)
    + 0.0721750 * Math.pow(Math.max(0, Math.min(255, b)) / 255, 2.4);

  let yTxt = srgbToY(txtRgb);
  let yBg = srgbToY(bgRgb);
  const blkThrs = 0.022;
  const blkClmp = 1.414;
  if (yTxt < blkThrs) yTxt += Math.pow(blkThrs - yTxt, blkClmp);
  if (yBg < blkThrs) yBg += Math.pow(blkThrs - yBg, blkClmp);
  if (Math.abs(yBg - yTxt) < 0.0005) return 0;

  let sapc = 0;
  let lc = 0;
  if (yBg > yTxt) {
    sapc = (Math.pow(yBg, 0.56) - Math.pow(yTxt, 0.57)) * 1.14;
    lc = sapc < 0.1 ? 0 : (sapc - 0.027) * 100;
  } else {
    sapc = (Math.pow(yBg, 0.65) - Math.pow(yTxt, 0.62)) * 1.14;
    lc = sapc > -0.1 ? 0 : (sapc + 0.027) * 100;
  }
  return Math.round(lc * 100) / 100;
}

export async function auditEditability(cdp, auditTimesSec, width, height) {
  const issues = new Map();
  for (const t of auditTimesSec) {
    const res = await cdp.send('Runtime.evaluate', {
      expression: `(() => {
        window.__tcSeek(${Number(t).toFixed(4)});
        const stage = document.getElementById('stage');
        if (!stage) return [];
        const stageArea = ${width} * ${height};
        const authored = '[data-tc-id]:not([data-tc-auto="1"]):not([data-tc-added="1"])';
        const nodes = Array.from(stage.querySelectorAll(authored));
        const found = [];
        const counts = new Map();
        nodes.forEach((el) => {
          const id = el.getAttribute('data-tc-id');
          counts.set(id, (counts.get(id) || 0) + 1);
        });
        counts.forEach((n, id) => {
          if (n > 1) found.push({ code: 'DUPLICATE_TC_ID', box: id, detail: 'data-tc-id "' + id + '" présent ' + n + ' fois' });
        });
        if (nodes.length === 0) {
          found.push({ code: 'UNEDITABLE_CUSTOM_HTML', box: 'stage', detail: 'Aucun élément [data-tc-id] : ajoute-en un sur chaque texte, carte et image' });
          return found;
        }
        const area = (el) => { const r = el.getBoundingClientRect(); return Math.max(0, r.width) * Math.max(0, r.height); };
        const opacity = (el) => {
          let value = 1;
          for (let n = el; n && n !== document.documentElement; n = n.parentElement) {
            const cs = getComputedStyle(n);
            if (cs.display === 'none' || cs.visibility === 'hidden') return 0;
            value *= parseFloat(cs.opacity || '1');
          }
          return value;
        };
        const hasOwnText = (el) => Array.from(el.childNodes).some((n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim());
        const all = Array.from(stage.querySelectorAll('*')).filter((el) => !['STYLE', 'SCRIPT', 'BR'].includes(el.tagName));
        const isBlock = (el) => {
          if (el instanceof SVGElement && el.tagName !== 'svg') return false;
          if (hasOwnText(el) || ['IMG', 'VIDEO', 'svg'].includes(el.tagName)) return true;
          const cs = getComputedStyle(el);
          return cs.backgroundImage !== 'none' || parseFloat(cs.borderTopWidth) > 0
            || !['rgba(0, 0, 0, 0)', 'transparent'].includes(cs.backgroundColor);
        };
        if (nodes.length === 1 && area(nodes[0]) > 0.85 * stageArea) {
          const blocks = all.filter((el) => el !== nodes[0] && nodes[0].contains(el) && isBlock(el) && area(el) > 0);
          if (blocks.length >= 2) {
            found.push({ code: 'UNEDITABLE_CUSTOM_HTML', box: nodes[0].getAttribute('data-tc-id'), detail: 'Un seul conteneur couvre toute la scène et cache ' + blocks.length + ' blocs : donne un data-tc-id à chacun' });
          }
        }
        all.forEach((el) => {
          if (!hasOwnText(el) || area(el) === 0) return;
          if (parseFloat(getComputedStyle(el).fontSize) < 14 || opacity(el) <= 0.05) return;
          const owner = el.closest(authored);
          if (owner && area(owner) < 0.7 * stageArea) return;
          const text = el.textContent.replace(/\\s+/g, ' ').trim().slice(0, 40);
          found.push({ code: 'UNEDITABLE_CUSTOM_HTML', box: text, detail: 'Texte « ' + text + ' » hors de tout [data-tc-id] de moins de 70 % de la scène' });
        });
        return found;
      })()`,
      returnByValue: true,
    });
    for (const issue of res?.result?.value || []) {
      const key = `${issue.code}:${issue.box}`;
      if (!issues.has(key)) issues.set(key, { timeSec: t, ...issue });
    }
  }
  return [...issues.values()];
}

async function runDeterministicSeekProbe(cdp, { sourceInSec, durationSec, useThree }) {
  const issues = [];
  const t1 = Math.round((sourceInSec + Math.min(durationSec * 0.5, durationSec)) * 1000) / 1000;
  const t2 = Math.round((sourceInSec + Math.min(durationSec * 0.9, durationSec)) * 1000) / 1000;
  if (Math.abs(t2 - t1) < 0.05) return issues;

  // 1) Sonde DOM/Styles systématique (< 10 ms, 1 seul Runtime.evaluate)
  const domProbe = await cdp.send('Runtime.evaluate', {
    expression: `(() => {
      if (typeof window.__tcSeek !== 'function') return { ok: true, hasCanvas: false };
      const snap = () => {
        const stage = document.getElementById('stage') || document.body;
        const nodes = Array.from(stage.querySelectorAll('[data-tc-id],[data-mc-box]'));
        return nodes.slice(0, 120).map((el, i) => {
          const r = el.getBoundingClientRect();
          const cs = getComputedStyle(el);
          return {
            id: el.getAttribute('data-tc-id') || el.getAttribute('data-mc-box') || ('n_' + i),
            l: Math.round(r.left * 20) / 20,
            t: Math.round(r.top * 20) / 20,
            w: Math.round(r.width * 20) / 20,
            h: Math.round(r.height * 20) / 20,
            op: Math.round(parseFloat(cs.opacity || '1') * 100) / 100,
            tr: cs.transform,
            col: cs.color,
            bg: cs.backgroundColor,
            txt: (el.textContent || '').trim().slice(0, 80),
          };
        });
      };
      window.__tcSeek(${t1.toFixed(4)});
      const s1 = snap();
      window.__tcSeek(${t2.toFixed(4)});
      window.__tcSeek(${t1.toFixed(4)});
      const s2 = snap();
      const hasCanvas = Boolean(document.querySelector('canvas'));
      if (s1.length !== s2.length) {
        return { ok: false, box: 'stage', detail: 'Nombre de nœuds différent après seek(t1)->seek(t2)->seek(t1)', hasCanvas };
      }
      for (let i = 0; i < s1.length; i++) {
        const a = s1[i];
        const b = s2[i];
        if (
          Math.abs(a.l - b.l) > 0.15 || Math.abs(a.t - b.t) > 0.15
          || Math.abs(a.w - b.w) > 0.15 || Math.abs(a.h - b.h) > 0.15
          || Math.abs(a.op - b.op) > 0.02 || a.tr !== b.tr || a.txt !== b.txt
        ) {
          return {
            ok: false,
            box: a.id,
            detail: 'État DOM non déterministe sur "' + a.id + '" après aller-retour seek(' + ${t1.toFixed(2)} + 's -> ' + ${t2.toFixed(2)} + 's -> ' + ${t1.toFixed(2)} + 's)',
            hasCanvas,
          };
        }
      }
      return { ok: true, hasCanvas };
    })()`,
    returnByValue: true,
  });

  const val = domProbe?.result?.value || { ok: true, hasCanvas: false };
  if (!val.ok) {
    issues.push({
      timeSec: t1,
      code: 'SEEK_NON_DETERMINISTIC',
      box: val.box || 'stage',
      detail: val.detail || 'Seek aller-retour non déterministe.',
    });
    return issues;
  }

  // 2) Sonde pixel WebGL/Canvas conditionnelle uniquement si useThree ou <canvas>
  if (useThree || val.hasCanvas) {
    await cdp.send('Runtime.evaluate', { expression: `window.__tcSeek(${t1.toFixed(4)}); true;`, returnByValue: true });
    const shotA = await cdp.send('Page.captureScreenshot', { format: 'png', fromSurface: true, optimizeForSpeed: true });
    await cdp.send('Runtime.evaluate', { expression: `window.__tcSeek(${t2.toFixed(4)}); true;`, returnByValue: true });
    await cdp.send('Runtime.evaluate', { expression: `window.__tcSeek(${t1.toFixed(4)}); true;`, returnByValue: true });
    const shotB = await cdp.send('Page.captureScreenshot', { format: 'png', fromSurface: true, optimizeForSpeed: true });
    if (shotA?.data && shotB?.data && shotA.data !== shotB.data) {
      issues.push({
        timeSec: t1,
        code: 'SEEK_NON_DETERMINISTIC',
        box: 'canvas',
        detail: `Rendu WebGL/Canvas non déterministe entre deux seeks identiques à t=${t1.toFixed(2)}s.`,
      });
    }
  }
  return issues;
}

async function runTemporalProbes(cdp, { sourceInSec, durationSec }) {
  const warnings = [];
  const blocking = [];
  const res = await cdp.send('Runtime.evaluate', {
    expression: `(() => {
      if (typeof window.__tcSeek !== 'function') return { maxStaticSec: 0, maxFlashesPerSec: 0 };
      const start = ${sourceInSec.toFixed(4)};
      const dur = ${durationSec.toFixed(4)};
      const stage = document.getElementById('stage') || document.body;

      // Living Hold / Dead Zone (grille 0.5 s sur scènes >= 3.0 s)
      let maxStaticSec = 0;
      if (dur >= 3.0) {
        const step = 0.5;
        let prevSig = null;
        let staticRun = 0;
        for (let dt = 0.5; dt <= Math.min(dur, 12.0); dt += step) {
          window.__tcSeek(start + dt);
          const nodes = Array.from(stage.querySelectorAll('[data-tc-id],[data-mc-box],.camera-wrap,#stage > *')).slice(0, 60);
          const sig = nodes.map((el) => {
            const r = el.getBoundingClientRect();
            const cs = getComputedStyle(el);
            return [
              Math.round(r.left * 4), Math.round(r.top * 4),
              Math.round(r.width * 4), Math.round(r.height * 4),
              Math.round(parseFloat(cs.opacity || '1') * 100),
              cs.transform,
              cs.strokeDashoffset || '',
              (el.textContent || '').slice(0, 40),
            ].join('|');
          }).join(';');
          if (prevSig !== null && sig === prevSig) {
            staticRun += step;
            if (staticRun > maxStaticSec) maxStaticSec = staticRun;
          } else {
            staticRun = 0;
          }
          prevSig = sig;
        }
      }

      // Flash WCAG 2.3.1 (luminance stage à 15 fps sur 3 s max)
      const parseY = (css) => {
        const m = String(css || '').match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)/);
        if (!m) return null;
        const f = (v) => Math.pow(Number(v) / 255, 2.2);
        return 0.2126 * f(m[1]) + 0.7152 * f(m[2]) + 0.0722 * f(m[3]);
      };
      const samples = [];
      const flashDur = Math.min(dur, 3.0);
      const frames = Math.max(2, Math.round(flashDur * 15));
      for (let i = 0; i <= frames; i++) {
        const t = start + (i / 15);
        window.__tcSeek(t);
        const y = parseY(getComputedStyle(stage).backgroundColor) ?? parseY(getComputedStyle(document.body).backgroundColor) ?? 0.02;
        samples.push({ t, y });
      }
      const transitions = [];
      for (let i = 1; i < samples.length; i++) {
        const dy = samples[i].y - samples[i - 1].y;
        if (Math.abs(dy) >= 0.12) {
          transitions.push({ t: samples[i].t, dir: dy > 0 ? 1 : -1 });
        }
      }
      let maxFlashesPerSec = 0;
      for (let i = 0; i < transitions.length; i++) {
        let count = 0;
        let lastDir = 0;
        for (let j = i; j < transitions.length && transitions[j].t - transitions[i].t <= 1.0; j++) {
          if (transitions[j].dir !== lastDir) {
            count += 1;
            lastDir = transitions[j].dir;
          }
        }
        const pairs = Math.floor(count / 2);
        if (pairs > maxFlashesPerSec) maxFlashesPerSec = pairs;
      }
      return { maxStaticSec, maxFlashesPerSec };
    })()`,
    returnByValue: true,
  });

  const v = res?.result?.value || { maxStaticSec: 0, maxFlashesPerSec: 0 };
  if (v.maxStaticSec > 1.5) {
    warnings.push({
      timeSec: sourceInSec,
      code: 'DEAD_HOLD_WARNING',
      box: 'stage',
      detail: `Fenêtre statique sans mouvement de ${v.maxStaticSec.toFixed(1)}s (> 1.5s) : ajouter un Living Hold continu (+3-6 % scale).`,
    });
  }
  if (v.maxFlashesPerSec > 3) {
    blocking.push({
      timeSec: sourceInSec,
      code: 'FLASH_FREQUENCY_EXCEEDED',
      box: 'stage',
      detail: `Alternance de luminance détectée à ${v.maxFlashesPerSec} Hz (> 3 Hz limite WCAG 2.3.1).`,
    });
  }
  return { blocking, warnings };
}

function isElementOverridden(issue, overriddenSet) {
  if (!overriddenSet || overriddenSet.size === 0 || !issue) return false;
  if (issue.box && overriddenSet.has(issue.box)) return true;
  if (issue.box && issue.box.includes(' <-> ')) {
    if (issue.box.split(' <-> ').some((part) => overriddenSet.has(part.trim()))) return true;
  }
  if (Array.isArray(issue.tcIds)) {
    return issue.tcIds.some((id) => id && overriddenSet.has(id));
  }
  return false;
}

export async function runDomPreRenderAudit(
  cdp,
  auditTimesSec,
  {
    width,
    height,
    durationSec = 3.0,
    sourceInSec = 0,
    bottomSafeZonePx = 0,
    allowHumanOverrideWarnings = false,
    fromStudioUi = false,
    overriddenElementIds = [],
    designTokens = {},
    isCustomHtml = false,
    strictEditability = false,
    fullBleed = false,
    useThree = false,
  }
) {
  const overriddenSet = new Set(Array.isArray(overriddenElementIds) ? overriddenElementIds : []);
  const allowNeonGlow = Boolean(designTokens?.allowNeonGlow);
  const maxNestedBoxes = Number.isFinite(Number(designTokens?.maxNestedBoxes))
    ? Number(designTokens.maxNestedBoxes)
    : 1;
  const mutedHex = String(designTokens?.textMutedHex || '#94A3B8').toLowerCase();
  const accentHexes = new Set(
    [
      designTokens?.accentPrimaryHex || '#3B82F6',
      designTokens?.accentSecondaryHex || '#22C55E',
      designTokens?.accentDangerHex || '#EF4444',
    ].map((h) => String(h).toLowerCase())
  );

  const issues = isCustomHtml ? await auditEditability(cdp, auditTimesSec, width, height) : [];
  const advisoryWarnings = [];

  // 1. Intégrité images (BROKEN_IMAGE, toujours bloquant)
  const imgCheck = await cdp.send('Runtime.evaluate', {
    expression: `(() => {
      return Array.from(document.querySelectorAll('img')).map((img, idx) => ({
        id: img.id || ('img_' + idx),
        src: img.getAttribute('src') || '',
        complete: img.complete,
        naturalWidth: img.naturalWidth || 0,
        naturalHeight: img.naturalHeight || 0
      }));
    })()`,
    returnByValue: true,
  });
  for (const im of imgCheck?.result?.value || []) {
    if (im.src && (!im.complete || im.naturalWidth === 0 || im.naturalHeight === 0)) {
      issues.push({
        timeSec: 0,
        code: 'BROKEN_IMAGE',
        box: im.id,
        detail: `Image non chargée (${im.src}) : naturalWidth=${im.naturalWidth}`,
      });
    }
  }

  // 2. Audit géométrique, APCA, typographie, densité, anti-slop et espace négatif par instant
  const evalScript = (t) => `(() => {
    if (typeof window.__tcSeek === 'function') window.__tcSeek(${Number(t).toFixed(4)});
    const stage = document.getElementById('stage') || document.body;
    const nodes = Array.from(document.querySelectorAll('[data-mc-box]'));
    const rects = [];
    for (let i = 0; i < nodes.length; i++) {
      const el = nodes[i];
      const st = window.getComputedStyle(el);
      const op = parseFloat(st.opacity || '1');
      if (st.display === 'none' || st.visibility === 'hidden' || op < 0.08) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 2 || r.height < 2) continue;
      rects.push({
        id: el.getAttribute('data-mc-box') || ('box_' + i),
        tcId: el.getAttribute('data-tc-id') || '',
        occlusionAllowed: el.getAttribute('data-tc-occlusion') === 'allowed',
        left: r.left, top: r.top, right: r.right, bottom: r.bottom,
        width: r.width, height: r.height,
        elIndex: i
      });
    }
    const pairs = [];
    for (let a = 0; a < rects.length; a++) {
      for (let b = a + 1; b < rects.length; b++) {
        if (rects[a].occlusionAllowed || rects[b].occlusionAllowed) continue;
        const na = nodes[rects[a].elIndex];
        const nb = nodes[rects[b].elIndex];
        if (na.contains(nb) || nb.contains(na)) continue;
        const ox = Math.min(rects[a].right, rects[b].right) - Math.max(rects[a].left, rects[b].left);
        const oy = Math.min(rects[a].bottom, rects[b].bottom) - Math.max(rects[a].top, rects[b].top);
        if (ox > 12 && oy > 12) {
          pairs.push({ a: rects[a].id, b: rects[b].id, aTcId: rects[a].tcId, bTcId: rects[b].tcId, ox: Math.round(ox), oy: Math.round(oy) });
        }
      }
    }

    // Collecte texte + contraste + typo + anti-slop + espace négatif
    const resolveBg = (el) => {
      let overMedia = false;
      for (let cur = el; cur && cur !== document.documentElement; cur = cur.parentElement) {
        if (cur.querySelector && cur !== el && (cur.tagName === 'VIDEO' || cur.tagName === 'IMG')) overMedia = true;
        const cs = getComputedStyle(cur);
        const bg = cs.backgroundColor;
        if (bg && bg !== 'transparent' && bg !== 'rgba(0, 0, 0, 0)') {
          const m = bg.match(/rgba\\(\\s*\\d+\\s*,\\s*\\d+\\s*,\\s*\\d+\\s*,\\s*([0-9.]+)\\s*\\)/);
          if (!m || parseFloat(m[1]) >= 0.45) return { bg, overMedia };
        }
      }
      const rootBg = getComputedStyle(stage).backgroundColor || getComputedStyle(document.body).backgroundColor || 'rgb(17, 19, 24)';
      const hasBackdrop = Boolean(document.querySelector('video, .mc-backdrop, [data-tc-backdrop="1"]'));
      return { bg: rootBg, overMedia: overMedia || hasBackdrop };
    };

    const textSamples = [];
    const visibleTextEls = [];
    const allEls = Array.from(stage.querySelectorAll('*'));
    let neonDetected = null;
    let maxNesting = 0;
    const saturatedHues = [];

    const hasOwnText = (el) => Array.from(el.childNodes).some((n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim().length > 0);
    const hasBoxChrome = (cs) => {
      const bw = parseFloat(cs.borderTopWidth || '0') + parseFloat(cs.borderLeftWidth || '0');
      const bg = cs.backgroundColor;
      const opaqueBg = bg && bg !== 'transparent' && bg !== 'rgba(0, 0, 0, 0)';
      return bw > 0 || opaqueBg;
    };

    for (const el of allEls) {
      if (['STYLE', 'SCRIPT', 'BR', 'NOSCRIPT'].includes(el.tagName)) continue;
      const cs = getComputedStyle(el);
      if (cs.display === 'none' || cs.visibility === 'hidden' || parseFloat(cs.opacity || '1') < 0.08) continue;
      const r = el.getBoundingClientRect();
      if (r.width < 2 || r.height < 2) continue;

      if (el.id !== 'stage' && !el.closest('#mc-speaker') && hasBoxChrome(cs) && r.width < ${width} * 0.92 && r.height < ${height} * 0.92) {
        let depth = 0;
        for (let p = el.parentElement; p && p !== stage; p = p.parentElement) {
          const pcs = getComputedStyle(p);
          const pr = p.getBoundingClientRect();
          if (hasBoxChrome(pcs) && pr.width < ${width} * 0.92 && pr.height < ${height} * 0.92) depth += 1;
        }
        if (depth > maxNesting) maxNesting = depth;
      }

      if (!neonDetected && (cs.boxShadow !== 'none' || cs.textShadow !== 'none')) {
        const sh = (cs.boxShadow || '') + ' ' + (cs.textShadow || '');
        const rgbMatches = sh.match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)(?:,\\s*([0-9.]+))?\\)/g) || [];
        for (const m of rgbMatches) {
          const p = m.match(/(\\d+),\\s*(\\d+),\\s*(\\d+)(?:,\\s*([0-9.]+))?/);
          if (!p) continue;
          const R = Number(p[1]) / 255, G = Number(p[2]) / 255, B = Number(p[3]) / 255;
          const A = p[4] !== undefined ? Number(p[4]) : 1;
          const mx = Math.max(R, G, B), mn = Math.min(R, G, B);
          const sat = mx === 0 ? 0 : (mx - mn) / mx;
          if (sat > 0.55 && A > 0.25 && /\\b([1-9]\\d)px\\b/.test(sh)) {
            neonDetected = el.getAttribute('data-tc-id') || el.className || el.tagName;
            break;
          }
        }
      }

      if (el.tagName !== 'IMG' && el.tagName !== 'VIDEO') {
        const cStr = cs.backgroundColor;
        const m = cStr && cStr.match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)(?:,\\s*([0-9.]+))?\\)/);
        if (m) {
          const A = m[4] !== undefined ? Number(m[4]) : 1;
          if (A > 0.4) {
            const R = Number(m[1]) / 255, G = Number(m[2]) / 255, B = Number(m[3]) / 255;
            const mx = Math.max(R, G, B), mn = Math.min(R, G, B), d = mx - mn;
            const sat = mx === 0 ? 0 : d / mx;
            if (sat > 0.40 && mx > 0.25) {
              let h = 0;
              if (d > 0) {
                if (mx === R) h = ((G - B) / d) % 6;
                else if (mx === G) h = (B - R) / d + 2;
                else h = (R - G) / d + 4;
                h = Math.round(h * 60);
                if (h < 0) h += 360;
              }
              if (!saturatedHues.some((eh) => Math.min(Math.abs(eh - h), 360 - Math.abs(eh - h)) <= 25)) {
                saturatedHues.push(h);
              }
            }
          }
        }
      }

      if (hasOwnText(el) && !el.closest('#mc-speaker')) {
        const txt = (el.textContent || '').replace(/\\s+/g, ' ').trim();
        if (!txt) continue;
        visibleTextEls.push(txt);
        const fs = parseFloat(cs.fontSize || '16');
        const kind = el.getAttribute('data-tc-kind') || el.closest('[data-tc-kind]')?.getAttribute('data-tc-kind') || 'text';
        const tcId = el.getAttribute('data-tc-id') || el.closest('[data-tc-id]')?.getAttribute('data-tc-id') || txt.slice(0, 24);
        const { bg, overMedia } = resolveBg(el);
        const overflowX = el.scrollWidth > el.clientWidth + 3 && (cs.overflowX === 'hidden' || cs.textOverflow === 'ellipsis');
        textSamples.push({
          id: tcId,
          kind,
          className: String(el.className || ''),
          fontSize: Math.round(fs * 10) / 10,
          color: cs.color,
          bg,
          overMedia,
          overflowX,
          textLen: txt.length,
        });
      }
    }

    // Ratio géométrique d'espace négatif DOM (grille 48x27 < 2 ms)
    const GW = 48, GH = 27;
    const grid = new Uint8Array(GW * GH);
    const authoredNodes = Array.from(stage.querySelectorAll('[data-tc-id]:not([data-tc-backdrop="1"])'));
    for (const el of authoredNodes) {
      if (el.closest('#mc-speaker')) continue;
      const cs = getComputedStyle(el);
      if (cs.display === 'none' || cs.visibility === 'hidden' || parseFloat(cs.opacity || '1') < 0.08) continue;
      const r = el.getBoundingClientRect();
      if (r.width >= ${width} * 0.94 && r.height >= ${height} * 0.94) continue;
      const x0 = Math.max(0, Math.floor((r.left / ${width}) * GW));
      const x1 = Math.min(GW - 1, Math.floor((r.right / ${width}) * GW));
      const y0 = Math.max(0, Math.floor((r.top / ${height}) * GH));
      const y1 = Math.min(GH - 1, Math.floor((r.bottom / ${height}) * GH));
      for (let y = y0; y <= y1; y++) {
        for (let x = x0; x <= x1; x++) grid[y * GW + x] = 1;
      }
    }
    let occupied = 0;
    for (let i = 0; i < grid.length; i++) occupied += grid[i];
    const negativeSpacePct = Math.round((1 - occupied / (GW * GH)) * 100);
    const totalText = visibleTextEls.join(' ');
    const wordCount = totalText ? totalText.split(/\\s+/).filter(Boolean).length : 0;

    return {
      rects,
      pairs,
      textSamples: textSamples.slice(0, 60),
      wordCount,
      charCount: totalText.length,
      textBlockCount: visibleTextEls.length,
      neonDetected,
      maxNesting,
      saturatedHueCount: saturatedHues.length,
      negativeSpacePct,
      hasAuthoredNodes: authoredNodes.length > 0,
    };
  })()`;

  const dedupeKey = new Set();
  const pushUnique = (target, item) => {
    const k = `${item.code}:${item.box}`;
    if (!dedupeKey.has(k)) {
      dedupeKey.add(k);
      target.push(item);
    }
  };

  for (const t of auditTimesSec) {
    const evaluated = await cdp.send('Runtime.evaluate', {
      expression: evalScript(t),
      returnByValue: true,
    });
    const value = evaluated?.result?.value || { rects: [], pairs: [], textSamples: [] };

    for (const r of value.rects || []) {
      const boxId = r.id;
      const isSpeaker = boxId === 'speaker_overlay';
      if (r.left < -4 || r.top < -4 || r.right > width + 4 || r.bottom > height + 4) {
        pushUnique(issues, {
          timeSec: t,
          code: 'OUT_OF_FRAME',
          box: boxId,
          tcIds: r.tcId ? [r.tcId] : [],
          detail: `Boîte hors cadre à t=${t.toFixed(2)}s (${Math.round(r.left)},${Math.round(r.top)}..${Math.round(r.right)},${Math.round(r.bottom)})`,
        });
      }
      if (bottomSafeZonePx > 0 && r.bottom > height - bottomSafeZonePx + 4) {
        pushUnique(issues, {
          timeSec: t,
          code: 'BOTTOM_SAFE_ZONE_INTRUSION',
          box: boxId,
          tcIds: r.tcId ? [r.tcId] : [],
          detail: `Boîte dans la zone basse réservée (${Math.round(r.bottom)} > ${height - bottomSafeZonePx}) à t=${t.toFixed(2)}s`,
        });
      }
      if (isCustomHtml && !fullBleed && !isSpeaker) {
        const marginX = Math.round(width * 0.05);
        const marginTop = Math.round(height * 0.05);
        if (r.left < marginX - 4 || r.right > width - marginX + 4 || r.top < marginTop - 4) {
          pushUnique(advisoryWarnings, {
            timeSec: t,
            code: 'SAFE_MARGIN_INTRUSION',
            box: boxId,
            tcIds: r.tcId ? [r.tcId] : [],
            detail: `Boîte hors marge de sécurité 5 % (${marginX}px H / ${marginTop}px haut) à t=${t.toFixed(2)}s`,
          });
        }
      }
    }

    for (const p of value.pairs || []) {
      pushUnique(issues, {
        timeSec: t,
        code: 'BOX_COLLISION',
        box: `${p.a} <-> ${p.b}`,
        tcIds: [p.aTcId, p.bTcId].filter(Boolean),
        detail: `Collision ${p.a} / ${p.b} (${p.ox}x${p.oy}px) à t=${t.toFixed(2)}s`,
      });
    }

    // APCA + typo + overflow
    for (const ts of value.textSamples || []) {
      const txtRgb = parseCssColor(ts.color);
      const bgRgb = parseCssColor(ts.bg);
      if (txtRgb && bgRgb && txtRgb.a > 0.2 && bgRgb.a > 0.2) {
        const lc = computeApcaLc(txtRgb, bgRgb);
        const absLc = Math.abs(lc);
        const txtHex = rgbToHex(txtRgb);
        const isMutedOrAccent =
          ts.kind === 'badge'
          || /eyebrow|muted|subtitle|note|pill|badge|unit|cell/i.test(ts.className)
          || accentHexes.has(txtHex)
          || txtHex === mutedHex;

        if (absLc > 105) {
          pushUnique(advisoryWarnings, {
            timeSec: t,
            code: 'APCA_HALATION_WARNING',
            box: ts.id,
            detail: `Contraste APCA extrême (Lc=${lc}) sur "${ts.id}" : risque d'halation OLED, préférer #F1F5F9.`,
          });
        } else if (ts.overMedia) {
          if (absLc < 30) {
            pushUnique(advisoryWarnings, {
              timeSec: t,
              code: 'APCA_CONTRAST_OVER_MEDIA',
              box: ts.id,
              detail: `Texte "${ts.id}" posé sur média sans aplat opaque (Lc=${lc}).`,
            });
          }
        } else if (isCustomHtml && !isMutedOrAccent && ts.fontSize < 48) {
          if (absLc < 45) {
            pushUnique(issues, {
              timeSec: t,
              code: 'APCA_LOW_CONTRAST',
              box: ts.id,
              detail: `Contraste APCA insuffisant (|Lc|=${absLc.toFixed(1)} < 45) sur texte principal "${ts.id}" (${ts.fontSize}px).`,
            });
          } else if (absLc < 60) {
            pushUnique(advisoryWarnings, {
              timeSec: t,
              code: 'APCA_WARN_CONTRAST',
              box: ts.id,
              detail: `Contraste APCA modéré (|Lc|=${absLc.toFixed(1)} < 60) sur "${ts.id}".`,
            });
          }
        } else if (absLc < 30) {
          pushUnique(issues, {
            timeSec: t,
            code: 'APCA_LOW_CONTRAST',
            box: ts.id,
            detail: `Contraste APCA critique (|Lc|=${absLc.toFixed(1)} < 30) sur "${ts.id}".`,
          });
        } else if (absLc < 45 && isCustomHtml) {
          pushUnique(advisoryWarnings, {
            timeSec: t,
            code: 'APCA_WARN_CONTRAST',
            box: ts.id,
            detail: `Contraste APCA faible (|Lc|=${absLc.toFixed(1)} < 45) sur "${ts.id}".`,
          });
        }
      }

      if (isCustomHtml) {
        const minBlockingPx = ts.kind === 'badge' ? 16 : 24;
        if (ts.fontSize < minBlockingPx) {
          pushUnique(issues, {
            timeSec: t,
            code: 'FONT_TOO_SMALL_MOBILE',
            box: ts.id,
            detail: `Police trop petite (${ts.fontSize}px < ${minBlockingPx}px) sur "${ts.id}" (illisible sur mobile 390pt).`,
          });
        } else if (ts.fontSize < 36 && ts.kind !== 'badge') {
          pushUnique(advisoryWarnings, {
            timeSec: t,
            code: 'FONT_WARN_MOBILE',
            box: ts.id,
            detail: `Police réduite (${ts.fontSize}px < 36px recommandé) sur "${ts.id}".`,
          });
        }
        if (ts.overflowX) {
          pushUnique(issues, {
            timeSec: t,
            code: 'TEXT_OVERFLOW_CLIPPED',
            box: ts.id,
            detail: `Texte tronqué horizontalement sur "${ts.id}".`,
          });
        }
      }
    }

    // Densité, anti-slop & espace négatif (custom_html uniquement)
    if (isCustomHtml) {
      const effectiveDur = Math.max(0.5, durationSec - 0.45);
      const cps = value.charCount / effectiveDur;
      if (value.wordCount > 32 || cps > 22) {
        pushUnique(advisoryWarnings, {
          timeSec: t,
          code: 'TEXT_DENSITY_AND_CPS',
          box: 'stage',
          detail: `Densité texte élevée (${value.wordCount} mots, ${cps.toFixed(1)} CPS) à t=${t.toFixed(2)}s.`,
        });
      }
      if (!allowNeonGlow && value.neonDetected) {
        pushUnique(issues, {
          timeSec: t,
          code: 'NEON_GLOW_FORBIDDEN',
          box: String(value.neonDetected),
          detail: `Lueur néon détectée sur "${value.neonDetected}" alors que allowNeonGlow=false.`,
        });
      }
      if (value.maxNesting > maxNestedBoxes) {
        pushUnique(advisoryWarnings, {
          timeSec: t,
          code: 'NESTED_BOXES_EXCEEDED',
          box: 'stage',
          detail: `Imbrication de ${value.maxNesting} boîtes (> maxNestedBoxes=${maxNestedBoxes}).`,
        });
      }
      if (value.saturatedHueCount > 3) {
        pushUnique(advisoryWarnings, {
          timeSec: t,
          code: 'CHROMATIC_BUDGET_EXCEEDED',
          box: 'stage',
          detail: `${value.saturatedHueCount} teintes saturées simultanées (viser 1 accent actif, max 2 en duel).`,
        });
      }
      if (!fullBleed && value.hasAuthoredNodes && value.negativeSpacePct < 25) {
        pushUnique(issues, {
          timeSec: t,
          code: 'NEGATIVE_SPACE_TOO_LOW',
          box: 'stage',
          detail: `Espace négatif DOM insuffisant (${value.negativeSpacePct}% < 25%) : alléger la composition.`,
        });
      } else if (!fullBleed && value.hasAuthoredNodes && value.negativeSpacePct < 35) {
        pushUnique(advisoryWarnings, {
          timeSec: t,
          code: 'NEGATIVE_SPACE_LOW_WARNING',
          box: 'stage',
          detail: `Espace négatif DOM serré (${value.negativeSpacePct}%, cible éditoriale 35–45%).`,
        });
      }
      if (value.textBlockCount > 12) {
        pushUnique(advisoryWarnings, {
          timeSec: t,
          code: 'TOO_MANY_TEXT_BLOCKS',
          box: 'stage',
          detail: `${value.textBlockCount} blocs texte visibles simultanément (plafond recommandé : 12).`,
        });
      }
    }
  }

  // 3. Sonde aller-retour déterministe + sondes temporelles (Living Hold + Flash WCAG 2.3.1)
  if (isCustomHtml) {
    const detIssues = await runDeterministicSeekProbe(cdp, { sourceInSec, durationSec, useThree });
    for (const item of detIssues) pushUnique(issues, item);
  }
  const temporal = await runTemporalProbes(cdp, { sourceInSec, durationSec });
  for (const item of temporal.blocking) pushUnique(issues, item);
  for (const item of temporal.warnings) pushUnique(advisoryWarnings, item);

  // Classement final bloquant vs avertissement avec correction C4 (overriddenElementIds)
  const isWarning = (issue) => {
    if (EDITABILITY_CODES.has(issue.code)) {
      return !strictEditability;
    }
    if (HUMAN_ACCEPTABLE_CODES.has(issue.code)) {
      if (fromStudioUi) return true;
      if (overriddenSet.size > 0) return isElementOverridden(issue, overriddenSet);
      return Boolean(allowHumanOverrideWarnings);
    }
    return false;
  };

  const blockingIssues = issues.filter((issue) => !isWarning(issue));
  const warnings = [...issues.filter(isWarning), ...advisoryWarnings];

  return {
    passed: blockingIssues.length === 0,
    allowHumanOverrideWarnings: Boolean(allowHumanOverrideWarnings || fromStudioUi),
    fromStudioUi: Boolean(fromStudioUi),
    overriddenElementIds: [...overriddenSet],
    strictEditability: Boolean(strictEditability),
    checkedTimesSec: auditTimesSec,
    issues: blockingIssues,
    warnings,
  };
}
