/**
 * Quiz animé, texte mot à mot, motifs procéduraux et séquenceur d’images.
 * Chaque fonction rend l’état exact d’un instant : aucun minuteur, aucune transition CSS.
 */
import type { ExtendedComposition } from '../studio/studioTypes';
import type { QuizClip, TextClip } from '../types';
import { evaluateCubicBezierProgress } from './stageEval';
import { escapeXmlAttr } from './vectorRig';
import type { AssetUrl } from './imageSequencer';

export { imageSequencerMarkup, sequencerSlotAt, type AssetUrl } from './imageSequencer';
export { isMotionPattern, motionAnimatedText, motionPatternMarkup, MOTION_PATTERNS } from './motionPatterns';

const clamp = (value: number, min = 0, max = 1) => Math.min(max, Math.max(min, value));
const easeOut = (value: number, start: number, end: number) => 1 - (1 - clamp((value - start) / Math.max(0.001, end - start))) ** 3;

/** Durée au-delà de laquelle le quiz prend son rythme long. */
const EXTENDED_FROM_SECONDS = 8;

export function quizVideoTiming(durationSeconds: number, fps: number) {
  const rate = Math.max(1, Number(fps) || 30);
  const exactFrames = Math.max(0, durationSeconds) * rate;
  const duration = Math.max(1, Math.round(exactFrames)) / rate;
  const extended = duration >= EXTENDED_FROM_SECONDS;
  const revealStart = extended ? Math.max(5.8, duration - 3.2) : Math.max(3.45, duration - 1.55);
  const revealEnd = Math.min(duration - 0.65, revealStart + 0.85);
  const explanationStart = Math.min(revealEnd - 0.15, revealStart + 0.58);
  const ctaStart = extended
    ? Math.max(explanationStart + 0.75, duration - 1.15)
    : Math.max(explanationStart + 0.3, duration - 0.55);
  return {
    fps: rate,
    duration,
    frameCount: Math.max(1, Math.ceil(exactFrames)),
    optionsEnd: extended ? 2.25 : 2.1,
    revealStart,
    revealEnd,
    explanationStart,
    explanationEnd: Math.min(duration - 0.3, explanationStart + 0.7),
    ctaStart,
    ctaEnd: Math.max(ctaStart + 0.2, duration - 0.15),
  };
}

/** Ressort amorti de la réponse, borné à 1,08. */
export function quizSpring(frame: number, delaySeconds: number, fps: number): number {
  const seconds = Math.max(0, frame - Math.round(fps * delaySeconds)) / fps;
  const stiffness = 145;
  const mass = 0.8;
  const omega = Math.sqrt(stiffness / mass);
  const zeta = 15 / (2 * Math.sqrt(stiffness * mass));
  const damped = omega * Math.sqrt(Math.max(0.001, 1 - zeta * zeta));
  const swing = Math.cos(damped * seconds) + ((zeta * omega) / damped) * Math.sin(damped * seconds);
  return clamp(1 - Math.exp(-zeta * omega * seconds) * swing, 0, 1.08);
}

export const QUIZ_CSS = `.qvh{font-family:Arial,Helvetica,sans-serif;color:#f7fbff;box-sizing:border-box}.qvh *{box-sizing:border-box}
.qvh-grid{position:absolute;inset:0;opacity:.12;background-image:linear-gradient(var(--qa) 1px,transparent 1px),linear-gradient(90deg,var(--qa) 1px,transparent 1px);background-size:72px 72px}
.qvh-in{position:absolute;inset:3.6% 7% 3.2%}.qvh-head{position:absolute;left:0;right:0;top:0;display:flex;align-items:center;justify-content:space-between}
.qvh-brand{display:flex;align-items:center;gap:12px;color:var(--qa);font-size:21px;font-weight:900;letter-spacing:2.2px}.qvh-brand i{width:14px;height:14px;border-radius:50%;background:var(--qa)}
.qvh-count{border:1px solid #f7fbff33;border-radius:999px;padding:8px 16px;color:#9ab0c4;font-size:17px;font-weight:800}
.qvh-q{position:absolute;left:0;right:0;top:5.3%}.qvh-sub{color:var(--qa);font-size:18px;font-weight:900;letter-spacing:1.8px}.qvh-title{margin-top:14px;font-size:61px;font-weight:900;line-height:1.03;letter-spacing:-2.2px}
.qvh-clue{position:absolute;left:5.8%;top:20.3%;width:88.4%;height:22.4%;overflow:hidden;border:2px solid var(--qa);border-radius:34px;background:#f7f7f2;box-shadow:0 26px 70px #0005}
.qvh-star{position:absolute;left:50%;top:50%;width:13.2%;aspect-ratio:1;transform:translate(-50%,-50%);clip-path:polygon(50% 0%,61% 35%,98% 35%,68% 56%,79% 92%,50% 70%,21% 92%,32% 56%,2% 35%,39% 35%)}
.qvh-sheen{position:absolute;inset:0;background:linear-gradient(120deg,#ffffff3d,transparent 38%,#0002)}.qvh-tag{position:absolute;left:24px;top:22px;border-radius:999px;background:#08111fcc;padding:10px 15px;font-size:17px;font-weight:900;letter-spacing:1.5px}
.qvh-ring{position:absolute;inset:0;border:6px solid #48d597;border-radius:34px;box-shadow:inset 0 0 34px #48d59766}.qvh-hint{position:absolute;top:44.2%;width:100%;text-align:center;color:#9ab0c4;font-size:21px;font-weight:700}
.qvh-opts{position:absolute;left:0;right:0;top:48.4%;display:grid;gap:14px}.qvh-opt{height:108px;display:flex;align-items:center;gap:20px;border:2px solid;border-radius:24px;padding:0 24px;box-shadow:0 10px 24px #0002}
.qvh-l{width:58px;height:58px;flex:0 0 58px;border-radius:16px;display:grid;place-items:center;font-size:29px;font-weight:900}.qvh-t{flex:1;font-size:31px;font-weight:800;letter-spacing:-.4px}.qvh-c{width:42px;text-align:right;font-size:34px;font-weight:900;color:#48d597}
.qvh-timer{position:absolute;left:0;right:0;top:71.4%;display:flex;align-items:center;gap:18px;color:var(--qa);font-size:22px;font-weight:700}.qvh-meter{height:12px;flex:1;overflow:hidden;border-radius:999px;background:#ffffff1a}.qvh-meter i{display:block;height:100%;border-radius:inherit;background:linear-gradient(90deg,var(--qa),var(--qs))}
.qvh-foot{position:absolute;left:0;right:0;top:80.2%}.qvh-wait,.qvh-ans{border:2px solid #f7fbff20;border-radius:26px;padding:22px 26px;background:#101d2fcc}.qvh-wait{display:flex;align-items:center;justify-content:space-between;color:#9ab0c4;font-size:22px;font-weight:700}.qvh-wait b{color:var(--qa);font-size:20px}
.qvh-ans{border-color:#48d597;background:#48d59712;box-shadow:0 0 0 8px #48d59718}.qvh-ok{color:#48d597;font-size:20px;font-weight:900;letter-spacing:1.6px}.qvh-why{margin-top:10px;font-size:23px;font-weight:700;line-height:1.25}
.qvh-cta{position:absolute;left:0;right:0;top:93.4%;display:flex;align-items:center;gap:14px;color:#9ab0c4;font-size:20px;font-weight:800}.qvh-bar{height:7px;flex:1;overflow:hidden;border-radius:999px;background:#ffffff1a}.qvh-bar i{display:block;height:100%;background:var(--qa)}`;

const FLAGS: Record<string, { background: string; star: string | null }> = {
  ghana: { background: 'linear-gradient(#d64a51 0 33.33%,#f3c84b 33.33% 66.66%,#3caa6d 66.66%)', star: '#182033' },
  senegal: { background: 'linear-gradient(90deg,#158447 0 33.33%,#f4d83d 33.33% 66.66%,#d9474f 66.66%)', star: '#158447' },
  nigeria: { background: 'linear-gradient(90deg,#16834b 0 33.33%,#f7f7ef 33.33% 66.66%,#16834b 66.66%)', star: null },
};

export const flagPattern = (name: string | null | undefined) => (name ? (FLAGS[name.toLowerCase()] ?? null) : null);

const hex = (value: string | undefined, fallback: string) => (/^#[0-9a-f]{3,8}$/i.test(value ?? '') ? String(value) : fallback);

/** Quiz complet à l’instant `localUs`, dessiné sur sa planche native 1080 × 1920. */
export function quizClipMarkup(
  quiz: QuizClip & { clue_asset_id?: string | null },
  localUs: number,
  fps: number,
  assetUrl: AssetUrl,
): { style: string; html: string } {
  const draft = quiz.draft ?? {};
  const text = (key: string, fallback: string) => escapeXmlAttr(String(draft[key] || fallback));
  const options = [0, 1, 2].map((i) => String(draft.options?.[i] ?? `Option ${'ABC'[i]}`));
  const correct = clamp(Math.round(Number(draft.correct_index) || 0), 0, 2);
  const template = String(draft.template_id ?? '');
  const t = quizVideoTiming(Number(draft.duration_seconds) || quiz.duration_us / 1_000_000, fps);
  const frame = clamp(Math.round((localUs / 1_000_000) * t.fps), 0, t.frameCount - 1);
  const time = frame / t.fps;
  const intro = easeOut(time, 0, 0.8);
  const clueIn = easeOut(time, 0.55, 1.35);
  const choices = easeOut(time, 1.35, t.optionsEnd);
  const reveal = easeOut(time, t.revealStart, t.revealEnd);
  const why = easeOut(time, t.explanationStart, t.explanationEnd);
  const cta = easeOut(time, t.ctaStart, t.ctaEnd);
  const elapsed = clamp((time - t.optionsEnd) / Math.max(0.001, t.revealStart - t.optionsEnd));
  const count = clamp(3 - Math.floor(elapsed * 3), 1, 3);
  const bottom = Math.max(choices, reveal, why, cta);
  const shown = reveal > 0.05;
  const f = (value: number) => value.toFixed(4);

  const flag = flagPattern(String(draft.country_id ?? 'ghana'));
  const clue = quiz.clue_asset_id
    ? `<img alt="" draggable="false" crossorigin="anonymous" src="${escapeXmlAttr(assetUrl(quiz.clue_asset_id))}" style="position:absolute;inset:0;width:100%;height:100%;object-fit:contain;background:#f7f7f2">`
    : flag
      ? `<div style="position:absolute;inset:0;background:${flag.background}">${flag.star ? `<span class="qvh-star" style="background:${flag.star}"></span>` : ''}<span class="qvh-sheen"></span></div>`
      : '';
  const cards = options.map((option, index) => {
    const local = clamp((choices - index * 0.1) / Math.max(0.01, 1 - index * 0.1));
    const good = index === correct && reveal > 0.1;
    const wrong = index !== correct && reveal > 0.1;
    const scale = `scale(${f(0.96 + local * 0.04)})`;
    const move = template.includes('scanner')
      ? `translateX(${f((1 - local) * 42)}px)`
      : `translateY(${f((1 - local) * (template.includes('scoreboard') ? 30 : 26))}px) ${scale}`;
    const tones = good
      ? ['#48d597', '#48d5971c', '#48d597', '#08111f']
      : wrong
        ? ['#ff6f6866', '#ff6f680a', '#ff6f6888', '#f7fbff']
        : ['#f7fbff25', '#101d2f', '#14263a', '#f7fbff'];
    return `<div class="qvh-opt" style="opacity:${f((wrong ? 0.52 : 1) * local)};transform:${move};border-color:${tones[0]};background:${tones[1]}"><span class="qvh-l" style="background:${tones[2]};color:${tones[3]}">${'ABC'[index]}</span><span class="qvh-t">${escapeXmlAttr(option)}</span><span class="qvh-c">${good ? '✓' : ''}</span></div>`;
  });
  const lift = `transform:translateY(${f((1 - bottom) * 24)}px)`;
  const answer = escapeXmlAttr((options[correct] || 'Réponse').toUpperCase());
  const foot = shown
    ? `<div class="qvh-ans" style="opacity:${f(bottom * Math.max(reveal, why))};${lift}"><div class="qvh-ok">BONNE RÉPONSE · ${answer}</div><div class="qvh-why" style="transform:scale(${f(0.97 + quizSpring(frame, t.revealStart + 0.05, t.fps) * 0.03)})">${text('explanation', 'La réponse correcte est révélée.')}</div></div>`
    : `<div class="qvh-wait" style="opacity:${f(bottom)};${lift}"><span>Ta réponse ?</span><b>Le résultat arrive ensuite</b></div>`;
  const drift = `transform:translate(${f((1 - intro) * 12)}px,${f((1 - intro) * -12)}px)`;
  return {
    style: `width:1080px;height:1920px;overflow:hidden;background:${hex(quiz.background_color, '#08111f')};--qa:${hex(quiz.accent_color, '#f3c84b')};--qs:${hex(quiz.secondary_color, '#48d597')};`,
    html: `<div class="qvh-grid" style="${drift}"></div><div class="qvh-in"><div class="qvh-head" style="opacity:${f(intro)};transform:translateY(${f((1 - intro) * -18)}px)"><span class="qvh-brand"><i></i>QUIZ EXPRESS</span><span class="qvh-count">01 / 01</span></div><div class="qvh-q" style="opacity:${f(intro)};transform:translateY(${f((1 - intro) * 28)}px)"><div class="qvh-sub">${text('title', 'QUIZ')}</div><div class="qvh-title">${text('question', 'Question du quiz')}</div></div><div class="qvh-clue" style="opacity:${f(clueIn)};transform:translateY(${f((1 - clueIn) * 24)}px) scale(${f(0.96 + reveal * 0.04)})">${clue}<span class="qvh-tag">INDICE VISUEL</span><span class="qvh-ring" style="opacity:${reveal > 0.15 ? f(reveal) : 0}"></span></div><div class="qvh-hint" style="opacity:${f(Math.min(1, choices * 1.4))}">Observe les couleurs et choisis une réponse</div><div class="qvh-opts" style="opacity:${f(Math.max(choices, reveal))}">${cards.join('')}</div><div class="qvh-timer" style="opacity:${f(Math.max(choices, 1 - reveal))}"><div class="qvh-meter"><i style="width:${f((1 - elapsed) * 100)}%"></i></div><b>${shown ? 'RÉPONSE' : `0${count}`}</b></div><div class="qvh-foot">${foot}</div><div class="qvh-cta" style="opacity:${f(Math.max(cta, reveal))}"><div class="qvh-bar"><i style="width:${f((frame / Math.max(1, t.frameCount - 1)) * 100)}%"></i></div><span>${escapeXmlAttr(quiz.cta_text || 'Tu avais bon ? Commente A, B ou C')}</span></div></div>`,
  };
}

interface AnimationState {
  x: number;
  y: number;
  sx: number;
  sy: number;
  rot: number;
  opacity: number;
  reveal: number | null;
}

type TextAnimationEntry = NonNullable<NonNullable<ExtendedComposition['text_audio']>['animations']>[number];
type AnimationKeys = NonNullable<TextAnimationEntry['keys']>;

/** Valeur d’une propriété de texte à une image fractionnaire du clip ; `null` si elle n’est pas animée. */
export function textAnimationValue(keys: AnimationKeys, property: string, frame: number): number | null {
  const list = keys.filter((key) => key.property === property).sort((a, b) => a.frame - b.frame);
  if (list.length === 0) return null;
  if (frame <= list[0].frame) return list[0].value;
  for (let i = 0; i < list.length - 1; i += 1) {
    const [a, b] = [list[i], list[i + 1]];
    if (frame >= b.frame) continue;
    if (a.interpolation === 'hold') return a.value;
    const raw = (frame - a.frame) / Math.max(1, b.frame - a.frame);
    const eased = a.interpolation === 'cubic_bezier' ? evaluateCubicBezierProgress(raw, 0.25, 0.1, 0.25, 1) : raw;
    return a.value + (b.value - a.value) * eased;
  }
  return list[list.length - 1].value;
}

export function textAnimationState(animations: TextAnimationEntry[], frame: number): AnimationState {
  const state: AnimationState = { x: 0, y: 0, sx: 1, sy: 1, rot: 0, opacity: 1, reveal: null };
  for (const { keys } of animations) {
    if (!keys?.length) continue;
    const read = (property: string, fallback: number) => textAnimationValue(keys, property, frame) ?? fallback;
    state.x += read('position_x', 0);
    state.y += read('position_y', 0);
    state.sx *= read('scale_x', 1);
    state.sy *= read('scale_y', 1);
    state.rot += read('rotation_degrees', 0);
    state.opacity *= clamp(read('opacity', 1));
    const reveal = textAnimationValue(keys, 'reveal_progress', frame);
    if (reveal !== null) state.reveal = Math.min(state.reveal ?? 1, clamp(reveal));
  }
  return state;
}

/** Texte du clip, un `<span>` par mot dès qu’une animation ou une décoration vise des mots. */
export function animatedTextMarkup(comp: ExtendedComposition, clip: TextClip, timeUs: number): string {
  const studio = comp.text_audio;
  const animations = (studio?.animations ?? []).filter((entry) => entry.clip_id === clip.clip_id);
  const marks = (studio?.decorations ?? []).filter((entry) => entry.clip_id === clip.clip_id && (entry.token_ids?.length ?? 0) > 0);
  const perWord = animations.filter((entry) => entry.target !== 'block' || /word|group/.test(entry.recipe ?? ''));
  if (perWord.length === 0 && marks.length === 0) return escapeXmlAttr(clip.text);

  const words = clip.text.split(/(\s+)/);
  const total = words.filter((word) => word.trim()).length;
  const tokens = (studio?.passages ?? [])
    .filter((p) => p.source_clip_ids?.includes(clip.clip_id) || p.linked_clip_ids?.includes(clip.clip_id))
    .flatMap((p) => p.tokens ?? []);
  const frame = ((timeUs - clip.start_us) / 1_000_000) * (comp.fps_num / Math.max(1, comp.fps_den));
  let index = -1;
  return words
    .map((word) => {
      if (!word.trim()) return escapeXmlAttr(word);
      index += 1;
      const token = tokens[index];
      // Sans minutage de mot, les mots se partagent la durée du clip à parts égales.
      const start = token?.start_us ?? clip.start_us + (clip.duration_us * index) / Math.max(1, total);
      const end = token?.end_us ?? start + clip.duration_us / Math.max(1, total);
      const own = perWord.filter(
        (entry) =>
          (entry.target ?? 'block') === 'block' ||
          (token && (entry.target_id === token.token_id || (entry.target === 'group' && entry.target_id === token.group_id))),
      );
      let opacity = 1;
      let scaleX = 1;
      let scaleY = 1;
      let move = '';
      for (const entry of own) {
        const recipe = entry.recipe ?? '';
        const block = (entry.target ?? 'block') === 'block';
        if (!entry.keys?.length) {
          if (recipe === 'word_reveal' || recipe === 'group_reveal') opacity *= timeUs >= start ? 1 : 0;
          if (recipe === 'word_emphasis' && timeUs >= start && timeUs < end) scaleX = scaleY = 1.06;
          continue;
        }
        const state = textAnimationState([entry], frame);
        if (state.reveal !== null) opacity *= block ? clamp(state.reveal * total - index) : state.reveal;
        if (block) continue;
        opacity *= state.opacity;
        scaleX *= state.sx;
        scaleY *= state.sy;
        if (state.x || state.y || state.rot) move = `translate(${state.x.toFixed(3)}px,${state.y.toFixed(3)}px) rotate(${state.rot.toFixed(3)}deg) `;
      }
      const active = timeUs >= start && timeUs < end;
      const mark = active ? marks.find((entry) => token && entry.token_ids?.includes(token.token_id)) : undefined;
      const paint = mark
        ? `color:${hex(mark.color_hex, '#ffffff')};${mark.kind === 'underline' ? `text-decoration:underline ${hex(mark.color_hex, '#ffffff')} ${mark.thickness_px}px;` : ''}`
        : '';
      return `<span style="display:inline-block;opacity:${opacity.toFixed(4)};transform:${move}scale(${scaleX.toFixed(4)},${scaleY.toFixed(4)});${paint}">${escapeXmlAttr(word)}</span>`;
    })
    .join('');
}
