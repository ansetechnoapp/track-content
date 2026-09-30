import React, { useMemo } from "react";
import { AbsoluteFill, interpolate, useCurrentFrame, useVideoConfig } from "remotion";

/**
 * Illustrations overlay génériques, pilotées par un manifeste JSON.
 * Fond 100% transparent (incrustation par-dessus la vidéo source).
 * Aucune donnée propre à un projet n'est figée ici : tout vient des props.
 */

type Beat = { at: number; action: string };

export type OverlaySceneProps = {
  scene: number;
  sceneId: string;
  kind: "counter" | "badge" | "stairs" | "status-card" | "compare-bars" | "stat-big";
  label: string;
  durationSeconds: number;
  accent: string;
  accent2: string;
  ink: string;
  beats: Beat[];
  position?: "bottom" | "center";
  elements?: Record<string, unknown>;
};

// Bandeau bas par défaut : les incrustations ne doivent jamais couvrir le visage du créateur.
function scenePositionStyle(position: string | undefined): React.CSSProperties {
  if (position === "center") return { justifyContent: "center", alignItems: "center" };
  if (position === "top") return { justifyContent: "flex-start", alignItems: "center", paddingTop: 48 };
  if (position === "top-left") return { justifyContent: "flex-start", alignItems: "flex-start", paddingLeft: 48, paddingTop: 48 };
  if (position === "top-right") return { justifyContent: "flex-start", alignItems: "flex-end", paddingRight: 48, paddingTop: 48 };
  if (position === "bottom-left") return { justifyContent: "flex-end", alignItems: "flex-start", paddingLeft: 48, paddingBottom: 40 };
  if (position === "bottom-right") return { justifyContent: "flex-end", alignItems: "flex-end", paddingRight: 48, paddingBottom: 40 };
  return { justifyContent: "flex-end", alignItems: "center", paddingBottom: 40 };
}

const FONT = '"Segoe UI", "Helvetica Neue", Arial, sans-serif';
const MONO = '"Cascadia Code", "Consolas", "Courier New", monospace';

function easeOutBack(t: number) {
  const c1 = 1.70158;
  const c3 = c1 + 1;
  return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
}

function Card({
  children,
  style,
  accent,
}: {
  children: React.ReactNode;
  style?: React.CSSProperties;
  accent: string;
}) {
  return (
    <div
      style={{
        background: "rgba(8, 12, 20, 0.55)",
        border: `3px solid ${accent}`,
        borderRadius: 28,
        padding: "28px 44px",
        boxShadow: `0 24px 80px rgba(0,0,0,0.35), inset 0 0 40px rgba(255,255,255,0.04)`,
        ...style,
      }}
    >
      {children}
    </div>
  );
}

/* ------------------------------------------------------------------ */
/* Scène compteur : 0 → cible, anneaux pulsés, silhouettes            */
/* ------------------------------------------------------------------ */

function CounterScene({ props }: { props: OverlaySceneProps }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const el = props.elements || {};
  const target = Number(el.target ?? 1000);
  const startNumberAt = Number(el.startNumberAt ?? 3.0) * fps;
  const peopleAt = Number(el.peopleAt ?? 5.7) * fps;

  const appear = interpolate(frame, [0, Math.round(fps * 0.6)], [0, 1], {
    extrapolateRight: "clamp",
  });
  const scale = easeOutBack(appear);

  const count = Math.round(
    interpolate(frame, [startNumberAt, startNumberAt + fps * 1.8], [0, target], {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    }),
  );

  const pulse = 1 + 0.03 * Math.sin(frame / 7);

  return (
    <AbsoluteFill style={scenePositionStyle(props.position)}>
      <div
        style={{
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          gap: 22,
          transform: `scale(${scale * pulse})`,
          opacity: appear,
        }}
      >
        {/* Anneaux concentriques */}
        <div style={{ position: "relative", width: 190, height: 190, marginBottom: -34 }}>
          {[0, 1, 2].map((i) => {
            const p = (frame % (30 + i * 12)) / (30 + i * 12);
            return (
              <div
                key={i}
                style={{
                  position: "absolute",
                  inset: 0,
                  borderRadius: "50%",
                  border: `4px solid ${i % 2 ? props.accent2 : props.accent}`,
                  opacity: 0.7 * (1 - p),
                  transform: `scale(${0.6 + p * 0.8})`,
                }}
              />
            );
          })}
        </div>

        <Card accent={props.accent} style={{ textAlign: "center" }}>
          <div style={{ fontFamily: FONT, fontSize: 30, letterSpacing: 6, color: props.accent2, opacity: 0.9 }}>
            {String(el.kicker ?? "OBJECTIF")}
          </div>
          <div style={{ fontFamily: MONO, fontSize: 150, fontWeight: 800, color: props.ink, lineHeight: 1.05 }}>
            {count.toLocaleString("fr-FR")}
          </div>
          <div style={{ fontFamily: FONT, fontSize: 40, fontWeight: 700, color: props.accent, letterSpacing: 4 }}>
            {String(el.unit ?? "UTILISATEURS")}
          </div>
        </Card>

        {/* Silhouettes */}
        <div style={{ display: "flex", gap: 18, alignItems: "flex-end" }}>
          {Array.from({ length: 5 }).map((_, i) => {
            const pop = interpolate(frame, [peopleAt + i * 6, peopleAt + i * 6 + 8], [0, 1], {
              extrapolateLeft: "clamp",
              extrapolateRight: "clamp",
            });
            const s = easeOutBack(pop);
            return (
              <svg key={i} width={54} height={64} viewBox="0 0 54 64" style={{ transform: `scale(${s})`, opacity: pop }}>
                <circle cx={27} cy={16} r={12} fill={props.ink} opacity={0.92} />
                <path d="M6 62 C6 42, 48 42, 48 62 Z" fill={props.ink} opacity={0.92} />
                {i === 4 ? <path d="M14 6 L20 0 L27 5 L34 0 L40 6 L27 3 Z" fill={props.accent} /> : null}
              </svg>
            );
          })}
        </div>
      </div>
    </AbsoluteFill>
  );
}

/* ------------------------------------------------------------------ */
/* Scène badge progression : anneau %, cartes de fond, ticker          */
/* ------------------------------------------------------------------ */

function BadgeScene({ props }: { props: OverlaySceneProps }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const el = props.elements || {};
  const day = Number(el.day ?? 20);
  const total = Number(el.totalDays ?? 90);
  const progress = day / total;
  const pct = Number(el.pct ?? 22);
  const rotateIn = interpolate(frame, [0, Math.round(fps * 0.7)], [-140, 0], {
    extrapolateRight: "clamp",
  });
  const appear = interpolate(frame, [0, Math.round(fps * 0.5)], [0, 1], { extrapolateRight: "clamp" });
  const ringFill = interpolate(frame, [Math.round(fps * 0.3), Math.round(fps * 1.5)], [0, progress], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });
  const tickerAt = Number(el.tickerAt ?? 4.5) * fps;
  const tickerChars = Math.round(
    interpolate(frame, [tickerAt, tickerAt + fps * 1.1], [0, String(el.ticker ?? "ACQUISITION UTILISATEUR").length], {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    }),
  );
  const tickerText = String(el.ticker ?? "ACQUISITION UTILISATEUR").slice(0, tickerChars);
  const highlight = interpolate(frame, [tickerAt + fps * 1.2, tickerAt + fps * 1.7], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });
  const cardsShift = interpolate(frame, [fps * 1.5, fps * 3.5], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });

  const R = 92;
  const C = 2 * Math.PI * R;

  return (
    <AbsoluteFill style={scenePositionStyle(props.position)}>
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 40,
          opacity: appear,
          transform: `rotate(${rotateIn * 0.12}deg)`,
        }}
      >
        {/* Pile de cartes de fond */}
        <div style={{ position: "relative", width: 340, height: 220 }}>
          {[2, 1, 0].map((i) => (
            <div
              key={i}
              style={{
                position: "absolute",
                inset: 0,
                borderRadius: 22,
                border: `3px solid ${props.accent2}`,
                background: "rgba(8,12,20,0.5)",
                transform: `translate(${i * 14 - cardsShift * 30}px, ${i * -12}px) rotate(${(i - 1) * 4}deg)`,
                opacity: 0.5 - i * 0.12,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                fontFamily: FONT,
                fontSize: 30,
                fontWeight: 800,
                letterSpacing: 3,
                color: props.ink,
              }}
            >
              {i === 0 ? String(el.stackLabel ?? "CHALLENGE 5K MRR") : ""}
            </div>
          ))}
        </div>

        {/* Badge rond */}
        <div style={{ position: "relative", width: 220, height: 220 }}>
          <svg width={220} height={220} viewBox="0 0 220 220">
            <circle cx={110} cy={110} r={R} stroke="rgba(255,255,255,0.18)" strokeWidth={14} fill="rgba(8,12,20,0.55)" />
            <circle
              cx={110}
              cy={110}
              r={R}
              stroke={props.accent}
              strokeWidth={14}
              fill="none"
              strokeLinecap="round"
              strokeDasharray={C}
              strokeDashoffset={C * (1 - ringFill)}
              transform="rotate(-90 110 110)"
            />
          </svg>
          <div
            style={{
              position: "absolute",
              inset: 0,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              fontFamily: MONO,
              color: props.ink,
            }}
          >
            <div style={{ fontSize: 26, letterSpacing: 3, color: props.accent2 }}>JOUR</div>
            <div style={{ fontSize: 64, fontWeight: 800 }}>
              {day}/{total}
            </div>
            <div style={{ fontSize: 30, fontWeight: 700, color: props.accent }}>{pct}%</div>
          </div>
        </div>

        {/* Ticker */}          <div
            style={{
              fontFamily: FONT,
              fontSize: 34,
              fontWeight: 800,
            letterSpacing: 3,
            color: props.ink,
            background: `linear-gradient(90deg, rgba(124,231,210,0) 0%, ${props.accent}${Math.round(highlight * 120)
              .toString(16)
              .padStart(2, "0")} 100%)`,
            borderRadius: 14,
            padding: "12px 26px",
            border: `2px solid ${props.accent}`,
            minHeight: 40,
          }}
        >
          {tickerText}
          <span style={{ opacity: tickerChars < String(el.ticker ?? "").length ? 1 : 0 }}>▌</span>
        </div>
      </div>
    </AbsoluteFill>
  );
}

/* ------------------------------------------------------------------ */
/* Scène escalier : marches 5 → 100 → 1000+, bonhomme, drapeau        */
/* ------------------------------------------------------------------ */

function StairsScene({ props }: { props: OverlaySceneProps }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const el = props.elements || {};
  const steps = (Array.isArray(el.steps) ? el.steps : [
    { label: "5", tag: "gratuit" },
    { label: "100", tag: "mixte" },
    { label: "1000+", tag: "scalable" },
  ]) as { label: string; tag: string }[];

  const drawBase = interpolate(frame, [0, fps], [0, 1], { extrapolateRight: "clamp" });
  const tagAt = Number(el.tagsAt ?? 11.0) * fps;

  return (
    <AbsoluteFill style={{ ...scenePositionStyle(props.position) }}>
      <svg width={880} height={512} viewBox="0 0 1100 640">
        {/* base */}
        <line
          x1={60}
          y1={560}
          x2={1040}
          y2={560}
          stroke={props.accent}
          strokeWidth={8}
          strokeLinecap="round"
          strokeDasharray={980}
          strokeDashoffset={980 * (1 - drawBase)}
        />
        {steps.map((step, i) => {
          const startAt = (Number(el.stepAt ?? 2.0) + i * 2.5) * fps;
          const grow = interpolate(frame, [startAt, startAt + fps * 0.7], [0, 1], {
            extrapolateLeft: "clamp",
            extrapolateRight: "clamp",
          });
          const g = easeOutBack(grow);
          const w = 300;
          const h = 110;
          const x = 90 + i * 320;
          const y = 560 - h - i * 130;
          const tagPop = interpolate(frame, [tagAt + i * 8, tagAt + i * 8 + 10], [0, 1], {
            extrapolateLeft: "clamp",
            extrapolateRight: "clamp",
          });
          return (
            <g key={i} transform={`translate(${x}, ${y}) scale(${Math.max(0.001, g)})`} opacity={grow}>
              <rect x={0} y={0} width={w} height={h} rx={18} fill="rgba(8,12,20,0.6)" stroke={i === 2 ? props.accent : props.accent2} strokeWidth={6} />
              <text x={w / 2} y={68} textAnchor="middle" fontFamily={MONO} fontSize={56} fontWeight={800} fill={props.ink}>
                {step.label}
              </text>
              {/* bonhomme au sommet */}
              {i === steps.length - 1 ? null : null}
              <g transform={`translate(${w / 2 - 20}, ${-58})`} opacity={grow > 0.8 ? 1 : 0}>
                <circle cx={20} cy={16} r={13} fill={props.accent} />
                <path d={`M4 56 C4 34, 36 34, 36 56 Z`} fill={props.accent} />
              </g>
              {step.tag ? (
                <g transform={`translate(0, ${h + 14}) scale(${Math.max(0.001, easeOutBack(tagPop))})`} opacity={tagPop}>
                  <rect x={w / 2 - 90} y={0} width={180} height={40} rx={12} fill={props.accent2} opacity={0.92} />
                  <text x={w / 2} y={28} textAnchor="middle" fontFamily={FONT} fontSize={24} fontWeight={800} fill="#0B1220">
                    {step.tag}
                  </text>
                </g>
              ) : null}
            </g>
          );
        })}
        {/* drapeau au sommet */}
        {(() => {
          const flagAt = (Number(el.flagAt ?? 8.0) + 1.2) * fps;
          const pop = interpolate(frame, [flagAt, flagAt + 10], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
          const wave = Math.sin(frame / 5) * 6;
          const s = easeOutBack(pop);
          return (
            <g transform={`translate(1010, 170) scale(${Math.max(0.001, s)})`} opacity={pop}>
              <line x1={0} y1={0} x2={0} y2={110} stroke={props.ink} strokeWidth={6} strokeLinecap="round" />
              <path d={`M0 8 Q 40 ${8 + wave}, 80 8 L 80 58 Q 40 ${58 + wave}, 0 58 Z`} fill={props.accent} />
              <text x={40} y={42} textAnchor="middle" fontFamily={MONO} fontSize={26} fontWeight={800} fill="#0B1220">
                {String(el.flagLabel ?? "1000+")}
              </text>
            </g>
          );
        })()}
      </svg>
    </AbsoluteFill>
  );
}

/* ------------------------------------------------------------------ */
/* Scène carte de statut : carte glissante, badge, pastille, horloges */
/* ------------------------------------------------------------------ */

function StatusCardScene({ props }: { props: OverlaySceneProps }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const el = props.elements || {};
  const slide = interpolate(frame, [0, Math.round(fps * 0.8)], [620, 0], { extrapolateRight: "clamp" });
  const appear = interpolate(frame, [0, Math.round(fps * 0.5)], [0, 1], { extrapolateRight: "clamp" });
  const badgeAt = Number(el.badgeAt ?? 1.0) * fps;
  const badgePop = interpolate(frame, [badgeAt, badgeAt + 9], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const statusAt = Number(el.statusAt ?? 3.0) * fps;
  const statusPop = interpolate(frame, [statusAt, statusAt + 10], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const clocksAt = Number(el.clocksAt ?? 5.0) * fps;
  const clockPop = interpolate(frame, [clocksAt, clocksAt + 12], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const dayCounter = String(el.dayCounter ?? "J+5");
  const clockAngle = (frame * 6) % 360;

  return (
    <AbsoluteFill style={scenePositionStyle(props.position)}>
      <div style={{ position: "relative", transform: `translateX(${slide}px)`, opacity: appear }}>
        <Card accent={props.accent} style={{ width: 560, textAlign: "center", transform: `rotate(${slide * 0.004}deg)` }}>
          <div style={{ fontSize: 96, lineHeight: 1 }}>📱</div>
          <div
            style={{
              margin: "18px auto 0",
              display: "inline-block",
              fontFamily: FONT,
              fontSize: 30,
              fontWeight: 800,
              letterSpacing: 2,
              color: "#0B1220",
              background: props.accent,
              borderRadius: 12,
              padding: "10px 22px",
              transform: `scale(${Math.max(0.001, easeOutBack(badgePop))})`,
              opacity: badgePop,
            }}
          >
            {String(el.badge ?? "ENVOYÉ À APPLE")}
          </div>
          <div
            style={{
              marginTop: 22,
              fontFamily: FONT,
              fontSize: 26,
              fontWeight: 700,
              color: props.ink,
              border: `2px solid ${props.accent2}`,
              borderRadius: 999,
              padding: "12px 24px",
              display: "inline-flex",
              alignItems: "center",
              gap: 12,
              transform: `scale(${Math.max(0.001, statusPop)})`,
              opacity: statusPop,
            }}
          >
            {String(el.status ?? "EN ATTENTE DE VÉRIFICATION")}
            {[0, 1, 2].map((i) => (
              <span
                key={i}
                style={{
                  width: 10,
                  height: 10,
                  borderRadius: "50%",
                  background: props.accent2,
                  opacity: 0.4 + 0.6 * (0.5 + 0.5 * Math.sin(frame / 6 - i * 1.2)),
                }}
              />
            ))}
          </div>
        </Card>

        {/* horloges orbitales + compteur jours */}
        <div style={{ opacity: clockPop, transform: `scale(${Math.max(0.001, easeOutBack(clockPop))})` }}>
          {[
            { x: -70, y: -40 },
            { x: 560, y: 40 },
          ].map((pos, i) => (
            <div
              key={i}
              style={{
                position: "absolute",
                left: pos.x,
                top: pos.y,
                fontSize: 54,
                transform: `rotate(${clockAngle * (i ? -1 : 1)}deg)`,
              }}
            >
              ⏰
            </div>
          ))}
          <div
            style={{
              position: "absolute",
              right: -36,
              top: -54,
              fontFamily: MONO,
              fontSize: 44,
              fontWeight: 800,
              color: props.ink,
              background: "rgba(8,12,20,0.65)",
              border: `3px solid ${props.accent2}`,
              borderRadius: 16,
              padding: "8px 18px",
            }}
          >
            {dayCounter}
          </div>
        </div>
      </div>
    </AbsoluteFill>
  );
}

/* ------------------------------------------------------------------ */
/* Scène barres comparatives : N valeurs nommées, barre animée + delta */
/* ------------------------------------------------------------------ */

function CompareBarsScene({ props }: { props: OverlaySceneProps }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const el = props.elements || {};
  const title = String(el.title ?? "");
  const unit = String(el.unit ?? "");
  const decimals = Number.isFinite(Number(el.decimals)) ? Number(el.decimals) : 1;
  const startAt = Number(el.startAt ?? 0.5) * fps;
  const delta = el.delta ? String(el.delta) : "";
  const bars = (Array.isArray(el.bars) ? el.bars : []) as { label: string; value: number }[];
  const values = bars.map((b) => Number(b.value) || 0);
  const maxValue = Number(el.maxValue) > 0 ? Number(el.maxValue) : undefined;
  const lowerIsBetter = Boolean(el.lowerIsBetter);
  const scaleMax = maxValue ?? Math.max(...values, 1) * 1.18;
  const best = values.length ? (lowerIsBetter ? Math.min(...values) : Math.max(...values)) : 0;
  const appear = interpolate(frame, [0, Math.round(fps * 0.5)], [0, 1], { extrapolateRight: "clamp" });
  const slide = interpolate(frame, [0, Math.round(fps * 0.6)], [90, 0], { extrapolateRight: "clamp" });

  return (
    <AbsoluteFill style={scenePositionStyle(props.position)}>
      <div style={{ opacity: appear, transform: `translateX(${-slide}px)`, width: 1220 }}>
        <Card accent={props.accent} style={{ width: "100%" }}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 24 }}>
            <div style={{ fontFamily: FONT, fontSize: 32, fontWeight: 800, letterSpacing: 4, color: props.accent2 }}>{title}</div>
            {delta ? (
              <div style={{ fontFamily: MONO, fontSize: 28, fontWeight: 800, color: "#0B1220", background: props.accent, borderRadius: 12, padding: "6px 18px" }}>{delta}</div>
            ) : null}
          </div>
          <div style={{ display: "flex", flexDirection: "column", gap: 20 }}>
            {bars.map((b, i) => {
              const gStart = startAt + i * Math.round(fps * 0.45);
              const grow = interpolate(frame, [gStart, gStart + fps * 0.9], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
              const ease = Math.max(0, easeOutBack(grow));
              const v = Number(b.value) || 0;
              const shown = v * Math.min(1, grow);
              const pct = Math.min(100, (v / scaleMax) * 100);
              const isTop = v === best;
              return (
                <div key={i} style={{ display: "flex", alignItems: "center", gap: 18, opacity: grow }}>
                  <div style={{ width: 300, fontFamily: FONT, fontSize: 26, fontWeight: 700, color: props.ink, textAlign: "right" }}>{b.label}</div>
                  <div style={{ position: "relative", flex: 1, height: 46, background: "rgba(255,255,255,0.08)", borderRadius: 10, overflow: "hidden" }}>
                    <div style={{ position: "absolute", top: 0, left: 0, bottom: 0, width: `${Math.min(100, pct * ease)}%`, background: isTop ? props.accent : props.accent2, borderRadius: 10, opacity: isTop ? 1 : 0.7 }} />
                  </div>
                  <div style={{ width: 220, fontFamily: MONO, fontSize: 34, fontWeight: 800, color: isTop ? props.accent : props.ink }}>
                    {shown.toLocaleString("fr-FR", { minimumFractionDigits: decimals, maximumFractionDigits: decimals })}{unit}
                  </div>
                </div>
              );
            })}
          </div>
        </Card>
      </div>
    </AbsoluteFill>
  );
}

/* ------------------------------------------------------------------ */
/* Scène statistique isolée : un seul chiffre mis en avant            */
/* ------------------------------------------------------------------ */

function StatBigScene({ props }: { props: OverlaySceneProps }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const el = props.elements || {};
  const kicker = String(el.kicker ?? "");
  const caption = String(el.caption ?? "");
  const prefix = el.prefix ? String(el.prefix) : "";
  const suffix = el.suffix ? String(el.suffix) : "";
  const unit = String(el.unit ?? "");
  const decimals = Number.isFinite(Number(el.decimals)) ? Number(el.decimals) : 0;
  const target = Number(el.value) || 0;
  const startAt = Number(el.startAt ?? 0.4) * fps;
  const appear = interpolate(frame, [0, Math.round(fps * 0.5)], [0, 1], { extrapolateRight: "clamp" });
  const rise = interpolate(frame, [0, Math.round(fps * 0.55)], [40, 0], { extrapolateRight: "clamp" });
  const countProgress = interpolate(frame, [startAt, startAt + fps * 1.1], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const shown = target * countProgress;
  const underline = interpolate(frame, [startAt + fps * 0.6, startAt + fps * 1.3], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });

  return (
    <AbsoluteFill style={scenePositionStyle(props.position)}>
      <div style={{ opacity: appear, transform: `translateY(${-rise}px)` }}>
        <Card accent={props.accent}>
          <div style={{ fontFamily: FONT, fontSize: 30, fontWeight: 800, letterSpacing: 5, color: props.accent2, marginBottom: 10 }}>{kicker}</div>
          <div style={{ display: "flex", alignItems: "baseline", gap: 10 }}>
            <span style={{ fontFamily: MONO, fontSize: 128, fontWeight: 800, lineHeight: 1, color: props.accent }}>{prefix}</span>
            <span style={{ fontFamily: MONO, fontSize: 128, fontWeight: 800, lineHeight: 1, color: props.ink }}>
              {shown.toLocaleString("fr-FR", { minimumFractionDigits: decimals, maximumFractionDigits: decimals })}
            </span>
            <span style={{ fontFamily: MONO, fontSize: 56, fontWeight: 800, color: props.ink }}>{unit}</span>
            {suffix ? <span style={{ fontFamily: MONO, fontSize: 40, fontWeight: 800, color: props.accent }}>{suffix}</span> : null}
          </div>
          <div style={{ marginTop: 18, height: 6, width: `${Math.round(underline * 340)}px`, background: props.accent, borderRadius: 3, opacity: 0.85 }} />
          {caption ? (
            <div style={{ marginTop: 16, fontFamily: FONT, fontSize: 30, fontWeight: 600, color: props.ink, opacity: 0.85 }}>{caption}</div>
          ) : null}
        </Card>
      </div>
    </AbsoluteFill>
  );
}

/* ------------------------------------------------------------------ */
/* Aiguillage                                                          */
/* ------------------------------------------------------------------ */

/**
 * Props du conteneur rendu par `render-overlay-illustrations.mjs` : la scène
 * sélectionnée plus le canevas réellement demandé au rendu. Le rendu passe ces
 * trois valeurs en `inputProps`, et `calculateMetadata` les relit ; le composant
 * les ignore puisqu'il dessine dans le canevas fourni par Remotion.
 */
export type OverlayRenderProps = {
  scenes: OverlaySceneProps[];
  sceneIndex: number;
  fps: number;
  width: number;
  height: number;
};

export const OverlayIllustrationsComposition: React.FC<OverlayRenderProps> = ({
  scenes,
  sceneIndex,
}) => {
  const props = scenes[sceneIndex];
  const { fps } = useVideoConfig();
  const beatList = useMemo(() => props?.beats ?? [], [props]);
  // Les beats restent disponibles pour l'audit de synchronisation (documentés dans le manifeste).
  void beatList;
  void fps;

  if (!props) {
    return <AbsoluteFill style={{ background: "rgba(255,0,0,0.4)" }} />;
  }
  const Scene =
    props.kind === "counter"
      ? CounterScene
      : props.kind === "badge"
        ? BadgeScene
        : props.kind === "stairs"
          ? StairsScene
          : props.kind === "compare-bars"
            ? CompareBarsScene
            : props.kind === "stat-big"
              ? StatBigScene
              : StatusCardScene;
  return <Scene props={props} />;
};
