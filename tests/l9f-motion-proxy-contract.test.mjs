import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const read = (file) => readFile(new URL(`../${file}`, import.meta.url), "utf8");

test("Motion media proxy authenticates and resolves every media operation to the user's canonical project", async () => {
  const [proxy, uploadRoute, assetRoute, mediaService] = await Promise.all([
    read("app/api/motion/media/proxy.ts"),
    read("app/api/motion/media/route.ts"),
    read("app/api/motion/media/[assetId]/route.ts"),
    read("tools/motion-media-service.mjs"),
  ]);
  assert.match(proxy, /requireRequestUser/);
  assert.match(proxy, /getStudioContentProject\(ownerId, projectId\)/);
  assert.match(proxy, /assertProductionOrigin\(request\)/);
  assert.match(proxy, /request\.headers\.get\("origin"\) !== new URL\(request\.url\)\.origin/);
  assert.match(proxy, /MAX_MEDIA_BODY_BYTES = 16 \* 1024 \* 1024/);
  assert.match(uploadRoute, /proxyMotionMediaUpload/);
  assert.match(assetRoute, /proxyMotionMediaAsset\(request, assetId, "GET"\)/);
  assert.match(assetRoute, /proxyMotionMediaAsset\(request, assetId, "DELETE"\)/);
  assert.match(proxy, /target\.search = url\.search/);
  assert.match(proxy, /method,\s*headers,\s*body: method === "POST" \? request\.body : undefined/);
  assert.match(proxy, /status: response\.status/);
  assert.match(proxy, /headers: response\.headers/);
  assert.match(mediaService, /projectIdHash !== projectHash\(requestedProject\)/);
});

test("Motion browser media calls use the same-origin proxy while HyperFrames keeps its internal local URL", async () => {
  const [workspace, markup, renderRoute] = await Promise.all([
    read("app/components/motion-template-workspace.tsx"),
    read("backend/domain/motion-hyperframes/markup.ts"),
    read("app/api/hyperframes/motion-template/render/route.ts"),
  ]);
  assert.match(workspace, /const MEDIA_BASE_URL = "\/api\/motion\/media"/);
  assert.match(workspace, /fetch\(MEDIA_BASE_URL/);
  assert.match(workspace, /fetch\(`\$\{MEDIA_BASE_URL\}\/\$\{encodeURIComponent\(slot\.mediaId\)\}.*method: "DELETE"/);
  assert.doesNotMatch(workspace, /http:\/\/127\.0\.0\.1:8788\/api\/motion\/media/);
  assert.match(markup, /new URL\(mediaBaseUrl, baseUrl\)/);
  assert.match(renderRoute, /const MEDIA_BASE_URL = (?:localServiceUrl\("video", "\/api\/motion\/media"\)|"http:\/\/127\.0\.0\.1:8788\/api\/motion\/media")/);
});
