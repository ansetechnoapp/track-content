import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { overlayPreviewCodecArgs, selectOverlayPreviewCodec } from "../tools/overlay-preview-encoding.mjs";

test("l’aperçu sélectionne un encodeur FFmpeg réellement disponible", () => {
  const ffmpegStaticEncoders = " V..... libopenh264 OpenH264 Encoder";
  const desktopEncoders = " V....D h264_mf H.264 via Media Foundation";
  assert.equal(selectOverlayPreviewCodec(ffmpegStaticEncoders), "libopenh264");
  assert.equal(selectOverlayPreviewCodec(desktopEncoders), "h264_mf");
  assert.equal(selectOverlayPreviewCodec(" V....D mpeg4 MPEG-4 part 2"), "mpeg4");
  assert.equal(selectOverlayPreviewCodec("no video encoders"), "");
});

test("les options d’encodage sont adaptées au codec sélectionné", () => {
  assert.deepEqual(overlayPreviewCodecArgs("libx264"), ["-c:v", "libx264", "-preset", "veryfast", "-crf", "21", "-pix_fmt", "yuv420p"]);
  assert.deepEqual(overlayPreviewCodecArgs("libopenh264"), ["-c:v", "libopenh264", "-b:v", "8M", "-pix_fmt", "yuv420p"]);
  assert.deepEqual(overlayPreviewCodecArgs("mpeg4"), ["-c:v", "mpeg4", "-q:v", "3", "-pix_fmt", "yuv420p"]);
  assert.throws(() => overlayPreviewCodecArgs("unknown"), /non pris en charge/u);
});

test("le runner overlay utilise le FFmpeg Desktop et son encodeur détecté", async () => {
  const runner = await readFile(new URL("../tools/render-overlay-illustrations.mjs", import.meta.url), "utf8");
  assert.match(runner, /TRACK_CONTENT_DESKTOP_FFMPEG_PATH\s*\|\|\s*process\.env\.FFMPEG_BIN/u);
  assert.match(runner, /inspectPreviewEncoder\(previewFfmpeg\)/u);
  assert.match(runner, /overlayPreviewCodecArgs\(previewEncoder\)/u);
  assert.doesNotMatch(runner, /"-c:v",\s*"libx264"/u);
});
