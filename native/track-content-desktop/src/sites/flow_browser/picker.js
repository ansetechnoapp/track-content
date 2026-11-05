// Executed only after the user activates media controls, outside Google sign-in.
(function (command, pageToken, retainedSelectionIndexes) {
  "use strict";
  const key = "__trackContentMediaPickerV1";
  const old = globalThis[key];
  if (command === "stop" || (old && old.pageToken !== pageToken)) {
    if (old) old.stop();
    delete globalThis[key];
    if (command === "stop") return { active: false, items: [], page: location.href };
  }
  function restore(state, url) {
    const mark = state.marks.get(url);
    if (mark) { mark.node.style.outline = mark.outline; mark.node.style.outlineOffset = mark.offset; }
    state.marks.delete(url);
  }
  if (command === "start" && !globalThis[key]) {
    if (!/^https?:$/.test(location.protocol) || location.hostname === "accounts.google.com") {
      throw new Error("Media selection is unavailable on sign-in pages.");
    }
    const selectionEpoch = (() => {
      try {
        if (typeof crypto?.randomUUID === "function") return crypto.randomUUID();
      } catch {}
      return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
    })();
    const state = { pageToken, page: location.href, selectionEpoch, active: false,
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
      function sourceFor(raw) {
        if (!raw) return null;
        let url;
        try { url = new URL(raw, location.href); } catch { return null; }
        const scheme = url.protocol.slice(0, -1).toLowerCase();
        if ((scheme === "http" || scheme === "https") &&
            url.hostname !== "accounts.google.com") {
          return { url: url.href, scheme };
        }
        if (scheme === "blob" && url.origin === location.origin) {
          return { url: url.href, scheme };
        }
        if (scheme === "data") return { url: url.href, scheme };
        return null;
      }
      const mediaIndex = path.findIndex(node => node.matches("img,video"));
      if (mediaIndex >= 0) {
        const media = path[mediaIndex];
        // An overlay control before the media in the event path is an action,
        // not a click on the media surface.
        if (path.slice(0, mediaIndex).some(interactive)) return null;
        const rect = media.getBoundingClientRect();
        if (rect.width < 64 || rect.height < 64) return null;
        const video = media instanceof HTMLVideoElement;
        const source = sourceFor(media.currentSrc || media.src);
        if (!source) return null;
        return { node: media, ...source,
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
      const source = sourceFor(match[1]);
      if (!source) return null;
      return { node, ...source, kind: "image",
        width: Math.round(rect.width), height: Math.round(rect.height), name: "" };
    }
    function clicked(event) {
      if (location.href !== state.page) { state.stop(); delete globalThis[key]; return; }
      const item = mediaAt(event);
      if (!item) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      if (state.items.has(item.url)) {
        state.items.delete(item.url); restore(state, item.url);
      } else if (state.items.size < 100) {
        state.marks.set(item.url, { node: item.node, outline: item.node.style.outline,
          offset: item.node.style.outlineOffset });
        item.node.style.outline = "4px solid #d8f97d";
        item.node.style.outlineOffset = "-4px";
        const selectionIndex = state.nextSelectionIndex++;
        state.items.set(item.url, { url: item.url, scheme: item.scheme,
          selection_index: selectionIndex,
          selection_id: `${state.selectionEpoch}:${selectionIndex}`, kind: item.kind,
          width: item.width, height: item.height, name: item.name.slice(0, 160) });
      }
      badge.textContent = "Track Content · " + state.items.size + " média(s) sélectionné(s)";
    }
    state.stop = function () {
      document.removeEventListener("click", clicked, true);
      for (const url of state.marks.keys()) restore(state, url);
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
    const retained = new Set(Array.isArray(retainedSelectionIndexes) ? retainedSelectionIndexes : []);
    for (const url of Array.from(current.items.keys())) {
      const item = current.items.get(url);
      if (!retained.has(item.selection_index)) {
        current.items.delete(url);
        restore(current, url);
      }
    }
    current.pause();
    return { active: false, items: publicItems(current), page: location.href };
  }
  if (current && current.page !== location.href) {
    current.stop(); delete globalThis[key];
    return { active: false, items: [], page: location.href };
  }
  if (current && command === "open-transfer") {
    const selectionIndex = Number(retainedSelectionIndexes);
    const item = Array.from(current.items.values())
      .find(candidate => candidate.selection_index === selectionIndex);
    if (!item || !["blob", "data"].includes(item.scheme)) {
      throw new Error("La source temporaire du média n’est plus disponible.");
    }
    return fetch(item.url, { credentials: "include" }).then(async response => {
      if (!response.ok || !response.body) {
        if (response.body) { try { await response.body.cancel(); } catch {} }
        throw new Error("Le média temporaire du site ne peut pas être lu.");
      }
      const reader = response.body.getReader();
      const contentLengthHeader = response.headers.get("content-length");
      const contentLength = contentLengthHeader && /^\d+$/.test(contentLengthHeader)
        ? Number(contentLengthHeader) : null;
      return {
        reader,
        pending: null,
        pendingOffset: 0,
        ended: false,
        contentLength,
        async read(maximum) {
          const limit = Math.max(1, Math.min(Number(maximum) || 262144, 1048576));
          const chunks = [];
          let size = 0;
          while (size < limit) {
            if (this.pending !== null) {
              if (this.pendingOffset < this.pending.length) {
                const count = Math.min(limit - size, this.pending.length - this.pendingOffset);
                chunks.push(this.pending.subarray(this.pendingOffset, this.pendingOffset + count));
                this.pendingOffset += count;
                size += count;
                if (this.pendingOffset >= this.pending.length) {
                  this.pending = null;
                  this.pendingOffset = 0;
                }
                continue;
              }
              this.pending = null;
              this.pendingOffset = 0;
            }
            if (this.ended) break;
            const part = await this.reader.read();
            if (part.done) {
              this.ended = true;
              break;
            }
            this.pending = part.value;
          }
          const bytes = new Uint8Array(size);
          let offset = 0;
          for (const chunk of chunks) {
            bytes.set(chunk, offset);
            offset += chunk.length;
          }
          let binary = "";
          for (let index = 0; index < bytes.length; index += 0x8000) {
            binary += String.fromCharCode(...bytes.subarray(index, index + 0x8000));
          }
          return {
            base64: btoa(binary),
            eof: this.ended && this.pending === null,
            bytes: size,
          };
        },
        async close() {
          try { await this.reader.cancel(); } catch {}
          this.pending = null;
          this.ended = true;
          return true;
        },
      };
    });
  }
  if (current && command === "start") current.enable();
  if (current && command === "pause") current.pause();
  return { active: !!current && current.active, items: current ? publicItems(current) : [],
    page: location.href };

  function publicItems(state) {
    return Array.from(state.items.values()).map(item => ({
      url: item.scheme === "http" || item.scheme === "https" ? item.url : "",
      source_scheme: item.scheme,
      selection_index: item.selection_index,
      selection_id: item.selection_id,
      kind: item.kind,
      width: item.width,
      height: item.height,
      name: item.name,
    }));
  }
})
