import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";
import test from "node:test";

test("speech remover exports a multi-editor handoff pack", async () => {
  const [component, server, packageJson, readme] = await Promise.all([
    readFile(new URL("../app/components/speech-remover.tsx", import.meta.url), "utf8"),
    readFile(new URL("../tools/speech-removal-server.mjs", import.meta.url), "utf8"),
    readFile(new URL("../package.json", import.meta.url), "utf8"),
    readFile(new URL("../README.md", import.meta.url), "utf8"),
  ]);

  assert.match(component, /Exporter le pack \(\.zip\)/);
  assert.match(component, /speech-export-format/);
  assert.match(component, /exportFormat/);
  assert.match(component, /OTIOZ portable/);
  assert.match(component, /OTIO portable/);
  assert.match(component, /aperçu MP4/);
  assert.match(component, /SRT/);
  assert.match(component, /aperçu non modifiable/);
  assert.match(component, /éditeur choisi/);
  assert.doesNotMatch(component, /api\/speech\/remove/);
  assert.doesNotMatch(component, /Créer la vidéo finale/);
  assert.doesNotMatch(component, /Découpe manuelle/);
  assert.doesNotMatch(component, /Télécharger le MP4/);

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
