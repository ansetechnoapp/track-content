import React from "react";
import { AbsoluteFill, Easing, interpolate, spring, useCurrentFrame, useVideoConfig } from "remotion";
import { getQuizVideoCountry, type QuizVideoAnimationVariant, type QuizVideoDraft, type QuizVideoTemplate } from "../app/domain/quiz-video";

export type QuizVideoCompositionProps = {
  draft: QuizVideoDraft;
  template: QuizVideoTemplate;
};

const FONT = "Arial, Helvetica, sans-serif";
const TEXT = "#f7fbff";
const MUTED = "#9ab0c4";
const CORRECT = "#48d597";
const WRONG = "#ff6f68";

function eased(frame: number, start: number, end: number): number {
  return interpolate(frame, [start, end], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
    easing: Easing.out(Easing.cubic),
  });
}

function cardEntrance(variant: QuizVideoAnimationVariant, index: number, entrance: number): React.CSSProperties {
  const delay = index * 0.1;
  const local = Math.min(1, Math.max(0, (entrance - delay) / Math.max(0.01, 1 - delay)));
  if (variant === "scanner-reveal") return { opacity: local, transform: `translateX(${(1 - local) * 42}px)` };
  if (variant === "score-punch") return { opacity: local, transform: `translateY(${(1 - local) * 30}px) scale(${0.96 + local * 0.04})` };
  return { opacity: local, transform: `translateY(${(1 - local) * 26}px) scale(${0.96 + local * 0.04})` };
}

function BackgroundGrid({ template, progress }: { template: QuizVideoTemplate; progress: number }) {
  return (
    <>
      <div style={{ position: "absolute", inset: 0, opacity: template.animationVariant === "scanner-reveal" ? 0.15 : 0.1, backgroundImage: `linear-gradient(${template.accentColor} 1px, transparent 1px), linear-gradient(90deg, ${template.accentColor} 1px, transparent 1px)`, backgroundSize: "72px 72px", transform: `translate(${(1 - progress) * 12}px, ${(1 - progress) * -12}px)` }} />
      <div style={{ position: "absolute", width: 720, height: 720, top: -280, right: -240, borderRadius: "50%", background: `radial-gradient(circle, ${template.accentColor}22 0%, transparent 68%)` }} />
      <div style={{ position: "absolute", width: 620, height: 620, bottom: -300, left: -260, borderRadius: "50%", background: `radial-gradient(circle, ${template.secondaryColor}20 0%, transparent 68%)` }} />
    </>
  );
}

function FlagCard({ template, countryId, reveal }: { template: QuizVideoTemplate; countryId: QuizVideoDraft["countryId"]; reveal: number }) {
  const country = getQuizVideoCountry(countryId);
  const flagBackground = country.flagPattern === "ghana"
    ? "linear-gradient(#d64a51 0 33.33%, #f3c84b 33.33% 66.66%, #3caa6d 66.66%)"
    : country.flagPattern === "senegal"
      ? "linear-gradient(90deg, #158447 0 33.33%, #f4d83d 33.33% 66.66%, #d9474f 66.66%)"
      : "linear-gradient(90deg, #16834b 0 33.33%, #f7f7ef 33.33% 66.66%, #16834b 66.66%)";
  const showStar = country.flagPattern !== "nigeria";
  const starColor = country.flagPattern === "ghana" ? "#182033" : "#158447";
  return (
    <div style={{ position: "relative", width: 820, height: 430, overflow: "hidden", borderRadius: 34, transform: `scale(${0.96 + reveal * 0.04})`, border: `2px solid ${template.accentColor}88`, boxShadow: `0 26px 70px rgba(0,0,0,.28), 0 0 0 10px ${template.accentColor}0b`, background: "#f7f7f2" }}>
      <div style={{ position: "absolute", inset: 0, background: flagBackground }} />
      <div style={{ position: "absolute", inset: 0, background: "linear-gradient(120deg, rgba(255,255,255,.24), transparent 38%, rgba(0,0,0,.13))" }} />
      {showStar ? <div style={{ position: "absolute", left: "50%", top: "50%", width: 108, height: 108, transform: "translate(-50%, -50%)", background: starColor, clipPath: "polygon(50% 0%, 61% 35%, 98% 35%, 68% 56%, 79% 92%, 50% 70%, 21% 92%, 32% 56%, 2% 35%, 39% 35%)", filter: "drop-shadow(0 4px 4px rgba(0,0,0,.16))" }} /> : null}
      <div style={{ position: "absolute", top: 22, left: 24, padding: "10px 15px", borderRadius: 999, background: "rgba(8,17,31,.78)", color: TEXT, fontSize: 17, fontWeight: 900, letterSpacing: 1.5 }}>INDICE VISUEL</div>
      {reveal > 0.15 ? <div style={{ position: "absolute", inset: 0, border: `6px solid ${CORRECT}`, borderRadius: 34, boxShadow: `inset 0 0 34px ${CORRECT}66`, opacity: reveal }} /> : null}
    </div>
  );
}

function ChoiceCard({ template, label, text, index, correctIndex, reveal, entrance }: { template: QuizVideoTemplate; label: string; text: string; index: number; correctIndex: number; reveal: number; entrance: number }) {
  const isCorrect = index === correctIndex;
  const status = reveal > 0.1 ? (isCorrect ? "correct" : "wrong") : "neutral";
  const entranceStyle = cardEntrance(template.animationVariant, index, entrance);
  const entranceOpacity = typeof entranceStyle.opacity === "number" ? entranceStyle.opacity : 1;
  const border = status === "correct" ? CORRECT : status === "wrong" ? `${WRONG}66` : `${TEXT}25`;
  const fill = status === "correct" ? `${CORRECT}1c` : status === "wrong" ? `${WRONG}0a` : "#101d2f";
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 20, minHeight: 108, boxSizing: "border-box", padding: "0 24px", border: `2px solid ${border}`, borderRadius: 24, background: fill, boxShadow: status === "correct" ? `0 0 0 7px ${CORRECT}16, 0 14px 28px ${CORRECT}17` : "0 10px 24px rgba(0,0,0,.12)", opacity: status === "wrong" ? 0.52 * entranceOpacity : entranceOpacity, transform: entranceStyle.transform }}>
      <span style={{ display: "grid", width: 58, height: 58, flex: "0 0 auto", placeItems: "center", borderRadius: 18, background: status === "correct" ? CORRECT : status === "wrong" ? `${WRONG}88` : "#14263a", color: status === "correct" ? "#08111f" : TEXT, fontSize: 29, fontWeight: 950 }}>{label}</span>
      <span style={{ flex: 1, color: TEXT, fontSize: 31, fontWeight: 850, letterSpacing: -0.4 }}>{text}</span>
      <span style={{ width: 42, color: CORRECT, fontSize: 34, fontWeight: 900, textAlign: "right" }}>{status === "correct" ? "✓" : ""}</span>
    </div>
  );
}

export const QuizVideoComposition: React.FC<QuizVideoCompositionProps> = ({ draft, template }) => {
  const frame = useCurrentFrame();
  const { fps, durationInFrames } = useVideoConfig();
  const durationSeconds = durationInFrames / fps;
  const extended = durationSeconds >= 8;
  const revealStart = extended ? Math.max(5.8, durationSeconds - 3.2) : Math.max(3.45, durationSeconds - 1.55);
  const revealEnd = Math.min(durationSeconds - 0.65, revealStart + 0.85);
  const explanationStart = Math.min(revealEnd - 0.15, revealStart + 0.58);
  const ctaStart = extended ? Math.max(explanationStart + 0.75, durationSeconds - 1.15) : Math.max(explanationStart + 0.3, durationSeconds - 0.55);
  const intro = eased(frame, 0, fps * 0.8);
  const flag = eased(frame, fps * 0.55, fps * 1.35);
  const options = eased(frame, fps * 1.35, fps * (extended ? 2.25 : 2.1));
  const reveal = eased(frame, fps * revealStart, fps * revealEnd);
  const explanation = eased(frame, fps * explanationStart, fps * Math.min(durationSeconds - 0.3, explanationStart + 0.7));
  const cta = eased(frame, fps * ctaStart, fps * Math.max(ctaStart + 0.2, durationSeconds - 0.15));
  const seconds = frame / fps;
  const timerStart = extended ? 2.25 : 2.1;
  const timerProgress = interpolate(seconds, [timerStart, revealStart], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const countdownNumber = Math.max(1, Math.min(3, 3 - Math.floor(timerProgress * 3)));
  const revealSpring = spring({ fps, frame: Math.max(0, frame - Math.round(fps * (revealStart + 0.05))), config: { damping: 15, stiffness: 145, mass: 0.8 } });
  const answer = draft.options[draft.correctIndex] || draft.options[0] || "Réponse";
  const optionsVisible = Math.max(options, reveal);
  const bottomVisible = Math.max(options, reveal, explanation, cta);

  return (
    <AbsoluteFill style={{ overflow: "hidden", background: template.backgroundColor, color: TEXT, fontFamily: FONT }}>
      <BackgroundGrid template={template} progress={intro} />
      <div style={{ position: "absolute", inset: 0, padding: "70px 76px 64px", display: "flex", flexDirection: "column" }}>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", opacity: intro, transform: `translateY(${(1 - intro) * -18}px)` }}>
          <div style={{ display: "flex", alignItems: "center", gap: 12 }}><span style={{ width: 16, height: 16, borderRadius: 999, background: template.accentColor, boxShadow: `0 0 0 7px ${template.accentColor}18` }} /><span style={{ color: template.accentColor, fontSize: 21, fontWeight: 950, letterSpacing: 2.2 }}>QUIZ EXPRESS</span></div>
          <span style={{ padding: "10px 16px", border: `1px solid ${TEXT}33`, borderRadius: 999, color: MUTED, fontSize: 17, fontWeight: 850, letterSpacing: 1 }}>01 / 01</span>
        </div>
        <div style={{ marginTop: 42, opacity: intro, transform: `translateY(${(1 - intro) * 28}px)` }}>
          <div style={{ color: template.accentColor, fontSize: 18, fontWeight: 900, letterSpacing: 1.8 }}>{template.subjectLabel}</div>
          <div style={{ maxWidth: 900, marginTop: 14, fontSize: 61, lineHeight: 1.03, fontWeight: 950, letterSpacing: -2.2 }}>{draft.question}</div>
        </div>
        <div style={{ display: "flex", justifyContent: "center", marginTop: 38, opacity: flag, transform: `translateY(${(1 - flag) * 24}px)` }}><FlagCard template={template} countryId={draft.countryId} reveal={reveal} /></div>
        <div style={{ marginTop: 28, textAlign: "center", color: MUTED, fontSize: 21, fontWeight: 750, opacity: Math.min(1, options * 1.4) }}>Observe les couleurs et choisis une réponse</div>
        <div style={{ display: "grid", gap: 16, marginTop: 20, opacity: optionsVisible }}>{draft.options.slice(0, 3).map((option, index) => <ChoiceCard key={`${option}-${index}`} template={template} label={String.fromCharCode(65 + index)} text={option} index={index} correctIndex={draft.correctIndex} reveal={reveal} entrance={options} />)}</div>
        <div style={{ display: "flex", alignItems: "center", gap: 18, marginTop: 28, opacity: Math.max(options, 1 - reveal) }}>
          <div style={{ flex: 1, height: 12, overflow: "hidden", borderRadius: 999, background: `${TEXT}18` }}><div style={{ width: `${timerProgress * 100}%`, height: "100%", borderRadius: 999, background: `linear-gradient(90deg, ${template.accentColor}, ${template.secondaryColor})` }} /></div>
          <span style={{ color: template.accentColor, fontSize: 22, fontWeight: 950 }}>{reveal > 0.05 ? "RÉPONSE" : `0${countdownNumber}`}</span>
        </div>
        <div style={{ marginTop: "auto", minHeight: 164, opacity: bottomVisible, transform: `translateY(${(1 - bottomVisible) * 24}px)` }}>
          {reveal > 0.05 ? <div style={{ border: `2px solid ${CORRECT}`, borderRadius: 26, padding: "22px 26px", background: `${CORRECT}12`, boxShadow: `0 0 0 8px ${CORRECT}0b` }}><div style={{ color: CORRECT, fontSize: 20, fontWeight: 950, letterSpacing: 1.6 }}>BONNE RÉPONSE · {answer.toUpperCase()}</div><div style={{ marginTop: 10, color: TEXT, fontSize: 23, lineHeight: 1.25, fontWeight: 700, transform: `scale(${0.97 + revealSpring * 0.03})`, transformOrigin: "left center" }}>{draft.explanation}</div></div> : <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: "22px 26px", border: `2px solid ${TEXT}20`, borderRadius: 26, background: "#101d2fcc" }}><span style={{ color: MUTED, fontSize: 22, fontWeight: 750 }}>Ta réponse&nbsp;?</span><span style={{ color: template.accentColor, fontSize: 20, fontWeight: 900 }}>Le résultat arrive ensuite</span></div>}
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 14, marginTop: 24, opacity: Math.max(cta, reveal) }}>
          <div style={{ flex: 1, height: 7, overflow: "hidden", borderRadius: 99, background: `${TEXT}1c` }}><div style={{ height: "100%", width: `${interpolate(frame, [0, durationInFrames - 1], [0, 100], { extrapolateLeft: "clamp", extrapolateRight: "clamp" })}%`, borderRadius: 99, background: template.accentColor }} /></div>
          <span style={{ color: MUTED, fontSize: 20, fontWeight: 850 }}>Tu avais bon&nbsp;? Commente A, B ou C</span>
        </div>
      </div>
    </AbsoluteFill>
  );
};
