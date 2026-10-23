import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const componentPath = new URL("../app/components/content-media-classifier.tsx", import.meta.url);
const shellPath = new URL("../app/components/unified-studio-shell.tsx", import.meta.url);

test("le classeur média attend la persistance locale et conserve un brouillon réessayable après rejet", async () => {
  const component = await readFile(componentPath, "utf8");
  const shell = await readFile(shellPath, "utf8");

  assert.match(component, /onMediaChanged: \(media: ContentMediaRecord\[\]\) => Promise<void>/);
  assert.match(component, /setWorkingMedia\(nextMedia\);\s*setHasUnsavedMedia\(true\)/);
  assert.match(component, /const write = persistQueue\.current\.then\(\(\) => onMediaChanged\(nextMedia\)\)/);
  assert.match(component, /await write;[\s\S]*?Catalogue des médias enregistré sur cet appareil/);
  assert.match(component, /setHasUnsavedMedia\(true\);\s*setError\(failureMessage\(cause, "L'enregistrement local du catalogue a échoué\."\)\)/);
  assert.match(component, /if \(hasUnsavedMedia && !await persist\(visibleMedia\)\) return;[\s\S]*?flushWorkspaceDocument/);
  assert.match(component, /Tes modifications restent affichées dans ce module/);
  assert.match(shell, /onMediaChanged=\{handleProjectMediaChanged\}/);
  assert.match(shell, /async function handleProjectMediaChanged\(nextMedia: ContentMediaRecord\[\]\): Promise<void> \{[\s\S]*?await dispatch\(saveProjectMediaEdits\([\s\S]*?baseMedia: activeProject\.media,[\s\S]*?editedMedia: nextMedia[\s\S]*?\)\.unwrap\(\);/);
});
