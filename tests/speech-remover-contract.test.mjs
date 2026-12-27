import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";
import test from "node:test";

test("speech remover exports a multi-editor handoff pack", async () => {
  const [server, packageJson, readme] = await Promise.all([
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../package.json", import.meta.url), "utf8"),
    readFile(new URL("../README.md", import.meta.url), "utf8"),
  ]);

  assert.match(server, /pathname === "\/api\/speech\/timeline"/);
  assert.doesNotMatch(server, /async function removeSpeech/);
  assert.match(server, /preview\.mp4/);
  assert.match(server, /timeline\.otioz/);
  assert.match(server, /handoff\.zip/);
  assert.match(server, /EXPORT_FORMATS/);
  assert.match(server, /Content-Disposition.*exportArtifacts\.filename/);
  assert.doesNotMatch(server, /pathname === "\/api\/speech\/remove"/);

  assert.doesNotMatch(packageJson, /speech:watch/);
  assert.match(readme, /Le MP4 est un aperçu/);
  assert.match(readme, /espace-editorial/);
  await assert.rejects(access(new URL("../tools/watch-speech-removal.mjs", import.meta.url)));
});
