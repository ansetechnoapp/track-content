(function () {
  "use strict";
  const clamp01 = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);
  const lerp = (a, b, t) => a + (b - a) * t;
  const cubicBezier = (x1, y1, x2, y2) => (t) => {
    t = clamp01(t);
    const bez = (u, a, b) => 3 * (1 - u) * (1 - u) * u * a + 3 * (1 - u) * u * u * b + u * u * u;
    let lo = 0, hi = 1;
    for (let i = 0; i < 18; i += 1) {
      const m = (lo + hi) * 0.5;
      if (bez(m, x1, x2) < t) lo = m;
      else hi = m;
    }
    return bez((lo + hi) * 0.5, y1, y2);
  };
  const EASES = Object.freeze({
    linear: (t) => clamp01(t),
    easeOut: (t) => 1 - Math.pow(1 - clamp01(t), 3),
    snappy: cubicBezier(0.16, 1.0, 0.3, 1.0),
    springOvershoot: cubicBezier(0.22, 1.28, 0.36, 1.0),
    cubicBezier,
  });
  const resolveEase = (ease) => (typeof ease === "function" ? ease : EASES[ease] || EASES.easeOut);
  const selectNodes = (target) => {
    if (typeof target === "string") return Array.from(document.querySelectorAll(target));
    if (Array.isArray(target)) return target;
    return target ? [target] : [];
  };
  const applyProps = (node, state) => {
    if (!node || !node.style) return;
    const tx = state.x ?? 0, ty = state.y ?? 0;
    const sx = state.scaleX ?? state.scale ?? 1, sy = state.scaleY ?? state.scale ?? 1;
    const rot = state.rotation ?? 0;
    if (state.x !== undefined || state.y !== undefined || state.scale !== undefined || state.scaleX !== undefined || state.scaleY !== undefined || state.rotation !== undefined) {
      node.style.transform = `translate3d(${tx}px, ${ty}px, 0) scale(${sx}, ${sy}) rotate(${rot}deg)`;
    }
    if (state.opacity !== undefined) node.style.opacity = String(clamp01(state.opacity));
    if (state.width !== undefined) node.style.width = typeof state.width === "number" ? `${state.width}%` : String(state.width);
    if (state.height !== undefined) node.style.height = typeof state.height === "number" ? `${state.height}%` : String(state.height);
    if (state.backgroundColor !== undefined) node.style.backgroundColor = String(state.backgroundColor);
    if (state.color !== undefined) node.style.color = String(state.color);
  };
  function createTimeline(id = "default") {
    const entries = [];
    let cursorSec = 0;
    const tl = {
      to(target, vars = {}, at) {
        const dur = Math.max(0.0001, Number(vars.duration ?? 0.4));
        const start = at === undefined ? cursorSec : Number(at);
        const stagger = Number(vars.stagger || 0);
        const ease = resolveEase(vars.ease);
        const nodes = selectNodes(target);
        nodes.forEach((node, idx) => {
          const s = start + idx * stagger;
          entries.push({ node, start: s, end: s + dur, from: vars.from || {}, to: vars, ease });
          cursorSec = Math.max(cursorSec, s + dur);
        });
        return tl;
      },
      fromTo(target, fromVars = {}, toVars = {}, at) {
        return tl.to(target, { ...toVars, from: fromVars }, at);
      },
      set(target, vars = {}, at) {
        return tl.to(target, { ...vars, duration: 0.0001 }, at);
      },
      pause() { return tl; },
      seek(seconds) {
        const tSec = Math.max(0, Number(seconds) || 0);
        const byNode = new Map();
        for (const entry of entries) {
          const p = entry.ease(clamp01((tSec - entry.start) / Math.max(0.0001, entry.end - entry.start)));
          const state = byNode.get(entry.node) || {};
          for (const key of ["x", "y", "scale", "scaleX", "scaleY", "rotation", "opacity", "width", "height"]) {
            if (entry.to[key] === undefined) continue;
            const startVal = entry.from[key] !== undefined ? Number(entry.from[key]) : (key.startsWith("scale") || key === "opacity" ? 1 : 0);
            state[key] = lerp(startVal, Number(entry.to[key]), p);
          }
          for (const key of ["backgroundColor", "color"]) {
            if (entry.to[key] !== undefined && p >= 0.5) state[key] = entry.to[key];
            else if (entry.from[key] !== undefined && p < 0.5) state[key] = entry.from[key];
          }
          byNode.set(entry.node, state);
        }
        for (const [node, state] of byNode.entries()) applyProps(node, state);
        return tl;
      },
    };
    globalThis.__timelines = globalThis.__timelines || {};
    globalThis.__timelines[id] = tl;
    return tl;
  }
  globalThis.TrackContentTimeline = Object.freeze({
    engine: "motion_local",
    version: "motion-timeline-1",
    ease: EASES,
    timeline: createTimeline,
    set: (target, vars) => selectNodes(target).forEach((node) => applyProps(node, vars || {})),
  });
})();
