const OVERLAY_PREVIEW_CODECS = Object.freeze(["libx264", "libopenh264", "h264_mf", "mpeg4"]);

export function selectOverlayPreviewCodec(encoderOutput) {
  const output = String(encoderOutput || "");
  return OVERLAY_PREVIEW_CODECS.find((codec) => new RegExp(`\\b${codec}\\b`, "u").test(output)) || "";
}

export function overlayPreviewCodecArgs(codec) {
  if (!OVERLAY_PREVIEW_CODECS.includes(codec)) throw new Error(`Encodeur d’aperçu non pris en charge : ${codec}`);
  if (codec === "libx264") return ["-c:v", codec, "-preset", "veryfast", "-crf", "21", "-pix_fmt", "yuv420p"];
  if (codec === "mpeg4") return ["-c:v", codec, "-q:v", "3", "-pix_fmt", "yuv420p"];
  return ["-c:v", codec, "-b:v", "8M", "-pix_fmt", "yuv420p"];
}
