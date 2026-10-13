// Executed only after the user activates media controls, outside Google sign-in.
(function (command, projectToken, retainedUrls) {
  "use strict";
  const key = "__trackContentMediaPickerV1";
  const old = globalThis[key];
  if (command === "stop" || (old && old.projectToken !== projectToken)) {
    if (old) old.stop();
    delete globalThis[key];
    if (command === "stop") return { active: false, items: [], page: location.href };
  }
  if (command === "start" && !globalThis[key]) {
    if (!/^https?:$/.test(location.protocol) || location.hostname === "accounts.google.com") {
      throw new Error("Media selection is unavailable on sign-in pages.");
    }
    const state = { projectToken, page: location.href, active: false,
      items: new Map(), marks: new Map(), nextSelectionIndex: 1 };
    const badge = document.createElement("div");
    badge.textContent = "Track Content · clique sur les médias à importer · 0 sélection";
    badge.style.cssText = "position:fixed;bottom:18px;left:18px;z-index:2147483647;" +
      "background:#182123;color:#d8f97d;padding:10px 16px;border:1px solid #d8f97d;" +
      "border-radius:10px;font:14px system-ui;pointer-events:none;box-shadow:0 3px 16px #0008";
    document.documentElement.appendChild(badge);
    function mediaAt(event) {
      const path = event.composedPath().filter(node => node instanceof Element);
      const interactive = node => node.matches(
        "button,a,input,select,textarea,summary,[role=button],[role=menuitem],[contenteditable=true]"
      );
      const mediaIndex = path.findIndex(node => node.matches("img,video"));
      if (mediaIndex >= 0) {
        const media = path[mediaIndex];
        // An overlay control before the media in the event path is an action,
        // not a click on the media surface.
        if (path.slice(0, mediaIndex).some(interactive)) return null;
        const rect = media.getBoundingClientRect();
        if (rect.width < 64 || rect.height < 64) return null;
        const video = media instanceof HTMLVideoElement;
        const src = media.currentSrc || media.src;
        if (!src) return null;
        return { node: media, url: new URL(src, location.href).href,
          kind: video ? "video" : "image", width: Math.round(rect.width),
          height: Math.round(rect.height), name: media.getAttribute("alt") || "" };
      }

      // Only accept a URL background on an element in the hit path. Never search
      // descendants: a click on empty card chrome must not select a nearby image.
      const backgroundIndex = path.findIndex(node =>
        /^url\(["']?(.*?)["']?\)$/.test(getComputedStyle(node).backgroundImage)
      );
      if (backgroundIndex < 0 || backgroundIndex > 1 || path.slice(0, backgroundIndex).some(interactive)) return null;
      const node = path[backgroundIndex];
      if (node === document.body || node === document.documentElement) return null;
      const match = /^url\(["']?(.*?)["']?\)$/.exec(getComputedStyle(node).backgroundImage);
      const rect = node.getBoundingClientRect();
      if (!match || rect.width < 64 || rect.height < 64) return null;
      return { node, url: new URL(match[1], location.href).href, kind: "image",
        width: Math.round(rect.width), height: Math.round(rect.height), name: "" };
    }
    function restore(url) {
      const mark = state.marks.get(url);
      if (mark) { mark.node.style.outline = mark.outline; mark.node.style.outlineOffset = mark.offset; }
      state.marks.delete(url);
    }
    function clicked(event) {
      if (location.href !== state.page) { state.stop(); delete globalThis[key]; return; }
      const item = mediaAt(event);
      if (!item) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (state.items.has(item.url)) {
        state.items.delete(item.url); restore(item.url);
      } else if (state.items.size < 100) {
        state.marks.set(item.url, { node: item.node, outline: item.node.style.outline,
          offset: item.node.style.outlineOffset });
        item.node.style.outline = "4px solid #d8f97d";
        item.node.style.outlineOffset = "-4px";
        state.items.set(item.url, { url: item.url, selection_index: state.nextSelectionIndex++, kind: item.kind,
          width: item.width, height: item.height, name: item.name.slice(0, 160) });
      }
      badge.textContent = "Track Content · " + state.items.size + " média(s) sélectionné(s)";
    }
    state.stop = function () {
      document.removeEventListener("click", clicked, true);
      for (const url of state.marks.keys()) restore(url);
      badge.remove();
    };
    state.enable = function () {
      state.active = true;
      document.addEventListener("click", clicked, true);
      badge.textContent = "Track Content · " + state.items.size + " média(s) sélectionné(s)";
    };
    state.pause = function () {
      state.active = false;
      document.removeEventListener("click", clicked, true);
      badge.textContent = "Track Content · " + state.items.size +
        " média(s) prêts à importer · navigation du site disponible";
    };
    state.enable();
    globalThis[key] = state;
  }
  const current = globalThis[key];
  if (current && command === "keep") {
    const retained = new Set(Array.isArray(retainedUrls) ? retainedUrls : []);
    for (const url of Array.from(current.items.keys())) {
      if (!retained.has(url)) { current.items.delete(url); restore(url); }
    }
    current.pause();
    return { active: false, items: Array.from(current.items.values()), page: location.href };
  }
  if (current && current.page !== location.href) {
    current.stop(); delete globalThis[key];
    return { active: false, items: [], page: location.href };
  }
  if (current && command === "start") current.enable();
  if (current && command === "pause") current.pause();
  return { active: !!current && current.active, items: current ? Array.from(current.items.values()) : [],
    page: location.href };
})
