import assert from "node:assert/strict";
import { mkdtemp, mkdir, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { capcutMediaStream, capcutSourceEncodingChecked } from "../tools/capcut-media-source.mjs";
import { listCapcutCaptureSources } from "../tools/capcut-captures-service.mjs";

test("CapCut online-media decoding is signature checked and shared with captures", async () => {
  const directory = await mkdtemp(path.join(os.tmpdir(), "track-capcut-media-source-"));
  const previousLocal = process.env.LOCALAPPDATA;
  const previousRoaming = process.env.APPDATA;
  try {
    const online = path.join(directory, "CapCut", "User Data", "Cache", "onlineMaterial");
    await mkdir(online, { recursive: true });
    const encryptedPath = path.join(online, "stock.mp4");
    const original = Buffer.from([0x00, 0x00, 0x00, 0x18, 0x66, 0x74, 0x79, 0x70, 0x69, 0x73, 0x6f, 0x6d]);
    const encrypted = Buffer.from([...original].map((value) => value ^ 0xd1));
    await writeFile(encryptedPath, encrypted);
    assert.equal(await capcutSourceEncodingChecked(encryptedPath), "capcut-xor-encrypted");
    const decoded = Buffer.concat(await (async () => {
      const chunks = [];
      for await (const chunk of capcutMediaStream(encryptedPath, "capcut-xor-encrypted")) chunks.push(chunk);
      return chunks;
    })());
    assert.deepEqual(decoded, original);

    const ordinaryPath = path.join(online, "ordinary.mp4");
    await writeFile(ordinaryPath, Buffer.from("ordinary"));
    assert.equal(await capcutSourceEncodingChecked(ordinaryPath), "plain");
  } finally {
    if (previousLocal === undefined) delete process.env.LOCALAPPDATA;
    else process.env.LOCALAPPDATA = previousLocal;
    if (previousRoaming === undefined) delete process.env.APPDATA;
    else process.env.APPDATA = previousRoaming;
    await rm(directory, { recursive: true, force: true });
  }
});

test("CapCut captures source inspection enforces exact project title and lists only linked draft videos", async () => {
  const directory = await mkdtemp(path.join(os.tmpdir(), "track-capcut-captures-"));
  const previousLocal = process.env.LOCALAPPDATA;
  const previousRoaming = process.env.APPDATA;
  try {
    process.env.LOCALAPPDATA = directory;
    process.env.APPDATA = path.join(directory, "Roaming");
    const root = path.join(directory, "CapCut", "User Data", "Projects", "com.lveditor.draft");
    const projectDir = path.join(root, "Capture Project");
    const mediaDir = path.join(directory, "CapCutMedia");
    await mkdir(projectDir, { recursive: true });
    await mkdir(mediaDir, { recursive: true });
    const sourcePath = path.join(mediaDir, "source.mp4");
    await writeFile(sourcePath, Buffer.from("capcut-source"));
    await writeFile(path.join(projectDir, "draft_meta_info.json"), JSON.stringify({ draft_id: "draft-captures", draft_name: "Exact Title" }));
    await writeFile(path.join(projectDir, "draft_content.json"), JSON.stringify({
      id: "draft-captures", name: "Exact Title", version: 360000,
      materials: { videos: [{ id: "material-a", path: sourcePath, material_name: "Scene one", duration: 3_000_000, width: 1920, height: 1080 }], audios: [] },
      tracks: [{ id: "track-a", type: "video", segments: [{ id: "segment-a", material_id: "material-a", target_timerange: { start: 0, duration: 3_000_000 }, source_timerange: { start: 0, duration: 3_000_000 } }] }],
    }));

    const report = await listCapcutCaptureSources("draft-captures", "Exact Title");
    assert.equal(report.draftId, "draft-captures");
    assert.equal(report.media.length, 1);
    assert.equal(report.media[0].available, true);
    assert.equal(report.media[0].sourcePath, sourcePath);
    await assert.rejects(() => listCapcutCaptureSources("draft-captures", "Similar Title"), /titre du brouillon CapCut ne correspond pas exactement/u);
  } finally {
    if (previousLocal === undefined) delete process.env.LOCALAPPDATA;
    else process.env.LOCALAPPDATA = previousLocal;
    if (previousRoaming === undefined) delete process.env.APPDATA;
    else process.env.APPDATA = previousRoaming;
    await rm(directory, { recursive: true, force: true });
  }
});
