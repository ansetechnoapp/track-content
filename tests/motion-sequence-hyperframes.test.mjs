import assert from "node:assert/strict";
import test from "node:test";
import { buildMotionSequenceAnimation } from "../backend/domain/motion-sequence-hyperframes/animation.ts";
import { buildMotionSequenceMarkup } from "../backend/domain/motion-sequence-hyperframes/markup.ts";
import { buildMotionSequenceSchedule, motionSequenceDuration } from "../backend/domain/motion-sequence-hyperframes/timing.ts";

const entry = (key, durationSeconds) => ({
  sequence: { key, title: key, family: "Test", description: "Test scene" },
  values: {},
  durationSeconds,
});

function props(overrides = {}) {
  return {
    entries: [entry("intro", 3), entry("house-5s-pro", 5)],
    palette: { background: "#080a12" },
    accent: "#ff385c",
    secondary: "#00d4ff",
    font: "Space Grotesk",
    backgroundMode: "gradient",
    backgroundColor: "#080a12",
    animationMode: "smooth",
    intensity: 72,
    transparent: false,
    houseVideoUrl: "assets/house.mp4",
    audioUrl: "assets/voice.mp3",
    width: 720,
    height: 1280,
    fps: 30,
    stylesheetHref: "vendor/tailwind.css",
    gsapHref: "vendor/gsap.min.js",
    ...overrides,
  };
}

test("empty Motion Sequence props preserve Remotion's deterministic intro fallback", () => {
  const value = props({ entries: [] });
  assert.equal(motionSequenceDuration(value), 3);
  assert.deepEqual(buildMotionSequenceSchedule(value).map(({ sequence, start, duration }) => ({ key: sequence.key, start, duration })), [
    { key: "intro", start: 0, duration: 3 },
  ]);
});

test("video and audio declare their own deterministic HyperFrames timing", () => {
  const markup = buildMotionSequenceMarkup(props());
  assert.match(markup, /<video id="sequence-video" class="clip motion-sequence-video"[^>]*data-start="3" data-duration="5" data-track-index="0"/u);
  assert.match(markup, /<audio id="sequence-audio"[^>]*data-start="0" data-duration="8" data-track-index="2" data-volume="1"/u);
});

test("Motion Sequence animation is seekable and leaves playback and media seeking to HyperFrames", () => {
  const script = buildMotionSequenceAnimation(props());
  assert.match(script, /gsap\.timeline\(\{paused:true\}\)/u);
  assert.match(script, /drawHouseVideoOverlayFrame/u);
  assert.doesNotMatch(script, /\.play\(\)|currentTime\s*=|video\.pause\(|audio\.pause\(/u);
});
