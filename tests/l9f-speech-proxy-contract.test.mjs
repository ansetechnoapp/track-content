import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const read = (file) => readFile(new URL(`../${file}`, import.meta.url), "utf8");

test("le proxy Speech limite les routes, exige une session et protège les mutations par origine", async () => {
  const route = await read("app/api/speech/[...segments]/route.ts");

  assert.match(route, /export const runtime = "edge"/);
  assert.match(route, /requireRequestUser\(\)/);
  assert.match(route, /assertBrowserMutationOrigin\(request\)/);
  assert.match(route, /assertProductionOrigin\(request\)/);
  assert.match(route, /request\.headers\.get\("origin"\) !== new URL\(request\.url\)\.origin/);
  assert.match(route, /request\.method !== "GET" && request\.method !== "HEAD"/);
  assert.match(route, /path === "health" && method === "GET"\) return "\/health"/);
  assert.match(route, /path === "voice-polish\/health"/);
  assert.match(route, /path === "voice-polish" \|\| path === "analyze"/);
  assert.doesNotMatch(route, /tts\/health|path === "tts"|segments\[0\] === "tts"/);
  assert.match(route, /target\.search = new URL\(request\.url\)\.search/);
  assert.match(route, /method: request\.method/);
  assert.match(route, /MAX_SMALL_SPEECH_BODY_BYTES = 2 \* 1024 \* 1024/);
  assert.match(route, /MAX_VOICE_POLISH_BODY_BYTES = 116 \* 1024 \* 1024/);
  assert.match(route, /upstreamPath === "\/api\/speech\/voice-polish"/);
  assert.match(route, /request\.body\.pipeThrough\(new TransformStream/);
  assert.match(route, /bodyTooLarge/);
  assert.doesNotMatch(route, /request\.arrayBuffer\(\)/);
  assert.match(route, /new Response\(response\.body,\s*\{[\s\S]*status: response\.status,[\s\S]*headers: response\.headers/);
  assert.match(route, /"range", "if-range"/);
  assert.match(route, /X-Track-Owner/);
});

test("les composants CapCut Speech et voix utilisent les chemins même origine", async () => {
  const [helper, speech, voice] = await Promise.all([
    read("app/lib/speech-analysis-request.ts"),
    read("app/components/capcut-speech-studio.tsx"),
    read("app/components/voice-polish-panel.tsx"),
  ]);

  assert.match(helper, /fetcher\("\/api\/speech\/analyze"/);
  assert.match(helper, /fetcher\(`\/api\/capcut\/control\/analysis-sessions/);
  assert.match(speech, /SPEECH_API_ROOT = "\/api\/speech"/);
  assert.match(speech, /fetch\(`\$\{SPEECH_API_ROOT\}\/health`/);
  assert.match(voice, /SPEECH_API_ROOT = "\/api\/speech"/);
  assert.match(voice, /\$\{SPEECH_API_ROOT\}\/voice-polish/);
  assert.match(voice, /src=\{result\.subtitleUrl \|\|/);
  assert.doesNotMatch(speech, /http:\/\/127\.0\.0\.1:8789/);
  assert.doesNotMatch(voice, /http:\/\/127\.0\.0\.1:8789/);
  assert.doesNotMatch(helper, /http:\/\/127\.0\.0\.1:8789/);
});

test("l’ancienne route Speech qui garde des appels directs est redirigée vers Tools", async () => {
  const page = await read("app/v2/speech/page.tsx");
  assert.match(page, /redirectLegacy\("tools", searchParams, \{ tool: "speech" \}\)/);
});
