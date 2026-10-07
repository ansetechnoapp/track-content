import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = (file) => readFile(path.join(root, file), "utf8");

test("les requêtes navigateur CapCut ciblées utilisent le proxy authentifié Next", async () => {
  const paths = [
    "app/store/api.ts",
    "app/components/capcut-control-room.tsx",
    "app/components/capcut-speech-studio.tsx",
    "app/components/voice-polish-panel.tsx",
    "app/components/video-comparison-builder.tsx",
  ];
  const sources = await Promise.all(paths.map(read));

  for (const source of sources) {
    assert.doesNotMatch(source, /http:\/\/127\.0\.0\.1:8789\/api\/capcut/);
  }
  assert.match(sources[0], /baseQuery: fetchBaseQuery\(\{ baseUrl: "\/" \}\)/);
  assert.match(sources[0], /url: "api\/capcut\/control\/projects\/create-empty"/);
  assert.match(sources[1], /const API_ROOT = "\/api\/capcut"/);
  assert.match(sources[2], /const CAPCUT_API_ROOT = "\/api\/capcut"/);
  assert.match(sources[3], /const CAPCUT_API_ROOT = "\/api\/capcut"/);
  assert.match(sources[4], /const CAPCUT_API_ROOT = "\/api\/capcut"/);
});

test("le rendu vidéo navigateur utilise le proxy Next et conserve son envoi multipart", async () => {
  const composer = await read("app/components/video-composer.tsx");
  const route = await read("app/api/video/render/route.ts");

  assert.match(composer, /fetch\("\/api\/video\/render",\s*\{\s*method: "POST",\s*body: formData\s*\}\)/);
  assert.doesNotMatch(composer, /http:\/\/127\.0\.0\.1:8788\/api\/video\/render/);
  assert.match(route, /request\.formData\(\)/);
  assert.match(route, /fetch\(LOCAL_RENDERER_URL,\s*\{\s*method: "POST",\s*body: formData\s*\}\)/);
  assert.match(route, /assertProductionOrigin\(request\)/);
  assert.match(route, /await requireRequestUser\(\)/);
  assert.match(route, /productionFailure\(error/);
  assert.match(route, /new ProductionError\("Le formulaire de rendu vidéo est invalide\.", 400\)/);
  assert.match(route, /new Response\(response\.body,\s*\{\s*status: response\.status,\s*headers: response\.headers\s*\}\)/);
});

test("le proxy CapCut conserve query, méthodes, contenu et identité propriétaire vers le service local", async () => {
  const route = await read("app/api/capcut/[...segments]/route.ts");

  assert.match(route, /target\.search = new URL\(request\.url\)\.search/);
  assert.match(route, /"X-Track-Owner": owner/);
  assert.match(route, /"X-Track-Internal": "tools-v1"/);
  assert.match(route, /request\.method !== "GET" && request\.method !== "HEAD"/);
  assert.match(route, /method: request\.method/);
  assert.match(route, /body,\s*cache: "no-store"/);
  assert.match(route, /new Response\(response\.body,\s*\{\s*status: response\.status,\s*headers: response\.headers\s*\}\)/);
  assert.match(route, /await requireRequestUser\(\)/);
  assert.match(route, /export async function (GET|HEAD|POST|DELETE)/);
});
