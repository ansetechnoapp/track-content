import test from "node:test";
import assert from "node:assert/strict";
import {
  CANVAS_RENDER_CONTENT_SECURITY_POLICY,
  canvasRenderClaimsMatch,
  canvasRenderCookieMatches,
  canvasRenderRequestAuthorized,
  canvasRenderSessionCookie,
  compactCdpDiagnosticEvent,
  desktopCanvasRenderMode,
  isOffscreenRendererTargetAddress,
  offscreenRenderAddress,
  resolveCanvasPageMode,
} from "./canvas-desktop-browser.mjs";

test("Canvas renderer defaults to native CEF OSR and retains an explicit Tools compatibility override", () => {
  assert.equal(desktopCanvasRenderMode({}), "cef_osr");
  assert.equal(desktopCanvasRenderMode({ TRACK_CONTENT_CEF_RENDER_MODE: " legacy " }), "tools_iframe");
  assert.equal(desktopCanvasRenderMode({ TRACK_CONTENT_CEF_RENDER_MODE: " CEF_OSR " }), "cef_osr");
  assert.throws(
    () => desktopCanvasRenderMode({ TRACK_CONTENT_CEF_RENDER_MODE: "unknown" }),
    /TRACK_CONTENT_CEF_RENDER_MODE/u,
  );
});

test("Canvas root addresses carry exact identity claims for both actions", () => {
  const identity = {
    token: "a".repeat(48),
    projectId: "project-1",
    runId: "123e4567-e89b-42d3-a456-426614174000",
    renderer: "canvas-webcodecs",
  };
  for (const action of ["render", "export-frame"]) {
    const runIdentity = { ...identity, action };
    const address = offscreenRenderAddress("http://127.0.0.1:32100/", runIdentity);
    const url = new URL(address);
    assert.deepEqual([...url.searchParams.entries()], [
      ["token", identity.token],
      ["projectId", identity.projectId],
      ["runId", identity.runId],
      ["renderer", identity.renderer],
      ["action", action],
      ["renderMode", "cef_osr"],
      ["tcRenderer", "1"],
    ]);
    assert.equal(canvasRenderClaimsMatch(url, runIdentity), true);

    const extraClaim = new URL(address);
    extraClaim.searchParams.set("extra", "unexpected");
    assert.equal(canvasRenderClaimsMatch(extraClaim, runIdentity), false);
    const duplicateClaim = new URL(address);
    duplicateClaim.searchParams.append("token", identity.token);
    assert.equal(canvasRenderClaimsMatch(duplicateClaim, runIdentity), false);
  }
});

test("Canvas renderer run ids use the shared ASCII grammar and 160 character bound", () => {
  const base = {
    token: "e".repeat(48),
    projectId: "project-1",
    renderer: "canvas-webcodecs",
    action: "render",
  };
  assert.doesNotThrow(() => offscreenRenderAddress("http://127.0.0.1:32100/", {
    ...base,
    runId: "x".repeat(160),
  }));
  for (const runId of ["x".repeat(161), "run:with:colon", "run-é", ""]) {
    assert.throws(() => offscreenRenderAddress("http://127.0.0.1:32100/", { ...base, runId }));
  }
});

test("stale OSR targets must match one exact local renderer route shape", () => {
  const identity = {
    token: "c".repeat(48),
    projectId: "project-3",
    runId: "agent-run-123e4567-e89b-42d3-a456-426614174002",
    renderer: "canvas-webcodecs",
    action: "render",
  };
  const validAddress = offscreenRenderAddress("http://127.0.0.1:32102/", identity);
  assert.equal(isOffscreenRendererTargetAddress(validAddress), true);
  assert.equal(isOffscreenRendererTargetAddress(validAddress, identity.runId), true);
  assert.equal(isOffscreenRendererTargetAddress(validAddress, "another-run"), false);
  const validStudioAddress = "http://127.0.0.1:32103/?token=" + "d".repeat(48)
    + "&projectId=project-3&compositionId=123e4567-e89b-42d3-a456-426614174003"
    + "&revision=2&runId=agent-run-123e4567-e89b-42d3-a456-426614174004"
    + "&renderMode=cef_osr&tcRenderer=1";
  assert.equal(isOffscreenRendererTargetAddress(validStudioAddress), true);
  assert.equal(isOffscreenRendererTargetAddress(validStudioAddress.replace("revision=2", "revision=0")), false);
  assert.equal(isOffscreenRendererTargetAddress(validStudioAddress.replace("revision=2", "revision=18446744073709551616")), false);

  const foreignLocalPage = new URL("http://127.0.0.1:32102/admin?tcRenderer=1");
  assert.equal(isOffscreenRendererTargetAddress(foreignLocalPage), false);
  assert.equal(isOffscreenRendererTargetAddress("http://127.0.0.1:32102/?tcRenderer=1"), false);
  assert.equal(isOffscreenRendererTargetAddress(validAddress.replace("127.0.0.1", "localhost")), false);
  assert.equal(isOffscreenRendererTargetAddress(validAddress.replace("http://", "https://")), false);
  assert.equal(isOffscreenRendererTargetAddress(validAddress.replace("action=render", "action=inspect")), false);
  assert.equal(isOffscreenRendererTargetAddress(validAddress.replace("&tcRenderer=1", "&tcRenderer=1&extra=x")), false);
  assert.equal(isOffscreenRendererTargetAddress(validAddress.replace("&tcRenderer=1", "&tcRenderer=1&token=" + identity.token)), false);
  assert.equal(isOffscreenRendererTargetAddress(validAddress.replace(":32102/", "/")), false);
});

test("Canvas subresources and uploads require the identity cookie issued by the authenticated root", () => {
  const identity = {
    token: "b".repeat(48),
    projectId: "project-2",
    runId: "agent-run-123e4567-e89b-42d3-a456-426614174001",
    renderer: "canvas-webcodecs",
    action: "render",
  };
  const root = offscreenRenderAddress("http://127.0.0.1:32101/", identity);
  const cookie = canvasRenderSessionCookie(identity);
  const cookiePair = cookie.split(";", 1)[0];

  assert.equal(canvasRenderRequestAuthorized(root, "", identity), true);
  assert.equal(canvasRenderRequestAuthorized("/composition.js", "", identity), false);
  assert.equal(canvasRenderRequestAuthorized("/upload", cookiePair, identity), true);
  assert.equal(canvasRenderRequestAuthorized("/asset/0", `${cookiePair}; another=value`, identity), true);
  assert.equal(canvasRenderRequestAuthorized("/upload", cookiePair.replace(/b/g, "c"), identity), false);

  const invalidRoot = new URL(root);
  invalidRoot.searchParams.set("action", "export-frame");
  assert.equal(canvasRenderRequestAuthorized(invalidRoot, cookiePair, identity), false);
});

test("Canvas render pages restrict scripts and network connections to the local origin", () => {
  assert.match(CANVAS_RENDER_CONTENT_SECURITY_POLICY, /default-src 'self'/u);
  assert.match(CANVAS_RENDER_CONTENT_SECURITY_POLICY, /script-src 'self'/u);
  assert.match(CANVAS_RENDER_CONTENT_SECURITY_POLICY, /connect-src 'self'/u);
  assert.match(CANVAS_RENDER_CONTENT_SECURITY_POLICY, /object-src 'none'/u);
  assert.doesNotMatch(CANVAS_RENDER_CONTENT_SECURITY_POLICY, /https?:\/\/|\*/u);
});

test("Canvas page routing follows its context mode unless explicitly overridden", () => {
  assert.equal(resolveCanvasPageMode({ renderMode: "cef_osr" }), "cef_osr");
  assert.equal(resolveCanvasPageMode({ renderMode: "tools_iframe" }), "tools_iframe");
  assert.equal(resolveCanvasPageMode({ renderMode: "cef_osr" }, "tools_iframe"), "tools_iframe");
  assert.equal(resolveCanvasPageMode({}), desktopCanvasRenderMode({}));

  const identity = {
    token: "b".repeat(48),
    projectId: "project-1",
    runId: "123e4567-e89b-42d3-a456-426614174000",
    renderer: "canvas-webcodecs",
    action: "render",
  };
  const toolsIframeAddress = new URL("http://127.0.0.1:32100/?token=" + identity.token
    + "&projectId=project-1&runId=123e4567-e89b-42d3-a456-426614174000"
    + "&renderer=canvas-webcodecs&action=render&renderMode=tools_iframe");
  assert.deepEqual([...toolsIframeAddress.searchParams.entries()], [
    ["token", identity.token],
    ["projectId", identity.projectId],
    ["runId", identity.runId],
    ["renderer", identity.renderer],
    ["action", identity.action],
    ["renderMode", "tools_iframe"],
  ]);
  assert.equal(canvasRenderClaimsMatch(toolsIframeAddress, identity, "tools_iframe"), true);
});

test("CDP diagnostics keep only bounded metadata and redact render tokens", () => {
  const event = compactCdpDiagnosticEvent({
    method: "Network.requestWillBeSent",
    params: {
      requestId: "request-1",
      request: {
        url: "http://127.0.0.1:32100/render-upload/0123456789abcdef0123456789abcdef0123456789abcdef/start?token=secret",
        postData: "x".repeat(2_000_000),
      },
    },
  });

  assert.deepEqual(event, {
    method: "Network.requestWillBeSent",
    params: {
      requestId: "request-1",
      request: { url: "http://127.0.0.1:32100/render-upload/[redacted]/start" },
    },
  });
  assert.equal(JSON.stringify(event).includes("secret"), false);
  assert.equal(compactCdpDiagnosticEvent({ method: "Network.dataReceived", params: { dataLength: 2_000_000 } }), null);
});

test("CDP log diagnostics truncate text and remove query credentials", () => {
  const event = compactCdpDiagnosticEvent({
    method: "Log.entryAdded",
    params: { entry: {
      url: "http://127.0.0.1:32100/render?token=secret",
      text: `failure token=secret ${"x".repeat(500)}`,
      level: "error",
      source: { type: "javascript" },
    } },
  });

  assert.equal(event.params.entry.url, "http://127.0.0.1:32100/render");
  assert.equal(event.params.entry.text.length, 300);
  assert.equal(event.params.entry.text.includes("secret"), false);
});
