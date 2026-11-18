// React's streamed Suspense reveal uses requestAnimationFrame. Chromium pauses
// it in a hidden native child, before that child can acknowledge its project.
// Only the initial hidden startup uses a timer; normal animation resumes once
// the project is settled or the document has been presented.
const APP_PORT = (typeof import.meta !== "undefined" && import.meta.env ? import.meta.env.VITE_TRACK_APP_PORT : undefined)
  || (typeof process !== "undefined" ? process.env.VITE_TRACK_APP_PORT || process.env.TRACK_APP_PORT : undefined)
  || "3100";

export const TOOLS_BACKGROUND_STARTUP_SCRIPT = `(() => {
  if (location.origin !== 'http://127.0.0.1:${APP_PORT}' || !/^\\/tools\\/?$/.test(location.pathname)) return;
  if (window.__trackToolsBackgroundStartup) return;
  window.__trackToolsBackgroundStartup = true;
  const request = window.requestAnimationFrame.bind(window);
  const cancel = window.cancelAnimationFrame.bind(window);
  const pending = new Map();
  let next = 0;
  let starting = document.hidden;
  const deadline = performance.now() + 30000;
  let remaining = 512;
  window.requestAnimationFrame = callback => {
    if (!starting || !document.hidden || performance.now() >= deadline || remaining-- <= 0) return request(callback);
    const id = --next;
    const finish = time => {
      const entry = pending.get(id);
      if (!entry) return;
      pending.delete(id);
      cancel(entry.frame);
      clearTimeout(entry.timer);
      callback(time);
    };
    const entry = { frame: request(finish), timer: setTimeout(() => finish(performance.now()), 50) };
    pending.set(id, entry);
    return id;
  };
  window.cancelAnimationFrame = id => {
    const entry = pending.get(id);
    if (!entry) return cancel(id);
    pending.delete(id);
    cancel(entry.frame);
    clearTimeout(entry.timer);
  };
  const settled = () => { starting = false; };
  window.addEventListener('track-content:desktop-project-context-settled', settled, { once: true });
  document.addEventListener('visibilitychange', () => { if (!document.hidden) settled(); });
})();`;
