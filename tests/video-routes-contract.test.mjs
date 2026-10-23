import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

test("video proxy routes require the authenticated workspace user", async () => {
  const [routes, productionHttp] = await Promise.all([
    Promise.all([
    readFile(new URL("../app/api/video/render/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/video/contact-sheet/route.ts", import.meta.url), "utf8"),
    readFile(new URL("../app/api/video/local-source/route.ts", import.meta.url), "utf8"),
    ]),
    readFile(new URL("../app/server/production-http.ts", import.meta.url), "utf8"),
  ]);
  for (const route of routes) {
    assert.match(route, /requireRequestUser/);
    assert.ok(/status:\s*401/.test(route) || /productionFailure\(error/.test(route), "la route doit renvoyer 401 directement ou déléguer au gestionnaire partagé");
  }
  assert.match(productionHttp, /if \(isUnauthorized\(error\)[\s\S]*?status: 401/);
});

test("local comparison preview is limited to the two registered source keys", async () => {
  const source = await readFile(new URL("../tools/video-render-server.mjs", import.meta.url), "utf8");
  assert.match(source, /\/api\/video\/local-source/);
  assert.match(source, /LOCAL_COMPARISON_SOURCES/);
  assert.match(source, /media\/Download_tiktok/);
  assert.match(source, /x-track-internal/);
});

test("CapCut comparison automation exposes source import and draft creation", async () => {
  const service = await readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8");
  const compiler = await readFile(new URL("../tools/capcut-comparison-service.mjs", import.meta.url), "utf8");
  assert.match(service, /capcutComparisonActionMatch/);
  assert.match(service, /importCapcutComparisonSource/);
  assert.match(service, /findLatestComparisonSource/);
  assert.match(service, /request.method === "GET".*capcutComparisonActionMatch.*source/);
  assert.match(service, /importCapcutComparisonAudio/);
  assert.match(service, /importCapcutComparisonIntroMotion/);
  assert.match(service, /createCapcutComparison/);
  assert.match(compiler, /videoTrackCount: introMotionSegment \? 3 : 2/);
  assert.match(compiler, /canvas_config/);
  assert.match(compiler, /root_meta_info\.json/);
  assert.match(compiler, /launchCapcut/);
  assert.match(compiler, /audioTrackCount/);
  assert.match(service, /console\.error\(`\[speech-remove\]/);
  assert.match(service, /async function logComparisonEvent/);
  assert.match(service, /await logComparisonEvent\(\{ event: "start"/);
  assert.match(service, /status: capcutComparisonErrorStatus\(message\)/);
});

test("local video renderer declares a health endpoint and 1080x1920 output", async () => {
  const source = await readFile(new URL("../tools/video-render-server.mjs", import.meta.url), "utf8");
  assert.match(source, /pathname === "\/health"/);
  assert.match(source, /OUTPUT_WIDTH = 1080/);
  assert.match(source, /OUTPUT_HEIGHT = 1920/);
  assert.match(source, /ETIMEDOUT/);
});
