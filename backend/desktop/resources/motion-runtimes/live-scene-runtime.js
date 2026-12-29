(() => {
  const CFG = window.__TC_MC_CFG || {};
  const stage = document.getElementById('stage');
  if (!stage) return;

  let interactive = Boolean(CFG.interactive);
  let overrides = normalizeOverrides(CFG.sceneOverrides);
  let selectedId = null;
  let dragState = null;
  let currentTimeSec = Number(CFG.initialTimeSec || 0);
  const baseTextMap = new Map();
  const baseTimingMap = new Map();
  const baseStyleMap = new Map();
  // Styles en ligne tels qu'ils étaient avant les retouches de l'image courante (id -> { opacity, transform, … }).
  const appliedInlineBackup = new Map();
  // Valeurs d'origine de ce qu'une retouche remplace durablement (couleurs, texte, image) : id -> { el, styles, … }.
  const staticBackup = new Map();
  let hoveredId = null;
  let altPick = null;
  let lastGestureActiveMs = 0;

  function isSceneElement(el) {
    return el instanceof HTMLElement || el instanceof SVGElement;
  }

  function notifyGestureActive() {
    const now = Date.now();
    if (now - lastGestureActiveMs < 800) return;
    lastGestureActiveMs = now;
    postParent({ type: 'ls-gesture-active' });
  }

  function normalizeOverrides(raw) {
    const out = { elements: {}, added: [] };
    if (raw && typeof raw === 'object') {
      if (raw.elements && typeof raw.elements === 'object') {
        out.elements = JSON.parse(JSON.stringify(raw.elements));
      }
      if (Array.isArray(raw.added)) {
        out.added = JSON.parse(JSON.stringify(raw.added));
      }
    }
    return out;
  }

  function clamp01(v) { return Math.max(0, Math.min(1, v)); }
  function easeOutCubic(t) { return 1 - Math.pow(1 - clamp01(t), 3); }
  function easeOutBack(t) {
    const x = clamp01(t);
    const c1 = 1.55, c3 = c1 + 1;
    return 1 + c3 * Math.pow(x - 1, 3) + c1 * Math.pow(x - 1, 2);
  }
  function esc(s) {
    return String(s ?? '').replace(/[&<>"]/g, (c) => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
  }
  function cssColorToHex(raw, fallback) {
    if (!raw || typeof raw !== 'string') return fallback;
    const s = raw.trim();
    if (s.startsWith('#')) return s.length === 4 ? `#${s[1]}${s[1]}${s[2]}${s[2]}${s[3]}${s[3]}` : s.slice(0, 7);
    const m = s.match(/rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)(?:\s*,\s*([\d.]+))?\s*\)/i);
    if (!m) return fallback;
    if (m[4] !== undefined && Number(m[4]) <= 0.02) return 'transparent';
    const hex = (n) => Math.max(0, Math.min(255, Number(n))).toString(16).padStart(2, '0');
    return `#${hex(m[1])}${hex(m[2])}${hex(m[3])}`.toUpperCase();
  }

  let addedLayer = document.getElementById('tc-added-layer');
  if (!addedLayer) {
    addedLayer = document.createElement('div');
    addedLayer.id = 'tc-added-layer';
    addedLayer.style.cssText = 'position:fixed;inset:0;z-index:12;pointer-events:none;overflow:hidden;';
    document.body.appendChild(addedLayer);
  }

  let figmaLayer = document.getElementById('tc-figma-layer');
  if (!figmaLayer) {
    figmaLayer = document.createElement('div');
    figmaLayer.id = 'tc-figma-layer';
    figmaLayer.style.cssText = 'position:fixed;inset:0;z-index:90;pointer-events:none;display:none;';
    figmaLayer.innerHTML = `
      <div id="tc-snap-v" style="position:fixed;top:0;bottom:0;width:2px;background:#EC4899;display:none;pointer-events:none;"></div>
      <div id="tc-snap-h" style="position:fixed;left:0;right:0;height:2px;background:#EC4899;display:none;pointer-events:none;"></div>
      <div id="tc-sel-box" style="position:fixed;display:none;border:2.5px solid #3B82F6;pointer-events:none;box-sizing:border-box;">
        <div id="tc-rot-stem" style="position:absolute;left:50%;top:-36px;width:2px;height:34px;background:#3B82F6;transform:translateX(-50%);"></div>
        <div data-tc-handle="rotate" style="position:absolute;left:50%;top:-46px;width:20px;height:20px;margin-left:-10px;border-radius:50%;background:#FFFFFF;border:3px solid #3B82F6;cursor:grab;pointer-events:auto;box-shadow:0 3px 10px rgba(0,0,0,0.4);"></div>
        <div data-tc-handle="nw" style="position:absolute;left:-8px;top:-8px;width:16px;height:16px;border-radius:3px;background:#FFFFFF;border:3px solid #3B82F6;cursor:nwse-resize;pointer-events:auto;"></div>
        <div data-tc-handle="n" style="position:absolute;left:50%;top:-8px;width:16px;height:16px;margin-left:-8px;border-radius:3px;background:#FFFFFF;border:3px solid #3B82F6;cursor:ns-resize;pointer-events:auto;"></div>
        <div data-tc-handle="ne" style="position:absolute;right:-8px;top:-8px;width:16px;height:16px;border-radius:3px;background:#FFFFFF;border:3px solid #3B82F6;cursor:nesw-resize;pointer-events:auto;"></div>
        <div data-tc-handle="e" style="position:absolute;right:-8px;top:50%;width:16px;height:16px;margin-top:-8px;border-radius:3px;background:#FFFFFF;border:3px solid #3B82F6;cursor:ew-resize;pointer-events:auto;"></div>
        <div data-tc-handle="se" style="position:absolute;right:-8px;bottom:-8px;width:16px;height:16px;border-radius:3px;background:#FFFFFF;border:3px solid #3B82F6;cursor:nwse-resize;pointer-events:auto;"></div>
        <div data-tc-handle="s" style="position:absolute;left:50%;bottom:-8px;width:16px;height:16px;margin-left:-8px;border-radius:3px;background:#FFFFFF;border:3px solid #3B82F6;cursor:ns-resize;pointer-events:auto;"></div>
        <div data-tc-handle="sw" style="position:absolute;left:-8px;bottom:-8px;width:16px;height:16px;border-radius:3px;background:#FFFFFF;border:3px solid #3B82F6;cursor:nesw-resize;pointer-events:auto;"></div>
        <div data-tc-handle="w" style="position:absolute;left:-8px;top:50%;width:16px;height:16px;margin-top:-8px;border-radius:3px;background:#FFFFFF;border:3px solid #3B82F6;cursor:ew-resize;pointer-events:auto;"></div>
      </div>`;
    document.body.appendChild(figmaLayer);
  }

  const selBoxEl = document.getElementById('tc-sel-box');
  const snapVEl = document.getElementById('tc-snap-v');
  const snapHEl = document.getElementById('tc-snap-h');
  const hudEl = document.getElementById('mc-live-hud');

  function postParent(msg) {
    try {
      window.parent.postMessage({ source: 'tc-live-scene', ...msg }, '*');
    } catch {
      // ignore
    }
  }

  function showHud(text) {
    if (!hudEl) return;
    if (!text) { hudEl.style.display = 'none'; }
    else { hudEl.textContent = text; hudEl.style.display = 'block'; }
  }

  function readComputedStyleSnapshot(el) {
    const cs = window.getComputedStyle(el);
    const alignRaw = String(cs.textAlign || 'center').toLowerCase();
    const textAlign = alignRaw === 'right' || alignRaw === 'end' ? 'right' : (alignRaw === 'left' || alignRaw === 'start' ? 'left' : 'center');
    const isSvg = el instanceof SVGElement;
    const rawColor = isSvg && cs.fill && cs.fill !== 'none' ? cs.fill : cs.color;
    return {
      color: cssColorToHex(rawColor, '#F8FAFC'),
      bgColor: cssColorToHex(cs.backgroundColor, 'transparent'),
      fontSizePx: Math.round(parseFloat(cs.fontSize) || 28),
      borderRadiusPx: Math.round(parseFloat(cs.borderRadius) || 0),
      textAlign,
      opacity: Number.isFinite(parseFloat(cs.opacity)) ? Number(parseFloat(cs.opacity).toFixed(2)) : 1,
    };
  }

  // Scènes anciennes : un bloc visible jamais nommé reçoit un identifiant stable, pour rester éditable à la souris.
  // Le balisage suit l'ordre du document, donc l'export retrouve les mêmes identifiants que l'aperçu.
  function tagUnnamedBlocks() {
    if (CFG.component !== 'custom_html') return;
    const named = '[data-tc-id], [data-mc-box]';
    const skipTags = ['STYLE', 'SCRIPT', 'BR', 'DEFS', 'CLIPPATH', 'LINEARGRADIENT', 'RADIALGRADIENT', 'FILTER', 'MASK', 'METADATA', 'TITLE', 'DESC'];
    let autoIdx = 0;
    const isVisualBlock = (el) => {
      const tag = (el.tagName || '').toUpperCase();
      if (tag === 'IMG' || tag === 'VIDEO' || tag === 'SVG' || tag === 'CANVAS') return true;
      if (Array.from(el.childNodes).some((n) => n.nodeType === Node.TEXT_NODE && n.textContent.trim())) return true;
      const cs = window.getComputedStyle(el);
      return cssColorToHex(cs.backgroundColor, 'transparent') !== 'transparent'
        || cs.backgroundImage !== 'none'
        || parseFloat(cs.borderTopWidth) > 0;
    };
    const visit = (el) => {
      if (!isSceneElement(el)) return;
      const tag = (el.tagName || '').toUpperCase();
      if (skipTags.includes(tag)) return;
      if (el.matches(named) || window.getComputedStyle(el).display === 'none') return;
      const r = el.getBoundingClientRect();
      const isBackdrop = el.children.length > 0
        && r.width * r.height > 0.7 * Number(CFG.width || 1920) * Number(CFG.height || 1080);
      if (!isBackdrop && !el.querySelector(named) && isVisualBlock(el)) {
        el.setAttribute('data-tc-id', `auto_node_${autoIdx}`);
        el.setAttribute('data-tc-auto', '1');
        el.setAttribute('data-tc-label', (el.textContent || '').trim().slice(0, 32) || (tag === 'SVG' ? `Vecteur ${autoIdx + 1}` : `Bloc ${autoIdx + 1}`));
        el.setAttribute('data-tc-kind', tag === 'SVG' ? 'shape' : ((el.textContent || '').trim() ? 'text' : 'block'));
        autoIdx += 1;
        return;
      }
      if (tag !== 'SVG') {
        Array.from(el.children).forEach(visit);
      }
    };
    Array.from(stage.children).forEach(visit);
  }

  function indexSceneElements() {
    tagUnnamedBlocks();
    const all = Array.from(document.querySelectorAll('[data-tc-id], [data-mc-box]'));
    all.forEach((el, idx) => {
      if (!isSceneElement(el)) return;
      let id = el.getAttribute('data-tc-id') || el.getAttribute('data-mc-box');
      if (!id) id = `el_${idx}`;
      el.setAttribute('data-tc-id', id);
      // Un bloc nommé d'office reste hors de l'audit des boîtes : il ne doit pas bloquer une scène déjà acceptée.
      if (!el.getAttribute('data-mc-box') && el.getAttribute('data-tc-auto') !== '1') el.setAttribute('data-mc-box', id);
      if (!baseTextMap.has(id)) {
        const textNode = el.hasAttribute('data-mc-text-path') || el.hasAttribute('data-mc-num-path')
          ? el
          : el.querySelector('[data-mc-text-path], [data-mc-num-path]');
        if (textNode) {
          baseTextMap.set(id, (textNode.textContent || '').trim());
        } else if (el.children.length === 0 && (el.textContent || '').trim()) {
          baseTextMap.set(id, (el.textContent || '').trim());
        }
      }
      if (!baseTimingMap.has(id)) {
        const st = Number(el.getAttribute('data-tc-start') ?? el.getAttribute('data-start') ?? 0);
        const duRaw = el.getAttribute('data-tc-duration') ?? el.getAttribute('data-duration');
        const du = duRaw !== null && Number.isFinite(Number(duRaw))
          ? Math.max(0.15, Number(duRaw))
          : Math.max(0.2, Number(CFG.durationSec || 3) - Math.max(0, st));
        baseTimingMap.set(id, { startSec: Math.max(0, st), durationSec: du });
      }
      if (!baseStyleMap.has(id)) {
        baseStyleMap.set(id, readComputedStyleSnapshot(el));
      }
    });
  }

  function renderAddedElements() {
    addedLayer.innerHTML = '';
    const list = Array.isArray(overrides.added) ? overrides.added : [];
    list.forEach((item) => {
      if (!item || !item.id) return;
      const div = document.createElement('div');
      div.setAttribute('data-tc-id', item.id);
      div.setAttribute('data-tc-added', '1');
      div.setAttribute('data-tc-label', item.label || item.kind || 'Élément');
      div.setAttribute('data-tc-kind', item.kind || 'text');
      const xPct = Number(item.xPct ?? 50);
      const yPct = Number(item.yPct ?? 50);
      div.style.position = 'absolute';
      div.style.left = `${xPct}%`;
      div.style.top = `${yPct}%`;
      div.style.pointerEvents = interactive ? 'auto' : 'none';
      div.style.transformOrigin = 'center center';
      div.style.userSelect = 'none';
      if (item.kind === 'image' && item.imageUrl) {
        const w = Number(item.widthPx || 360);
        const h = Number(item.heightPx || 240);
        div.style.width = `${w}px`;
        div.style.height = `${h}px`;
        div.style.borderRadius = `${Number(item.borderRadiusPx ?? 12)}px`;
        div.style.overflow = 'hidden';
        div.innerHTML = `<img src="${esc(item.imageUrl)}" alt="" style="width:100%;height:100%;object-fit:cover;display:block;pointer-events:none;" />`;
      } else if (item.kind === 'arrow') {
        const w = Number(item.widthPx || 220);
        const col = esc(item.color || '#F59E0B');
        div.style.width = `${w}px`;
        div.style.height = '64px';
        div.innerHTML = `<svg viewBox="0 0 220 64" style="width:100%;height:100%;overflow:visible;"><path d="M12 36 Q105 14 192 32" fill="none" stroke="${col}" stroke-width="6" stroke-linecap="round"/><path d="M174 16 L202 33 L172 48" fill="none" stroke="${col}" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
      } else if (item.kind === 'badge') {
        div.style.padding = '10px 22px';
        div.style.borderRadius = `${Number(item.borderRadiusPx ?? 999)}px`;
        div.style.background = item.bgColor || '#F59E0B';
        div.style.color = item.color || '#111318';
        div.style.fontSize = `${Number(item.fontSizePx || 26)}px`;
        div.style.fontWeight = '800';
        div.style.whiteSpace = 'nowrap';
        div.style.boxShadow = '0 10px 26px rgba(0,0,0,0.38)';
        div.textContent = String(item.text || 'NOUVEAU');
      } else {
        div.style.padding = '6px 14px';
        div.style.borderRadius = `${Number(item.borderRadiusPx ?? 8)}px`;
        div.style.background = item.bgColor || 'transparent';
        div.style.color = item.color || '#F8FAFC';
        div.style.fontSize = `${Number(item.fontSizePx || 48)}px`;
        div.style.fontWeight = String(item.fontWeight || '800');
        div.style.textAlign = String(item.textAlign || 'center');
        div.style.whiteSpace = 'pre-wrap';
        div.style.textShadow = '0 4px 16px rgba(0,0,0,0.45)';
        div.textContent = String(item.text || 'Nouveau texte');
      }
      addedLayer.appendChild(div);
    });
  }

  function findElementById(id) {
    if (!id) return null;
    try { return document.querySelector(`[data-tc-id="${CSS.escape(id)}"]`); }
    catch { return null; }
  }

  function getElementOverride(id) {
    const added = (overrides.added || []).find((a) => a.id === id);
    if (added) return added;
    return (overrides.elements && overrides.elements[id]) || {};
  }

  function ensureElementOverride(id) {
    const added = (overrides.added || []).find((a) => a.id === id);
    if (added) return added;
    if (!overrides.elements) overrides.elements = {};
    if (!overrides.elements[id]) overrides.elements[id] = {};
    return overrides.elements[id];
  }

  function evaluateMotionPreset(preset, progress, isExit) {
    const p = clamp01(progress);
    if (!preset || preset === 'none') return { op: 1, tx: 0, ty: 0, sc: 1 };
    if (!isExit) {
      if (preset === 'fade') return { op: easeOutCubic(p), tx: 0, ty: 0, sc: 1 };
      if (preset === 'slide_up') return { op: easeOutCubic(p), tx: 0, ty: (1 - easeOutCubic(p)) * 34, sc: 1 };
      if (preset === 'pop') return { op: easeOutCubic(p), tx: 0, ty: 0, sc: 0.78 + 0.22 * easeOutCubic(p) };
      if (preset === 'spring') return { op: easeOutCubic(p), tx: 0, ty: (1 - easeOutCubic(p)) * 18, sc: 0.8 + 0.2 * easeOutBack(p) };
    } else {
      const inv = 1 - easeOutCubic(p);
      if (preset === 'fade') return { op: inv, tx: 0, ty: 0, sc: 1 };
      if (preset === 'slide_down') return { op: inv, tx: 0, ty: easeOutCubic(p) * 32, sc: 1 };
      if (preset === 'pop') return { op: inv, tx: 0, ty: 0, sc: 0.82 + 0.18 * inv };
    }
    return { op: 1, tx: 0, ty: 0, sc: 1 };
  }

  // Appelé avant chaque baseSeek : sans cela, une retouche se recompose sur elle-même d'image en image.
  function restorePreOverrideInlineStyles() {
    appliedInlineBackup.forEach((snap, id) => {
      const el = findElementById(id);
      if (!isSceneElement(el) || el.getAttribute('data-tc-added') === '1') return;
      if (snap.touchedOpacity) el.style.opacity = snap.opacity;
      if (snap.touchedTransform) el.style.transform = snap.transform;
    });
    appliedInlineBackup.clear();
  }

  function staticBackupFor(el, id) {
    let base = staticBackup.get(id);
    if (!base) {
      base = { el, styles: {}, nodes: null, img: null, imgSrc: null };
      staticBackup.set(id, base);
    }
    return base;
  }

  function setStaticStyle(el, id, prop, value) {
    const base = staticBackupFor(el, id);
    if (!(prop in base.styles)) base.styles[prop] = el.style[prop];
    el.style[prop] = value;
  }

  // Une retouche retirée (annulation, réinitialisation) doit rendre l'élément exactement comme avant.
  function restoreStaticOverrides() {
    staticBackup.forEach((base) => {
      Object.entries(base.styles).forEach(([prop, value]) => { base.el.style[prop] = value; });
      if (base.nodes) base.el.replaceChildren(...base.nodes);
      if (base.img) {
        if (base.imgSrc === null) base.img.removeAttribute('src');
        else base.img.setAttribute('src', base.imgSrc);
      }
    });
    staticBackup.clear();
  }

  function applyOverridesAtTime(timeSec) {
    const all = Array.from(document.querySelectorAll('[data-tc-id]'));
    all.forEach((el) => {
      if (!isSceneElement(el)) return;
      const id = el.getAttribute('data-tc-id');
      if (!id) return;
      const isAdded = el.getAttribute('data-tc-added') === '1';
      const isSvg = el instanceof SVGElement;
      const ov = getElementOverride(id);
      const hasOv = isAdded || (overrides.elements && Boolean(overrides.elements[id]));
      if (!hasOv && el.getAttribute('data-tc-auto') === '1') return;

      if (ov.hidden) {
        setStaticStyle(el, id, 'visibility', 'hidden');
        setStaticStyle(el, id, 'pointerEvents', 'none');
        return;
      }
      el.style.visibility = 'visible';
      if (isAdded) {
        el.style.pointerEvents = interactive && !ov.locked ? 'auto' : 'none';
      }

      const baseT = baseTimingMap.get(id) || { startSec: 0, durationSec: Number(CFG.durationSec || 3) };
      const hasExplicitTiming = isAdded || typeof ov.startSec === 'number' || typeof ov.durationSec === 'number';
      const hasTimingOv = hasExplicitTiming || Boolean(ov.enterPreset) || Boolean(ov.exitPreset);
      // La fenêtre choisie par l'humain prime sur data-tc-start / data-tc-duration.
      if (hasExplicitTiming) el.removeAttribute('data-tc-window-hidden');
      let timeOp = 1;
      let pTx = 0, pTy = 0, pSc = 1;
      if (hasTimingOv) {
        const st = typeof ov.startSec === 'number' ? ov.startSec : baseT.startSec;
        const du = typeof ov.durationSec === 'number' ? Math.max(0.15, ov.durationSec) : baseT.durationSec;
        const en = st + du;
        if (timeSec < st || timeSec > en) {
          timeOp = 0;
        } else {
          const enterDur = Math.min(0.35, du * 0.4);
          const exitDur = Math.min(0.30, du * 0.35);
          const enterPreset = ov.enterPreset || (hasExplicitTiming ? 'fade' : 'none');
          if (enterPreset !== 'none' && timeSec - st < enterDur) {
            const m = evaluateMotionPreset(enterPreset, (timeSec - st) / enterDur, false);
            timeOp *= m.op; pTx += m.tx; pTy += m.ty; pSc *= m.sc;
          }
          if (ov.exitPreset && ov.exitPreset !== 'none' && en - timeSec < exitDur) {
            const m = evaluateMotionPreset(ov.exitPreset, 1 - (en - timeSec) / exitDur, true);
            timeOp *= m.op; pTx += m.tx; pTy += m.ty; pSc *= m.sc;
          }
        }
      }

      if (typeof ov.color === 'string' && ov.color) {
        setStaticStyle(el, id, 'color', ov.color);
        if (isSvg) {
          const svgTag = (el.tagName || '').toLowerCase();
          if ((svgTag === 'text' || svgTag === 'tspan' || svgTag === 'path' || svgTag === 'circle' || svgTag === 'rect') && el.getAttribute('fill') !== 'none') {
            setStaticStyle(el, id, 'fill', ov.color);
          }
        }
      }
      if (typeof ov.bgColor === 'string' && ov.bgColor) setStaticStyle(el, id, 'backgroundColor', ov.bgColor);
      if (typeof ov.fontSizePx === 'number' && ov.fontSizePx > 6) setStaticStyle(el, id, 'fontSize', `${ov.fontSizePx}px`);
      if (typeof ov.fontFamily === 'string' && ov.fontFamily) setStaticStyle(el, id, 'fontFamily', ov.fontFamily);
      if (typeof ov.fontWeight === 'string' && ov.fontWeight) setStaticStyle(el, id, 'fontWeight', ov.fontWeight);
      if (typeof ov.textAlign === 'string' && ov.textAlign) setStaticStyle(el, id, 'textAlign', ov.textAlign);
      if (typeof ov.borderRadiusPx === 'number') setStaticStyle(el, id, 'borderRadius', `${ov.borderRadiusPx}px`);
      if (typeof ov.zIndex === 'number') setStaticStyle(el, id, 'zIndex', String(ov.zIndex));

      if (typeof ov.text === 'string' && document.activeElement !== el) {
        if (isAdded) {
          if (ov.kind !== 'image' && ov.kind !== 'arrow') el.textContent = ov.text;
        } else if ((CFG.component === 'custom_html' || el.children.length === 0) && el.textContent !== ov.text) {
          const base = staticBackupFor(el, id);
          if (!base.nodes) base.nodes = Array.from(el.childNodes);
          el.textContent = ov.text;
        }
      }

      if (typeof ov.imageUrl === 'string' && ov.imageUrl) {
        const img = el.tagName === 'IMG' ? el : el.querySelector('img');
        if (img && img.getAttribute('src') !== ov.imageUrl) {
          const base = staticBackupFor(el, id);
          if (!base.img) {
            base.img = img;
            base.imgSrc = img.getAttribute('src');
          }
          img.setAttribute('src', ov.imageUrl);
        }
      }

      const snap = { opacity: '', transform: '', touchedOpacity: false, touchedTransform: false };
      if (hasOv || hasTimingOv) {
        snap.opacity = el.style.opacity;
        snap.touchedOpacity = true;
        const ovOp = typeof ov.opacity === 'number' ? clamp01(ov.opacity) : 1;
        if (hasExplicitTiming) {
          // User explicitly edited timing bar: user's window takes precedence over native revealAtSec!
          el.style.opacity = String(ovOp * timeOp);
        } else {
          const rawOp = el.style.opacity !== ''
            ? Number(el.style.opacity)
            : parseFloat(window.getComputedStyle(el).opacity);
          const baseOp = Number.isFinite(rawOp) ? rawOp : 1;
          el.style.opacity = String(baseOp * ovOp * timeOp);
        }
      }

      const dx = Number(ov.dx || 0) + pTx;
      const dy = Number(ov.dy || 0) + pTy;
      const sx = (typeof ov.scaleX === 'number' ? ov.scaleX : (typeof ov.scale === 'number' ? ov.scale : 1)) * pSc;
      const sy = (typeof ov.scaleY === 'number' ? ov.scaleY : (typeof ov.scale === 'number' ? ov.scale : 1)) * pSc;
      const rot = Number(ov.rotationDeg || 0);
      const hasXform = isAdded || Math.abs(dx) > 0.1 || Math.abs(dy) > 0.1 || Math.abs(sx - 1) > 0.001 || Math.abs(sy - 1) > 0.001 || Math.abs(rot) > 0.05;
      if (hasXform) {
        if (isSvg) {
          setStaticStyle(el, id, 'transformBox', 'fill-box');
          setStaticStyle(el, id, 'transformOrigin', 'center');
        }
        snap.transform = el.style.transform;
        snap.touchedTransform = true;
        let baseX = '';
        if (isAdded) {
          baseX = 'translate(-50%, -50%)';
        } else if (el.style.transform && el.style.transform.trim()) {
          baseX = el.style.transform.trim();
        } else {
          // Rien en ligne : on garde le transform de la feuille de style (ex. un centrage CSS).
          const csT = window.getComputedStyle(el).transform;
          baseX = csT && csT !== 'none' ? csT : '';
        }
        // Décalage écran à gauche de baseX ; rotation et échelle locales à droite.
        const preParts = [];
        const postParts = [];
        if (Math.abs(dx) > 0.1 || Math.abs(dy) > 0.1) {
          preParts.push(`translate(${dx.toFixed(1)}px, ${dy.toFixed(1)}px)`);
        }
        if (Math.abs(rot) > 0.05) postParts.push(`rotate(${rot.toFixed(1)}deg)`);
        if (Math.abs(sx - 1) > 0.001 || Math.abs(sy - 1) > 0.001) {
          postParts.push(`scale(${sx.toFixed(4)}, ${sy.toFixed(4)})`);
        }
        const combined = [...preParts, baseX, ...postParts].filter(Boolean).join(' ').trim();
        if (combined) el.style.transform = combined;
      }
      if (snap.touchedOpacity || snap.touchedTransform) appliedInlineBackup.set(id, snap);
    });
  }

  function collectLayers() {
    const out = [];
    const all = Array.from(document.querySelectorAll('[data-tc-id]'));
    all.forEach((el, idx) => {
      if (!isSceneElement(el)) return;
      const id = el.getAttribute('data-tc-id');
      if (!id) return;
      const isAdded = el.getAttribute('data-tc-added') === '1';
      const ov = getElementOverride(id);
      const baseT = baseTimingMap.get(id) || { startSec: 0, durationSec: Number(CFG.durationSec || 3) };
      const r = el.getBoundingClientRect();
      const textNode = el.hasAttribute('data-mc-text-path') || el.hasAttribute('data-mc-num-path')
        ? el
        : el.querySelector('[data-mc-text-path], [data-mc-num-path]');
      const label =
        el.getAttribute('data-tc-label') ||
        (isAdded ? ov.label : null) ||
        id.replace(/_/g, ' ');
      const computedStyle = baseStyleMap.get(id) || readComputedStyleSnapshot(el);
      out.push({
        id,
        label,
        kind: el.getAttribute('data-tc-kind') || (isAdded ? ov.kind : 'element') || 'element',
        isAdded,
        order: idx,
        startSec: typeof ov.startSec === 'number' ? ov.startSec : baseT.startSec,
        durationSec: typeof ov.durationSec === 'number' ? ov.durationSec : baseT.durationSec,
        hidden: Boolean(ov.hidden),
        locked: Boolean(ov.locked),
        text: typeof ov.text === 'string' ? ov.text : ((textNode && textNode.textContent) || baseTextMap.get(id) || '').trim().slice(0, 160),
        textPath: textNode ? textNode.getAttribute('data-mc-text-path') : null,
        numPath: textNode ? textNode.getAttribute('data-mc-num-path') : null,
        rect: { x: Math.round(r.left), y: Math.round(r.top), w: Math.round(r.width), h: Math.round(r.height) },
        computedStyle,
        override: ov,
      });
    });
    return out;
  }

  function updateFigmaSelectionBox() {
    if (!figmaLayer || !selBoxEl) return;
    if (!interactive || !selectedId) {
      selBoxEl.style.display = 'none';
      return;
    }
    const el = findElementById(selectedId);
    if (!el || getElementOverride(selectedId).hidden) {
      selBoxEl.style.display = 'none';
      return;
    }
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) {
      selBoxEl.style.display = 'none';
      return;
    }
    selBoxEl.style.display = 'block';
    selBoxEl.style.left = `${Math.round(r.left - 4)}px`;
    selBoxEl.style.top = `${Math.round(r.top - 4)}px`;
    selBoxEl.style.width = `${Math.round(r.width + 8)}px`;
    selBoxEl.style.height = `${Math.round(r.height + 8)}px`;
  }

  function setInteractiveMode(enabled) {
    interactive = Boolean(enabled);
    document.body.classList.toggle('mc-interactive', interactive);
    if (figmaLayer) figmaLayer.style.display = interactive ? 'block' : 'none';
    addedLayer.querySelectorAll('[data-tc-added="1"]').forEach((n) => {
      if (isSceneElement(n)) n.style.pointerEvents = interactive ? 'auto' : 'none';
    });
    if (!interactive) {
      selectedId = null;
      if (snapVEl) snapVEl.style.display = 'none';
      if (snapHEl) snapHEl.style.display = 'none';
      showHud('');
    }
    updateFigmaSelectionBox();
  }

  function selectElement(id, byUser = false) {
    selectedId = id || null;
    document.querySelectorAll('[data-tc-id].mc-selected').forEach((n) => n.classList.remove('mc-selected'));
    if (selectedId) {
      const node = findElementById(selectedId);
      if (node) node.classList.add('mc-selected');
    }
    updateFigmaSelectionBox();
    postParent({ type: 'ls-select', elementId: selectedId, byUser });
  }

  function stagePoint(e) {
    return {
      stageX: clamp01(e.clientX / Math.max(1, Number(CFG.width) || window.innerWidth)),
      stageY: clamp01(e.clientY / Math.max(1, Number(CFG.height) || window.innerHeight)),
    };
  }

  function setHovered(id) {
    if (id === hoveredId) return;
    hoveredId = id;
    postParent({ type: 'ls-hover', elementId: id });
  }

  function showHostHover(id) {
    document.querySelectorAll('[data-tc-id].mc-host-hover').forEach((n) => n.classList.remove('mc-host-hover'));
    const node = findElementById(id);
    if (node) node.classList.add('mc-host-hover');
  }

  const baseSeek = typeof window.__tcSeek === 'function' ? window.__tcSeek : () => {};
  function wrappedSeek(timeSec) {
    restorePreOverrideInlineStyles();
    currentTimeSec = Math.max(0, Number(timeSec) || 0);
    baseSeek(currentTimeSec);
    applyOverridesAtTime(currentTimeSec);
    if (interactive) updateFigmaSelectionBox();
  }
  window.__tcSeek = wrappedSeek;

  function emitOverridesChanged(elementId, patch) {
    postParent({
      type: 'ls-override-patch',
      elementId,
      patch,
      overrides: JSON.parse(JSON.stringify(overrides)),
      layers: collectLayers(),
    });
  }

  function computeSnappedDelta(el, origDx, origDy, rawDx, rawDy, bypassSnap) {
    let dx = Math.round(origDx + rawDx);
    let dy = Math.round(origDy + rawDy);
    if (snapVEl) snapVEl.style.display = 'none';
    if (snapHEl) snapHEl.style.display = 'none';
    if (bypassSnap) return { dx, dy };

    const W = Number(CFG.width || 1920);
    const H = Number(CFG.height || 1080);
    const r = el.getBoundingClientRect();
    const curCx = r.left + r.width / 2;
    const curCy = r.top + r.height / 2;
    const prevOv = getElementOverride(el.getAttribute('data-tc-id'));
    const nextCx = curCx + (dx - Number(prevOv.dx || 0));
    const nextCy = curCy + (dy - Number(prevOv.dy || 0));
    const TH = 12;

    for (const tx of [W * 0.5, W * 0.1, W * 0.9]) {
      if (Math.abs(nextCx - tx) <= TH) {
        dx += Math.round(tx - nextCx);
        if (snapVEl) { snapVEl.style.left = `${Math.round(tx)}px`; snapVEl.style.display = 'block'; }
        break;
      }
    }
    for (const ty of [H * 0.5, H * 0.1, H * 0.9]) {
      if (Math.abs(nextCy - ty) <= TH) {
        dy += Math.round(ty - nextCy);
        if (snapHEl) { snapHEl.style.top = `${Math.round(ty)}px`; snapHEl.style.display = 'block'; }
        break;
      }
    }
    return { dx, dy };
  }

  /** Édite un élément SVG `<text>` via un `<input>` HTML temporaire (contentEditable ne s'applique pas à SVGTextElement). */
  function openSvgInlineInput(editNode, initialValue, onCommit) {
    const existing = document.getElementById('tc-svg-inline-input');
    if (existing) existing.remove();
    const r = editNode.getBoundingClientRect();
    const W = Number(CFG.width || window.innerWidth || 1920);
    const H = Number(CFG.height || window.innerHeight || 1080);
    const inp = document.createElement('input');
    inp.id = 'tc-svg-inline-input';
    inp.type = 'text';
    inp.value = initialValue;
    const boxW = Math.max(180, Math.min(W - 32, Math.round(r.width + 48)));
    const boxH = Math.max(38, Math.round(r.height + 16));
    const left = Math.max(16, Math.min(W - boxW - 16, Math.round(r.left + r.width / 2 - boxW / 2)));
    const top = Math.max(16, Math.min(H - boxH - 16, Math.round(r.top + r.height / 2 - boxH / 2)));
    const cs = window.getComputedStyle(editNode);
    const fontPx = Math.max(16, Math.min(48, Math.round(parseFloat(cs.fontSize) || 24)));
    inp.style.cssText = [
      'position:fixed',
      `left:${left}px`,
      `top:${top}px`,
      `width:${boxW}px`,
      `height:${boxH}px`,
      'z-index:140',
      'padding:4px 12px',
      'border:3px solid #22C55E',
      'border-radius:8px',
      'background:rgba(17,19,24,0.94)',
      'color:#F8FAFC',
      `font-size:${fontPx}px`,
      'font-weight:700',
      'text-align:center',
      'outline:none',
      'box-shadow:0 12px 32px rgba(0,0,0,0.55)',
    ].join(';');
    document.body.appendChild(inp);
    inp.focus();
    inp.select();

    let done = false;
    const finish = (commit) => {
      if (done) return;
      done = true;
      inp.removeEventListener('blur', onBlur);
      inp.removeEventListener('keydown', onKey);
      const val = inp.value;
      inp.remove();
      onCommit(commit, val);
    };
    const onBlur = () => finish(true);
    const onKey = (ke) => {
      ke.stopPropagation();
      if (ke.key === 'Enter') { ke.preventDefault(); finish(true); }
      else if (ke.key === 'Escape') { ke.preventDefault(); finish(false); }
    };
    inp.addEventListener('blur', onBlur);
    inp.addEventListener('keydown', onKey);
  }

  window.addEventListener('message', (evt) => {
    const data = evt.data;
    if (!data || typeof data !== 'object') return;
    if (data.type === 'ls-seek' || data.type === 'mc-seek') {
      wrappedSeek(Number(data.timeSec || 0));
    } else if (data.type === 'ls-set-interactive') {
      setInteractiveMode(Boolean(data.enabled));
    } else if (data.type === 'ls-set-overrides') {
      restorePreOverrideInlineStyles();
      restoreStaticOverrides();
      overrides = normalizeOverrides(data.overrides);
      renderAddedElements();
      wrappedSeek(currentTimeSec);
      postParent({ type: 'ls-layers', layers: collectLayers() });
    } else if (data.type === 'ls-select') {
      selectElement(typeof data.elementId === 'string' ? data.elementId : null);
    } else if (data.type === 'ls-hover') {
      showHostHover(typeof data.elementId === 'string' ? data.elementId : null);
    } else if (data.type === 'ls-inspect') {
      postParent({ type: 'ls-layers', layers: collectLayers() });
    }
  });

  // Alt+clic : le Studio choisit parmi tous les calques empilés sous le point.
  document.addEventListener('pointerdown', (e) => {
    if (!interactive || e.button !== 0 || !e.altKey) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    altPick = { x: e.clientX, y: e.clientY };
  }, true);

  document.addEventListener('contextmenu', (e) => {
    if (!interactive || (e.target instanceof Element && e.target.closest('[contenteditable="true"], #tc-svg-inline-input'))) return;
    e.preventDefault();
    postParent({ type: 'ls-context-menu', ...stagePoint(e) });
  });

  document.addEventListener('pointerover', (e) => {
    if (!interactive || dragState || !(e.target instanceof Element)) return;
    const el = e.target.closest('[data-tc-id]');
    setHovered(el ? el.getAttribute('data-tc-id') : null);
  });
  document.documentElement.addEventListener('pointerleave', () => setHovered(null));

  document.addEventListener('pointerdown', (e) => {
    if (!interactive || e.button !== 0) return;
    const target = e.target;
    if (!(target instanceof Element)) return;
    if (target.closest('[contenteditable="true"], #tc-svg-inline-input')) return;
    if (target.closest('[data-mc-target-slide]') || target.closest('[data-mc-target-resize]')) return;

    const handleEl = target.closest('[data-tc-handle]');
    if (handleEl && selectedId) {
      const el = findElementById(selectedId);
      const ov = getElementOverride(selectedId);
      if (!el || ov.locked) return;
      e.preventDefault();
      e.stopPropagation();
      notifyGestureActive();
      const handle = handleEl.getAttribute('data-tc-handle');
      const r = el.getBoundingClientRect();
      const cx = r.left + r.width / 2;
      const cy = r.top + r.height / 2;
      dragState = {
        mode: handle === 'rotate' ? 'rotate' : 'resize',
        handle,
        elementId: selectedId,
        el,
        startX: e.clientX,
        startY: e.clientY,
        cx,
        cy,
        startAngle: Math.atan2(e.clientY - cy, e.clientX - cx),
        origW: Math.max(20, r.width),
        origH: Math.max(20, r.height),
        origDx: Number(ov.dx || 0),
        origDy: Number(ov.dy || 0),
        origScaleX: typeof ov.scaleX === 'number' ? ov.scaleX : (typeof ov.scale === 'number' ? ov.scale : 1),
        origScaleY: typeof ov.scaleY === 'number' ? ov.scaleY : (typeof ov.scale === 'number' ? ov.scale : 1),
        origRot: Number(ov.rotationDeg || 0),
        moved: false,
      };
      return;
    }

    const boxEl = target.closest('[data-tc-id]');
    if (isSceneElement(boxEl)) {
      const id = boxEl.getAttribute('data-tc-id');
      if (!id) return;
      selectElement(id, true);
      const ov = getElementOverride(id);
      if (ov.locked) return;
      dragState = {
        mode: 'move',
        elementId: id,
        el: boxEl,
        startX: e.clientX,
        startY: e.clientY,
        origDx: Number(ov.dx || 0),
        origDy: Number(ov.dy || 0),
        moved: false,
      };
      return;
    }

    selectElement(null);
    postParent({ type: 'ls-background-click', ...stagePoint(e) });
  }, true);

  window.addEventListener('pointermove', (e) => {
    if (!dragState || !interactive) return;
    const dxClient = e.clientX - dragState.startX;
    const dyClient = e.clientY - dragState.startY;
    const ov = ensureElementOverride(dragState.elementId);

    if (dragState.mode === 'move') {
      if (!dragState.moved && Math.hypot(dxClient, dyClient) < 3) return;
      dragState.moved = true;
      notifyGestureActive();
      let rawDx = dxClient;
      let rawDy = dyClient;
      if (e.shiftKey) {
        if (Math.abs(rawDx) >= Math.abs(rawDy)) rawDy = 0;
        else rawDx = 0;
      }
      const snapped = computeSnappedDelta(dragState.el, dragState.origDx, dragState.origDy, rawDx, rawDy, e.ctrlKey);
      ov.dx = snapped.dx;
      ov.dy = snapped.dy;
      wrappedSeek(currentTimeSec);
      showHud(`X: ${ov.dx >= 0 ? '+' : ''}${ov.dx}px · Y: ${ov.dy >= 0 ? '+' : ''}${ov.dy}px`);
    } else if (dragState.mode === 'resize') {
      dragState.moved = true;
      notifyGestureActive();
      const h = dragState.handle;
      const sxSign = h.includes('w') ? -1 : (h.includes('e') ? 1 : 0);
      const sySign = h.includes('n') ? -1 : (h.includes('s') ? 1 : 0);
      const uniform = h.length === 2 && !e.shiftKey;
      let nextSx = dragState.origScaleX;
      let nextSy = dragState.origScaleY;
      if (uniform) {
        const d = (dxClient * sxSign + dyClient * sySign) / Math.max(80, (dragState.origW + dragState.origH) * 0.5);
        const sc = Math.max(0.2, Math.min(3.0, Math.round((dragState.origScaleX * (1 + d)) * 100) / 100));
        nextSx = sc;
        nextSy = sc;
      } else {
        if (sxSign !== 0) {
          const factorX = 1 + (dxClient * sxSign) / Math.max(60, dragState.origW * 0.5);
          nextSx = Math.max(0.2, Math.min(3.0, Math.round((dragState.origScaleX * factorX) * 100) / 100));
        }
        if (sySign !== 0) {
          const factorY = 1 + (dyClient * sySign) / Math.max(60, dragState.origH * 0.5);
          nextSy = Math.max(0.2, Math.min(3.0, Math.round((dragState.origScaleY * factorY) * 100) / 100));
        }
      }
      ov.scaleX = nextSx;
      ov.scaleY = nextSy;
      ov.scale = nextSx;
      wrappedSeek(currentTimeSec);
      showHud(`Échelle : ${Math.round(nextSx * 100)}% × ${Math.round(nextSy * 100)}%`);
    } else if (dragState.mode === 'rotate') {
      dragState.moved = true;
      notifyGestureActive();
      const curAngle = Math.atan2(e.clientY - dragState.cy, e.clientX - dragState.cx);
      let deg = dragState.origRot + ((curAngle - dragState.startAngle) * 180) / Math.PI;
      if (e.shiftKey) deg = Math.round(deg / 15) * 15;
      else deg = Math.round(deg * 10) / 10;
      ov.rotationDeg = deg;
      wrappedSeek(currentTimeSec);
      showHud(`Rotation : ${deg.toFixed(1)}°`);
    }
  });

  window.addEventListener('pointerup', (e) => {
    if (altPick) {
      const still = Math.hypot(e.clientX - altPick.x, e.clientY - altPick.y) <= 3;
      altPick = null;
      if (still) postParent({ type: 'ls-alt-pick', ...stagePoint(e) });
      return;
    }
    if (!dragState) return;
    const st = dragState;
    dragState = null;
    if (snapVEl) snapVEl.style.display = 'none';
    if (snapHEl) snapHEl.style.display = 'none';
    showHud('');
    if (st.moved) {
      emitOverridesChanged(st.elementId, getElementOverride(st.elementId));
    }
  });

  document.addEventListener('dblclick', (e) => {
    if (!interactive) return;
    const target = e.target;
    if (!(target instanceof Element)) return;
    const addedEl = target.closest('[data-tc-added="1"]');
    if (addedEl instanceof HTMLElement) {
      const id = addedEl.getAttribute('data-tc-id');
      const item = (overrides.added || []).find((a) => a.id === id);
      if (!item || item.kind === 'image' || item.kind === 'arrow' || item.locked) return;
      e.preventDefault();
      e.stopPropagation();
      notifyGestureActive();
      const prev = addedEl.textContent || '';
      addedEl.contentEditable = 'true';
      addedEl.focus();
      const finish = (commit) => {
        addedEl.removeEventListener('blur', onBlur);
        addedEl.removeEventListener('keydown', onKey);
        addedEl.contentEditable = 'false';
        const val = (addedEl.textContent || '').trim();
        if (commit && val && val !== prev) {
          item.text = val;
          emitOverridesChanged(id, item);
        } else if (!commit) {
          addedEl.textContent = prev;
        }
      };
      const onBlur = () => finish(true);
      const onKey = (ke) => {
        if (ke.key === 'Enter' && !ke.shiftKey) { ke.preventDefault(); finish(true); }
        else if (ke.key === 'Escape') { ke.preventDefault(); finish(false); }
      };
      addedEl.addEventListener('blur', onBlur);
      addedEl.addEventListener('keydown', onKey);
      return;
    }

    let editNode =
      target.closest('[data-mc-num-path]') ||
      target.closest('[data-mc-text-path]') ||
      null;
    if (!editNode) {
      const containerBox = target.closest('[data-tc-id]');
      if (isSceneElement(containerBox)) {
        const editableDescendants = Array.from(containerBox.querySelectorAll('[data-mc-num-path], [data-mc-text-path]'));
        if (editableDescendants.length === 1) {
          editNode = editableDescendants[0];
        } else if (editableDescendants.length > 1) {
          let best = editableDescendants[0];
          let bestDist = Infinity;
          for (const cand of editableDescendants) {
            const cr = cand.getBoundingClientRect();
            const dist = Math.abs(e.clientY - (cr.top + cr.height / 2));
            if (dist < bestDist) { bestDist = dist; best = cand; }
          }
          editNode = best;
        } else if (CFG.component === 'custom_html') {
          editNode = containerBox;
        }
      }
    }
    if (!isSceneElement(editNode)) return;
    const box = editNode.closest('[data-tc-id]');
    const boxId = box ? box.getAttribute('data-tc-id') : null;
    if (boxId && getElementOverride(boxId).locked) return;

    e.preventDefault();
    e.stopPropagation();
    notifyGestureActive();
    const numPath = editNode.getAttribute('data-mc-num-path');
    const textPath = editNode.getAttribute('data-mc-text-path');
    const prev = editNode.textContent || '';
    const initialEditVal =
      numPath && CFG.params && CFG.params[numPath] !== undefined ? String(CFG.params[numPath]) : prev;
    // La frappe modifie les nœuds eux-mêmes : on en garde une copie, seule façon de revenir au texte d'origine.
    const textBase = !numPath && !textPath && boxId ? staticBackupFor(editNode, boxId) : null;
    const nodesBefore = textBase && !textBase.nodes ? Array.from(editNode.childNodes, (n) => n.cloneNode(true)) : null;

    const commitValue = (commit, rawInput) => {
      const raw = String(rawInput ?? '').trim();
      if (commit && raw !== prev) {
        if (numPath) {
          const parsed = Number(raw.replace(/[^\d.-]/g, ''));
          if (Number.isFinite(parsed)) {
            if (CFG.params) CFG.params[numPath] = parsed;
            postParent({ type: 'ls-text-patch', elementId: boxId, numPath, value: parsed, overrides });
          }
          wrappedSeek(currentTimeSec);
        } else if (textPath) {
          editNode.textContent = raw;
          postParent({ type: 'ls-text-patch', elementId: boxId, textPath, value: raw, overrides });
        } else if (boxId) {
          if (textBase && nodesBefore) textBase.nodes = nodesBefore;
          editNode.textContent = raw;
          const ov = ensureElementOverride(boxId);
          ov.text = raw;
          emitOverridesChanged(boxId, ov);
        }
      } else if (!commit) {
        editNode.textContent = prev;
      }
      updateFigmaSelectionBox();
    };

    if (editNode instanceof SVGElement) {
      openSvgInlineInput(editNode, initialEditVal, commitValue);
      return;
    }

    if (numPath && CFG.params && CFG.params[numPath] !== undefined) {
      editNode.textContent = initialEditVal;
    }
    editNode.contentEditable = 'true';
    editNode.focus();
    try {
      const range = document.createRange();
      range.selectNodeContents(editNode);
      const sel = window.getSelection();
      if (sel) { sel.removeAllRanges(); sel.addRange(range); }
    } catch {}

    const finish = (commit) => {
      editNode.removeEventListener('blur', onBlur);
      editNode.removeEventListener('keydown', onKey);
      editNode.contentEditable = 'false';
      commitValue(commit, editNode.textContent || '');
    };
    const onBlur = () => finish(true);
    const onKey = (ke) => {
      if (ke.key === 'Enter' && !ke.shiftKey) { ke.preventDefault(); finish(true); }
      else if (ke.key === 'Escape') { ke.preventDefault(); finish(false); }
    };
    editNode.addEventListener('blur', onBlur);
    editNode.addEventListener('keydown', onKey);
  }, true);

  window.addEventListener('keydown', (e) => {
    const active = document.activeElement;
    if (active && (active.getAttribute('contenteditable') === 'true' || active.tagName === 'INPUT' || active.tagName === 'TEXTAREA')) return;
    if (interactive) {
      // Le clavier appartient à l'iframe tant qu'elle a le focus : ces raccourcis sont ceux du Studio.
      const key = e.key.toLowerCase();
      const mod = e.ctrlKey || e.metaKey;
      let action = null;
      if (mod && !e.shiftKey && key === 'z') action = 'undo';
      else if (mod && (key === 'y' || (e.shiftKey && key === 'z'))) action = 'redo';
      else if (e.code === 'Space' && !mod && !e.altKey) action = 'toggle_play';
      if (action) {
        e.preventDefault();
        postParent({ type: 'ls-host-shortcut', action });
        return;
      }
    }
    if (!interactive || !selectedId) return;
    if (e.key === 'Escape') { selectElement(null); return; }
    const ov = ensureElementOverride(selectedId);
    if (ov.locked) return;
    const step = e.shiftKey ? 10 : 2;
    if (e.key === 'ArrowLeft') { e.preventDefault(); ov.dx = Number(ov.dx || 0) - step; wrappedSeek(currentTimeSec); emitOverridesChanged(selectedId, ov); }
    else if (e.key === 'ArrowRight') { e.preventDefault(); ov.dx = Number(ov.dx || 0) + step; wrappedSeek(currentTimeSec); emitOverridesChanged(selectedId, ov); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); ov.dy = Number(ov.dy || 0) - step; wrappedSeek(currentTimeSec); emitOverridesChanged(selectedId, ov); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); ov.dy = Number(ov.dy || 0) + step; wrappedSeek(currentTimeSec); emitOverridesChanged(selectedId, ov); }
    else if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      const idx = (overrides.added || []).findIndex((a) => a.id === selectedId);
      if (idx >= 0) {
        overrides.added.splice(idx, 1);
        renderAddedElements();
        const removedId = selectedId;
        selectElement(null);
        emitOverridesChanged(removedId, { deleted: true });
      } else {
        ov.hidden = true;
        wrappedSeek(currentTimeSec);
        emitOverridesChanged(selectedId, ov);
        selectElement(null);
      }
    }
  });

  const bootLiveRuntime = () => {
    indexSceneElements();
    renderAddedElements();
    setInteractiveMode(interactive);
    wrappedSeek(currentTimeSec);
    postParent({ type: 'ls-ready', layers: collectLayers() });
  };
  if (window.__tcWaitForThree && !window.__tcReady) {
    window.addEventListener('tc-stage-ready', bootLiveRuntime, { once: true });
  } else {
    bootLiveRuntime();
  }
})();
