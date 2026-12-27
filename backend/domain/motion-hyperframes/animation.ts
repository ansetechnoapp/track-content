import type { MotionHyperFramesProps } from "./types.ts";
import { buildMotionHyperFramesSchedule, motionHyperFramesDuration } from "./timing.ts";

function safeJson(value: unknown): string {
  return JSON.stringify(value).replace(/</gu, "\\u003c").replace(/\u2028/gu, "\\u2028").replace(/\u2029/gu, "\\u2029");
}

/** Generates deterministic, seekable GSAP code from the shared motion template definitions. */
export function buildMotionTemplateAnimation(props: MotionHyperFramesProps): string {
  const config = safeJson({
    schedule: buildMotionHyperFramesSchedule(props).map(({ start, duration, transitionDuration, motionCycleDuration }) => ({ start, duration, transitionDuration, motionCycleDuration })),
    duration: motionHyperFramesDuration(props),
    fps: Math.max(1, props.fps || 30),
    frameCount: Math.max(1, Math.round(motionHyperFramesDuration(props) * Math.max(1, props.fps || 30))),
    imageMode: props.draft.imageMode,
    motion: props.template.motion,
    transition: props.template.transition,
    effect: props.template.effect,
    automationMode: props.template.automation.mode,
    automationText: props.draft.automationText || props.draft.automationAnchor || props.template.automation.label,
    automationVariant: props.draft.automationVariant,
    accent: /^#[0-9a-f]{6}$/iu.test(props.draft.accent) ? props.draft.accent : props.template.defaultAccent,
    profile: props.template.motionProfile,
  });

  return `
    (() => {
      const config = ${config};
      const clamp = (value, min = 0, max = 1) => Math.min(max, Math.max(min, value));
      const timeline = gsap.timeline({ paused: true });

      function imageMotion(motion, profile, index, progress) {
        const direction = (index % 2 === 0 ? 1 : -1) * .48 + profile.x * .52;
        const alternate = ((index % 3) - 1) * .42 + profile.y * .58;
        const p = Math.min(1, progress * profile.tempo);
        const energy = profile.intensity;
        const sway = Math.sin((progress + profile.phase) * Math.PI) * energy;
        const originX = direction > .18 ? "left" : direction < -.18 ? "right" : "center";
        const originY = alternate > .18 ? "top" : alternate < -.18 ? "bottom" : "center";
        switch (motion) {
          case "detail-drift": return { transform: \`scale(\${1.09 + p * (.027 + energy * .018)}) translate3d(\${direction * p * 3.4 * energy}%, \${alternate * p * 2.6 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "mosaic-assemble": return { transform: \`scale(\${.95 + p * (.075 + energy * .035)}) translate3d(\${direction * (1 - p) * 4.8 * energy}%, \${alternate * (1 - p) * 3.3 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "split-swipe": return { transform: \`scale(\${1.04 + p * (.012 + energy * .012)}) translate3d(\${direction * (1 - p) * 5.3 * energy}%, \${alternate * sway * .55}%, 0)\`, transformOrigin: \`\${originX} center\` };
          case "film-roll": return { transform: \`scale(\${1.068 + p * (.014 + energy * .012)}) translate3d(\${direction * p * 1.5 * energy}%, \${alternate * (-7 + p * 15) * energy}%, 0) rotate(\${direction * (.38 + energy * .26)}deg)\`, transformOrigin: "center" };
          case "focus-orbit": return { transform: \`scale(\${1.125 - p * (.022 + energy * .016)}) translate3d(\${Math.cos((p + profile.phase) * Math.PI) * direction * 2.8 * energy}%, \${Math.sin((p + profile.phase) * Math.PI) * alternate * 2 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "timeline-sweep": return { transform: \`scale(\${1.045 + p * (.016 + energy * .013)}) translate3d(\${(-1 + p * 2) * direction * 2.4 * energy}%, \${alternate * (.5 + sway * .3)}%, 0)\`, transformOrigin: \`\${originX} center\` };
          case "stat-punch": return { transform: \`scale(\${1.02 + Math.sin((p + profile.phase) * Math.PI) * (.035 + energy * .026)}) translate3d(\${direction * sway * .36}%, \${alternate * p * 1.05 * energy}%, 0)\`, transformOrigin: "center" };
          case "curtain-reveal": return { transform: \`scale(\${1.15 - p * (.038 + energy * .024)}) translate3d(\${direction * (1 - p) * 2.7 * energy}%, \${alternate * sway * .45}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "chapter-cascade": return { transform: \`scale(\${1.015 + p * (.032 + energy * .018)}) translate3d(\${direction * p * 1.05 * energy}%, \${alternate * (-3.5 + p * 7) * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "occlusion-track": return { transform: \`scale(\${1.04 + p * .04}) translate3d(\${direction * p * 4.2 * energy}%, \${alternate * p * 1.8 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "material-flow": return { transform: \`scale(\${1.02 + Math.sin(p * Math.PI) * .07}) translate3d(\${direction * p * 2.8 * energy}%, \${alternate * p * 2.4 * energy}%, 0) rotate(\${Math.sin((p + profile.phase) * Math.PI) * 1.1}deg)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "echo-trail": return { transform: \`scale(\${1.035 + p * .025}) translate3d(\${direction * p * 3.8 * energy}%, \${alternate * p * 3.2 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "autopsy-peel": return { transform: \`scale(\${1.08 - p * .035}) translate3d(\${direction * (1 - p) * 2.2 * energy}%, \${alternate * (1 - p) * 2.2 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "trajectory-draw": return { transform: \`scale(\${1.03 + p * .02}) translate3d(\${direction * p * 3.4 * energy}%, \${alternate * p * 1.2 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "mirror-drift": return { transform: \`scale(\${1.045 + p * .02}) translate3d(\${direction * p * 2.3 * energy}%, \${alternate * Math.sin(p * Math.PI) * 3 * energy}%, 0) scaleX(\${1 + Math.sin((p + profile.phase) * Math.PI) * .018})\`, transformOrigin: \`\${originX} \${originY}\` };
          case "causal-rewind": return { transform: \`scale(\${1.04 + p * .04}) translate3d(\${direction * (p < .5 ? p : 1 - p) * 3.2 * energy}%, \${alternate * p * 1.3 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "surface-scan": return { transform: \`scale(\${1.035 + p * .03}) translate3d(\${direction * p * 1.7 * energy}%, \${alternate * p * 2.8 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "radial-orbit": return { transform: \`scale(\${.99 + p * .07}) translate3d(\${Math.cos((p + profile.phase) * Math.PI * 2) * direction * 2.2 * energy}%, \${Math.sin((p + profile.phase) * Math.PI * 2) * alternate * 2.2 * energy}%, 0) rotate(\${Math.sin((p + profile.phase) * Math.PI * 2) * 1.4}deg)\`, transformOrigin: "center" };
          case "gravity-pivot": return { transform: \`scale(\${1.03 + p * .025}) translate3d(\${direction * p * 1.4 * energy}%, \${alternate * p * 1.4 * energy}%, 0) rotate(\${(p - .5) * 3.5 * energy}deg)\`, transformOrigin: "center" };
          case "witness-lock": return { transform: \`scale(\${1.025 + p * .02}) translate3d(\${direction * p * .8 * energy}%, \${alternate * p * .8 * energy}%, 0)\`, transformOrigin: "center" };
          case "seam-stitch": return { transform: \`scale(\${1.04 + p * .035}) translate3d(\${direction * p * 2.5 * energy}%, \${alternate * p * 2 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
          case "cinematic-push":
          default: return { transform: \`scale(\${1.03 + p * (.043 + energy * .022)}) translate3d(\${direction * p * 1.95 * energy}%, \${alternate * p * 1.3 * energy}%, 0)\`, transformOrigin: \`\${originX} \${originY}\` };
        }
      }

      function transitionStyle(transition, profile, progress, layer) {
        const current = layer === "current";
        const entering = current ? progress : 1 - progress;
        const horizontal = profile.x || (profile.id.length % 2 ? 1 : -1);
        const vertical = profile.y || (profile.id.length % 2 ? 1 : -1);
        const energy = profile.intensity;
        switch (transition) {
          case "vertical-wipe": return current ? { transform: \`translateY(\${vertical * (1 - progress) * 100}%)\` } : { transform: \`translateY(\${vertical * -progress * (11 + energy * 4)}%)\`, opacity: entering };
          case "grid-pop": return current ? { opacity: progress, transform: \`scale(\${.79 + progress * (.13 + energy * .08)})\` } : { opacity: entering, transform: \`scale(\${1 + progress * (.045 + energy * .04)})\` };
          case "side-swipe": return current ? { transform: \`translateX(\${horizontal * (1 - progress) * 100}%)\` } : { transform: \`translateX(\${horizontal * -progress * (20 + energy * 8)}%)\`, opacity: entering };
          case "frame-flash": return { opacity: current ? progress : entering };
          case "focus-iris": return current ? { clipPath: \`circle(\${15 + progress * 125}% at \${50 + horizontal * 16}% \${48 + vertical * 14}%)\` } : { opacity: entering };
          case "progress-wipe": return current ? { clipPath: \`inset(0 \${horizontal > 0 ? Math.max(0, (1 - progress) * 100) : 0}% 0 \${horizontal < 0 ? Math.max(0, (1 - progress) * 100) : 0}%)\` } : { opacity: entering };
          case "number-punch": return current ? { opacity: progress, transform: \`scale(\${1.15 + energy * .05 - progress * (.14 + energy * .04)})\` } : { opacity: entering, transform: \`scale(\${1 - progress * (.045 + energy * .04)})\` };
          case "curtain-open": return current ? { clipPath: \`polygon(\${50 - progress * 50}% 0, \${50 + progress * 50}% 0, \${50 + progress * 50}% 100%, \${50 - progress * 50}% 100%)\` } : { opacity: entering };
          case "chapter-fade": return current ? { opacity: progress, transform: \`translateY(\${vertical * (1 - progress) * (5 + energy * 3)}%)\` } : { opacity: entering, transform: \`translateY(\${vertical * -progress * (2 + energy * 2)}%)\` };
          case "occlusion-cover": return current ? { clipPath: \`inset(\${vertical > 0 ? 0 : (1 - progress) * 100}% \${horizontal < 0 ? 0 : (1 - progress) * 100}% \${vertical < 0 ? 0 : (1 - progress) * 100}% \${horizontal > 0 ? 0 : (1 - progress) * 100}%)\` } : { opacity: entering, transform: \`scale(\${1 + progress * .035})\` };
          case "material-bloom": return current ? { opacity: progress, transform: \`scale(\${.72 + progress * .28}) rotate(\${(1 - progress) * horizontal * 2.5}deg)\` } : { opacity: entering, transform: \`scale(\${1 + progress * .06})\` };
          case "echo-offset": return current ? { opacity: progress, transform: \`translate3d(\${horizontal * (1 - progress) * 8}%, \${vertical * (1 - progress) * 5}%, 0)\` } : { opacity: entering, transform: \`translate3d(\${horizontal * progress * -3}%, \${vertical * progress * -2}%, 0)\` };
          case "layer-peel": return current ? { clipPath: \`inset(\${(1 - progress) * 100}% 0 0 0)\`, transform: \`translateY(\${vertical * (1 - progress) * 3}%)\` } : { opacity: entering };
          case "path-draw": return current ? { opacity: progress, clipPath: \`inset(0 \${horizontal > 0 ? (1 - progress) * 100 : 0}% 0 \${horizontal < 0 ? (1 - progress) * 100 : 0}%)\` } : { opacity: entering };
          case "mirror-snap": return current ? { opacity: progress, transform: \`scaleX(\${horizontal > 0 ? progress : 1})\` } : { opacity: entering, transform: \`scaleX(\${horizontal > 0 ? 1 : progress})\` };
          case "causal-rewind": return current ? { opacity: progress, transform: \`scale(\${1.08 - progress * .08}) rotate(\${(1 - progress) * horizontal * 1.8}deg)\` } : { opacity: entering, transform: \`scale(\${1 - progress * .04})\` };
          case "surface-wipe": return current ? { clipPath: \`inset(\${vertical > 0 ? 0 : (1 - progress) * 100}% 0 \${vertical < 0 ? 0 : (1 - progress) * 100}% 0)\` } : { opacity: entering };
          case "radial-collapse": return current ? { opacity: progress, clipPath: \`circle(\${progress * 75 + 10}% at 50% 50%)\`, transform: \`rotate(\${(1 - progress) * horizontal * 4}deg)\` } : { opacity: entering };
          case "gravity-turn": return current ? { opacity: progress, transform: \`rotate(\${(1 - progress) * horizontal * 8}deg) translateY(\${vertical * (1 - progress) * 4}%)\` } : { opacity: entering };
          case "witness-swap": return current ? { opacity: progress, transform: \`translateX(\${horizontal * (1 - progress) * 9}%)\` } : { opacity: entering, transform: \`translateX(\${horizontal * progress * -4}%)\` };
          case "seam-join": return current ? { opacity: progress, clipPath: \`inset(0 \${horizontal > 0 ? (1 - progress) * 100 : 0}% 0 \${horizontal < 0 ? (1 - progress) * 100 : 0}%)\` } : { opacity: entering };
          case "soft-dissolve":
          default: return { opacity: current ? progress : entering };
        }
      }

      function applyTransition(element, style) {
        if (!element) return;
        element.style.opacity = style.opacity == null ? "1" : String(style.opacity);
        element.style.transform = style.transform || "none";
        element.style.clipPath = style.clipPath || "none";
      }

      function imageFilter(effect) {
        switch (effect) {
          case "product-clean": return "saturate(1.04) contrast(1.04) brightness(1.05)";
          case "local-warm": return "saturate(1.16) sepia(.08) contrast(1.05)";
          case "tutorial-blueprint": return "saturate(.88) contrast(1.12)";
          case "transformation-flash": return "saturate(1.26) contrast(1.18)";
          case "data-grid": return "saturate(.8) contrast(1.17)";
          case "testimonial-glow": return "saturate(1.08) brightness(1.06)";
          case "travel-film": return "saturate(.94) contrast(1.14) sepia(.08)";
          case "estate-editorial": return "saturate(.88) brightness(1.13) contrast(1.02)";
          case "recipe-macro": return "saturate(1.24) contrast(1.08) brightness(1.04)";
          case "fitness-pulse": return "saturate(1.2) contrast(1.2)";
          case "launch-neon": return "saturate(1.35) contrast(1.22)";
          case "story-contrast":
          default: return "contrast(1.13) saturate(1.06)";
        }
      }

      function updateAutomationOverlay(overlay, progress, frame) {
        if (!overlay) return;
        const mode = overlay.dataset.automationMode;
        const profile = config.profile;
        const accent = config.accent;
        const pulse = .78 + Math.sin(frame / 10 + profile.phase * Math.PI) * .18;
        const badge = overlay.querySelector(".motion-automation-badge");
        if (badge) badge.style.opacity = "1";
        if (mode === "occlusion-portal") {
          const panel = overlay.querySelector(".motion-auto-occlusion");
          const orb = overlay.querySelector(".motion-auto-orb");
          if (panel) panel.style.left = (progress * 100 - 42) + "%";
          if (orb) { orb.style.left = (progress * 100 - 6) + "%"; orb.style.opacity = String(pulse); }
        } else if (mode === "material-reveal") {
          overlay.querySelectorAll(".motion-auto-material").forEach((shape) => {
            const index = Number(shape.dataset.autoIndex) || 0;
            shape.style.left = (32 + index * 16 + Math.sin(frame / 15 + index) * 3) + "%";
            shape.style.top = (47 + Math.cos(frame / 19 + index) * 10) + "%";
            shape.style.width = (180 + index * 54) + "px";
            shape.style.height = (180 + index * 34) + "px";
            shape.style.background = accent + (index === 0 ? "77" : index === 1 ? "44" : "26");
            shape.style.transform = \`translate(-50%,-50%) rotate(\${frame * (index + 1) * .35}deg) scale(\${.7 + progress * .4})\`;
          });
        } else if (mode === "temporal-echo") {
          overlay.querySelectorAll(".motion-auto-echo").forEach((shape) => {
            const index = Number(shape.dataset.autoIndex) || 0;
            shape.style.inset = \`\${22 + index * 5}% \${18 + index * 4}% \${24 + index * 3}% \${20 + index * 3}%\`;
            shape.style.borderWidth = (index === 0 ? 5 : 3) + "px";
            shape.style.borderColor = accent + (index === 0 ? "aa" : "55");
            shape.style.opacity = String((1 - index * .22) * pulse);
            shape.style.transform = \`translate3d(\${(index + 1) * profile.x * 3}%,\${(index + 1) * profile.y * 2}%,0) rotate(\${(index - 1) * 1.2}deg)\`;
          });
        } else if (mode === "visual-autopsy") {
          const frameBox = overlay.querySelector(".motion-auto-autopsy");
          if (frameBox) frameBox.style.opacity = String(pulse);
          overlay.querySelectorAll(".motion-auto-box").forEach((box) => {
            const index = Number(box.dataset.autoIndex) || 0;
            box.style.left = (22 + index * 20) + "%";
            box.style.top = (35 + (index % 2) * 18) + "%";
            box.style.width = (15 + index * 4) + "%";
            box.style.height = (10 + index * 3) + "%";
            box.style.transform = \`translate(\${(1 - progress) * profile.x * (index + 1) * 6}%,\${(1 - progress) * profile.y * (index + 1) * 5}%)\`;
          });
        } else if (mode === "trajectory-map") {
          const line = overlay.querySelector(".motion-auto-trajectory");
          if (line) line.style.transform = \`rotate(\${-30 + profile.x * 8}deg) scaleX(\${.25 + progress * .85})\`;
          overlay.querySelectorAll(".motion-auto-node").forEach((node) => {
            const index = Number(node.dataset.autoIndex) || 0;
            node.style.left = (20 + index * 25) + "%";
            node.style.top = (67 - index * 15) + "%";
            node.style.width = (20 + index * 8) + "px";
            node.style.height = (20 + index * 8) + "px";
            node.style.opacity = String(progress >= index / 3 ? 1 : .25);
          });
        } else if (mode === "mirror-future") {
          const box = overlay.querySelector(".motion-auto-mirror-box");
          if (box) { box.style.opacity = String(pulse); box.style.transform = \`scaleX(\${1 + Math.sin(frame / 18) * .08}) skewX(\${profile.x * 4}deg)\`; }
          const label = overlay.querySelector(".motion-auto-mirror-label");
          if (label) label.textContent = "REFLET +" + Math.round(progress * 3) + "s";
        } else if (mode === "causal-loop") {
          const loop = overlay.querySelector(".motion-auto-loop");
          if (loop) loop.style.transform = \`rotate(\${progress * 310}deg)\`;
        } else if (mode === "surface-scan") {
          const line = overlay.querySelector(".motion-auto-scanline");
          if (line) line.style.top = (18 + progress * 64) + "%";
        } else if (mode === "radial-recompose") {
          overlay.querySelectorAll(".motion-auto-ray").forEach((ray) => {
            const index = Number(ray.dataset.autoIndex) || 0;
            ray.style.width = (18 + config.automationVariant * 2) + "%";
            ray.style.background = accent + (index % 2 ? "88" : "55");
            ray.style.transform = \`rotate(\${index * 45 + progress * 80}deg) translateX(\${34 + Math.sin(progress * Math.PI) * 20}%)\`;
            ray.style.opacity = ".85";
          });
        } else if (mode === "gravity-shift") {
          const axis = overlay.querySelector(".motion-auto-axis");
          if (axis) axis.style.transform = \`rotate(\${profile.x * 18 + progress * 90}deg)\`;
          overlay.querySelectorAll(".motion-auto-particle").forEach((particle) => {
            const index = Number(particle.dataset.autoIndex) || 0;
            particle.style.left = (27 + index * 15) + "%";
            particle.style.top = (24 + ((frame / 8 + index * 19) % 52)) + "%";
            particle.style.width = (16 + index * 5) + "px";
            particle.style.height = (16 + index * 5) + "px";
            particle.style.opacity = String(.42 + index * .12);
          });
        } else if (mode === "object-witness") {
          const witness = overlay.querySelector(".motion-auto-witness");
          if (witness) witness.style.transform = \`scale(\${.92 + Math.sin(frame / 12) * .06})\`;
        } else if (mode === "seam-stitch") {
          const seam = overlay.querySelector(".motion-auto-seam");
          const cursor = overlay.querySelector(".motion-auto-seam-cursor");
          if (seam) seam.style.transform = \`rotate(\${-24 + profile.y * 10}deg) scaleX(\${.25 + progress * .9})\`;
          if (cursor) cursor.style.left = (progress * 100) + "%";
        }
      }

      const updateImages = (layer, motionProgress) => {
        layer?.querySelectorAll("[data-motion-target='image']").forEach((image) => {
          const index = Number(image.dataset.motionIndex) || 0;
          const style = imageMotion(config.motion, config.profile, index, motionProgress);
          image.style.transform = style.transform;
          image.style.transformOrigin = style.transformOrigin;
        });
      };

      config.schedule.forEach((scene, index) => {
        const root = document.querySelector('[data-scene-index="' + index + '"]');
        if (!root) return;
        const current = root.querySelector(".motion-scene-current");
        const previous = root.querySelector(".motion-scene-previous");
        const fade = Math.max(1 / config.fps, scene.transitionDuration || .22);
        [current, previous].forEach((layer) => { if (layer) layer.style.filter = imageFilter(config.effect); });

        const motionState = { progress: 0 };
        timeline.fromTo(motionState, { progress: 0 }, {
          progress: 1,
          duration: scene.duration,
          ease: "none",
          immediateRender: false,
          onUpdate: () => {
            const cycleDuration = Math.max(1 / config.fps, scene.motionCycleDuration);
            const elapsed = motionState.progress * scene.duration;
            const motionProgress = config.imageMode === "provided-images"
              ? motionState.progress
              : (elapsed % cycleDuration) / cycleDuration;
            updateImages(current, motionProgress);
            if (previous) updateImages(previous, motionProgress);
            const card = current?.querySelector(".motion-audio-copy");
            if (card) {
              const entry = Math.min(1, motionProgress * 1.7);
              const cardIndex = index % 5;
              card.style.opacity = String(entry);
              card.style.transformOrigin = "center";
              card.style.transform = cardIndex === 1
                ? \`scale(\${.82 + entry * .18})\`
                : cardIndex === 2 ? \`translate3d(\${-72 * (1 - entry)}px,0,0)\`
                  : cardIndex === 3 ? \`translate3d(\${72 * (1 - entry)}px,0,0) rotate(\${-3 * (1 - entry)}deg)\`
                    : cardIndex === 4 ? \`translate3d(0,\${-26 * (1 - entry)}px,0) scale(\${.94 + entry * .06})\`
                      : \`translate3d(0,\${34 * (1 - entry)}px,0)\`;
            }
            current?.querySelectorAll(".motion-waveform i").forEach((bar) => {
              const barIndex = Number(bar.dataset.waveIndex) || 0;
              const slotIndex = Number(bar.dataset.waveSlot) || 0;
              bar.style.height = (14 + ((barIndex * 13 + slotIndex * 9) % 27) * (.75 + motionProgress * .25)) + "px";
            });
          },
        }, scene.start);

        if (index > 0 && current && previous) {
          const transitionState = { progress: 0 };
          const flash = root.querySelector(".motion-frame-flash");
          timeline.fromTo(transitionState, { progress: 0 }, {
            progress: 1,
            duration: fade,
            ease: "none",
            immediateRender: false,
            onUpdate: () => {
              applyTransition(current, transitionStyle(config.transition, config.profile, transitionState.progress, "current"));
              applyTransition(previous, transitionStyle(config.transition, config.profile, transitionState.progress, "previous"));
              if (flash) flash.style.opacity = config.transition === "frame-flash" ? String((1 - transitionState.progress) * .58) : "0";
            },
          }, scene.start);
        }

      });

      const globalState = { progress: 0 };
      timeline.fromTo(globalState, { progress: 0 }, {
        progress: 1,
        duration: config.duration,
        ease: "none",
        immediateRender: false,
        onUpdate: () => {
          const durationInFrames = Math.max(1, Math.round(config.duration * config.fps));
          const maxFrame = Math.max(1, durationInFrames - 1);
          const frame = Math.min(maxFrame, globalState.progress * durationInFrames);
          const progress = clamp(frame / maxFrame);
          const fadeIn = Math.min(12, config.duration * config.fps / 3) / config.fps;
          const fadeOut = Math.max(1, durationInFrames - 12) / config.fps;
          const time = frame / config.fps;
          const fade = Math.min(clamp(time / Math.max(.001, fadeIn)), clamp((config.duration - time) / Math.max(.001, config.duration - fadeOut)));
          let currentIndex = config.schedule.findIndex((scene) => time >= scene.start && time < scene.start + scene.duration);
          if (currentIndex < 0) currentIndex = config.schedule.length - 1;
          const currentRoot = document.querySelector('[data-scene-index="' + currentIndex + '"]');
          const vignette = currentRoot?.querySelector(".motion-global-vignette");
          const percent = currentRoot?.querySelector(".motion-global-percent");
          if (vignette) vignette.style.opacity = String(fade);
          if (percent) percent.textContent = Math.round(progress * 100) + "%";
          const automation = currentRoot?.querySelector(".motion-automation-overlay");
          updateAutomationOverlay(automation, progress, frame);
          if (config.effect === "transformation-flash" || config.effect === "fitness-pulse") {
            const pulse = .3 + Math.sin(frame / (8 / config.profile.tempo) + config.profile.phase * Math.PI) * (.055 + config.profile.intensity * .025);
            const overlay = currentRoot?.querySelector(".motion-effect-overlay");
            if (overlay) overlay.style.opacity = String(pulse);
            const circle = overlay?.querySelector(".motion-fitness-ring");
            if (circle) circle.style.transform = \`scale(\${.7 + (Math.sin(frame / 8) + 1) * .12})\`;
          }
        },
      }, 0);

      window.__timelines = window.__timelines || {};
      window.__timelines["motion-template"] = timeline;
      window.addEventListener("message", (event) => {
        if (event.source !== window.parent || event.data?.type !== "motion-hyperframes-seek") return;
        timeline.pause().time(clamp(Number(event.data.seconds) || 0, 0, config.duration), false);
      });
      timeline.seek(0);
    })();
  `;
}
