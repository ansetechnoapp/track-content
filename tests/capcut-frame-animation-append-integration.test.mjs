import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import ffmpegStatic from "ffmpeg-static";

const pause = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

async function waitFor(readState, label) {
  const deadline = Date.now() + 90_000;
  while (Date.now() < deadline) {
    const state = readState();
    if (state?.status === "completed" || state?.status === "ready") return state;
    if (state?.status === "failed") throw new Error(`${label} a échoué : ${state.error}`);
    await pause(100);
  }
  throw new Error(`${label} a dépassé 90 secondes.`);
}

test("frame animation appends transactionally to the exact synthetic CapCut draft", { timeout: 120_000 }, async (t) => {
  const root = await mkdtemp(path.join(os.tmpdir(), "track-content-frame-animation-append-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const previousEnv = Object.fromEntries(["LOCALAPPDATA", "APPDATA", "TRACK_CONTENT_DESKTOP_DATA_DIR", "FFMPEG_BIN"].map((key) => [key, process.env[key]]));
  const local = path.join(root, "AppData", "Local");
  const dataRoot = path.join(local, "TrackContent", "Desktop");
  const projectPath = path.join(local, "CapCut", "User Data", "Projects", "com.lveditor.draft", "draft-synthetic");
  const sourcePath = path.join(root, "source.mp4");
  const timelinePath = path.join(projectPath, "draft_content.json");
  const mirrorPath = path.join(projectPath, "template-2.tmp");
  const infoPath = path.join(projectPath, "draft_info.json");
  const metaPath = path.join(projectPath, "draft_meta_info.json");
  try {
    process.env.LOCALAPPDATA = local;
    process.env.APPDATA = "";
    process.env.TRACK_CONTENT_DESKTOP_DATA_DIR = dataRoot;
    if (ffmpegStatic) process.env.FFMPEG_BIN = ffmpegStatic;
    const { runLocalCommand } = await import(`../tools/local-process.mjs?synthetic=${Date.now()}`);
    const generated = await runLocalCommand(process.env.FFMPEG_BIN || "ffmpeg", [
      "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=red:s=320x180:r=30:d=1",
      "-an", "-c:v", "mpeg4", "-pix_fmt", "yuv420p", "-y", sourcePath,
    ], { timeoutMs: 20_000, resources: { profile: "render", memoryMiB: 256, cpuThreads: 1, locks: ["heavy-render"] } });
    assert.equal(generated.code, 0, generated.stderr || "FFmpeg n’a pas généré la fixture.");
    await mkdir(projectPath, { recursive: true });
    const originalTimeline = {
      id: "draft-synthetic", name: "Projet synthétique", duration: 1_000_000, fps: 30,
      canvas_config: { width: 320, height: 180 },
      materials: { videos: [{ id: "source-material", material_name: "source.mp4", path: sourcePath, duration: 1_000_000, width: 320, height: 180 }] },
      tracks: [{ id: "track-original", type: "video", name: "Piste originale", render_index: 0, segments: [
        { id: "segment-original", material_id: "source-material", source_timerange: { start: 0, duration: 1_000_000 }, target_timerange: { start: 0, duration: 1_000_000 }, visible: true },
      ] }],
    };
    const originalTimelineText = `${JSON.stringify(originalTimeline, null, 2)}\n`;
    await Promise.all([
      writeFile(timelinePath, originalTimelineText),
      writeFile(mirrorPath, originalTimelineText),
      writeFile(infoPath, originalTimelineText),
      writeFile(metaPath, `${JSON.stringify({ draft_id: "draft-synthetic", draft_name: "Projet synthétique", draft_materials: [] }, null, 2)}\n`),
    ]);

    const service = await import(`../tools/capcut-frame-animation-service.mjs?synthetic=${Date.now()}`);
    const report = await service.inspectFrameAnimationProject("draft-synthetic");
    const source = report.media.find((item) => item.occurrenceCount > 0);
    assert.ok(source, "La vidéo synthétique doit être détectée dans la timeline.");
    assert.deepEqual(source.blockers, []);

    const session = await service.createFrameAnimationSession({ draftId: "draft-synthetic", mediaIds: [source.mediaId], mode: "single", captureCount: 30, captureDensity: "manual", duration: 1, template: { layout: "flipbook" } });
    const readySession = await waitFor(() => service.getFrameAnimationSession(session.sessionId), "Capture");
    assert.equal(readySession.captures.length, 30);

    const render = await service.createFrameAnimationRender(session.sessionId, { outputTitle: "Animation synthétique", template: { layout: "flipbook", motion: "none", transition: "cut" } });
    const completedRender = await waitFor(() => service.getFrameAnimationRender(render.renderId), "Rendu");
    assert.equal(completedRender.outputs.length, 1);

    let authorizationChecks = 0;
    const inserted = await service.insertFrameAnimationRender(render.renderId, {
      targetMode: "append-current", projectTitle: "Projet synthétique", outputTitle: "Animation ajoutée",
      dataRoot, appendAuthorization: () => { authorizationChecks += 1; },
    });
    assert.equal(inserted.safeAppend, true);
    assert.equal(inserted.source.draftId, "draft-synthetic");
    assert.equal(inserted.target.draftId, "draft-synthetic");
    assert.equal(inserted.audit.sameDraft, true);
    assert.equal(inserted.audit.existingTracksPreserved, true);
    assert.equal(inserted.audit.appendedTrack, "Animation ajoutée");
    assert.equal(inserted.audit.mirrorsInSync, true);
    assert.equal(authorizationChecks, 2);

    const nextTimeline = JSON.parse(await readFile(timelinePath, "utf8"));
    assert.deepEqual(nextTimeline.tracks[0], originalTimeline.tracks[0]);
    assert.equal(nextTimeline.tracks.length, 2);
    assert.equal(nextTimeline.tracks[1].segments.length, 1);
    const mediaPath = nextTimeline.materials.videos.at(-1).path;
    assert.ok(mediaPath.startsWith(path.join(projectPath, "track-content-frame-animation")));
    assert.ok((await readFile(mediaPath)).length > 0);
    const mirrorHashes = await Promise.all([timelinePath, mirrorPath, infoPath].map(async (file) => (await readFile(file)).toString("hex")));
    assert.equal(new Set(mirrorHashes).size, 1);
    const metadata = JSON.parse(await readFile(metaPath, "utf8"));
    assert.ok(metadata.draft_materials[0].value.some((item) => item.file_Path === mediaPath.replaceAll("\\", "/")));
    assert.equal(authorizationChecks, 2);
  } finally {
    for (const [key, value] of Object.entries(previousEnv)) {
      if (value === undefined) delete process.env[key]; else process.env[key] = value;
    }
  }
});
