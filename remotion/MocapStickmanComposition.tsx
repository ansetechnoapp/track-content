import React from "react";
import { AbsoluteFill, Easing, interpolate, useCurrentFrame } from "remotion";
import mocap from "./data/stickman-mocap-5s.json";
import { StickmanCharacter } from "./StickmanCharacter";
import { DEFAULT_STICKMAN_PRESET, STICKMAN_PRESETS, type StickmanPreset } from "./stickman-template";

type Joint = [number, number, number];
type ScreenPoint = { x: number; y: number; depth: number };
type MocapFrame = { outputFrame: number; sourceFrame: number; joints: Record<string, Joint> };

export type MocapStickmanProps = { preset?: StickmanPreset };

const WIDTH = 1080;
const HEIGHT = 1920;
const SCALE = 44;
const FLOOR_SCREEN_Y = 1550;
const FLOOR_WORLD_Y = mocap.metadata.floorY;
const FRAMES = mocap.frames as unknown as MocapFrame[];
const INITIAL_WORLD_X = FRAMES[0].joints.root[0];

const COLORS = {
  ink: "#111827",
  inkSoft: "#243249",
  body: "#ecf8ff",
  bodyNear: "#8fd7ff",
  bodyFar: "#4e92c7",
  face: "#ffd7af",
  yellow: "#ffd234",
  coral: "#ff6b5f",
  paper: "#f6f0e6",
};

function clamp(value: number, min = 0, max = 1): number {
  return Math.min(max, Math.max(min, value));
}

function average(values: number[]): number {
  return values.reduce((sum, value) => sum + value, 0) / Math.max(1, values.length);
}

function project(joint: Joint, cameraX: number, scale = SCALE): ScreenPoint {
  return {
    x: 300 + (joint[0] - cameraX) * scale,
    y: FLOOR_SCREEN_Y - (joint[1] - FLOOR_WORLD_Y) * scale,
    depth: joint[2],
  };
}

function Banana({ x, y, rotation }: { x: number; y: number; rotation: number }) {
  return (
    <g transform={`translate(${x} ${y}) rotate(${rotation})`}>
      <ellipse cx="0" cy="13" rx="76" ry="17" fill="#172033" opacity="0.2" />
      <path d="M-40 1 C-18 39 18 39 43 0 C18 19 -14 17 -40 1Z" fill={COLORS.yellow} stroke={COLORS.ink} strokeWidth="10" strokeLinejoin="round" />
      <path d="M-3 15 C-8 -10 -10 -32 -1 -48" fill="none" stroke={COLORS.yellow} strokeWidth="18" strokeLinecap="round" />
      <path d="M-3 15 C-8 -10 -10 -32 -1 -48" fill="none" stroke={COLORS.ink} strokeWidth="30" strokeLinecap="round" opacity="0.98" />
      <path d="M-3 15 C-8 -10 -10 -32 -1 -48" fill="none" stroke={COLORS.yellow} strokeWidth="16" strokeLinecap="round" />
      <path d="M-7 -50 L8 -58" stroke={COLORS.ink} strokeWidth="9" strokeLinecap="round" />
    </g>
  );
}

function Dust({ frame, x }: { frame: number; x: number }) {
  const progress = clamp((frame - 101) / 25);
  if (progress <= 0 || progress >= 1) return null;
  return (
    <g opacity={Math.sin(progress * Math.PI)}>
      {Array.from({ length: 9 }, (_, index) => {
        const direction = index % 2 === 0 ? -1 : 1;
        const distance = (70 + index * 21) * progress;
        return (
          <circle
            key={index}
            cx={x + direction * distance}
            cy={FLOOR_SCREEN_Y - 8 - (22 + (index % 3) * 18) * Math.sin(progress * Math.PI)}
            r={(16 - (index % 4) * 2) * (1 - progress * 0.45)}
            fill={index % 2 ? "#d8c8b3" : "#efe3d2"}
          />
        );
      })}
    </g>
  );
}

function SpeedLines({ frame, root, cameraX, scale }: { frame: number; root: ScreenPoint; cameraX: number; scale: number }) {
  const previous = FRAMES[Math.max(0, frame - 3)].joints.root[0];
  const speed = Math.abs(FRAMES[frame].joints.root[0] - previous);
  const opacity = clamp((speed - 0.4) / 2.2) * 0.55;
  if (opacity <= 0) return null;
  return (
    <g opacity={opacity} stroke="#5a7d95" strokeLinecap="round">
      {[0, 1, 2, 3].map((index) => (
        <line
          key={index}
          x1={Math.max(-40, root.x - 260 - index * 48)}
          y1={780 + index * 120}
          x2={Math.max(40, root.x - 75 - index * 34)}
          y2={780 + index * 120}
          strokeWidth={10 - index}
        />
      ))}
      <line x1={project([mocap.metadata.bananaWorldX - 4, FLOOR_WORLD_Y + 0.2, 0], cameraX, scale).x} y1={FLOOR_SCREEN_Y + 60} x2={root.x - 40} y2={FLOOR_SCREEN_Y + 60} strokeWidth="5" />
    </g>
  );
}

export const MocapStickmanComposition: React.FC<MocapStickmanProps> = ({ preset = DEFAULT_STICKMAN_PRESET }) => {
  const frame = Math.min(FRAMES.length - 1, useCurrentFrame());
  const data = FRAMES[frame];
  const joints = data.joints;
  const scale = interpolate(frame, [34, 82], [SCALE, 38], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.inOut(Easing.cubic) });
  const cameraWindow = FRAMES.slice(Math.max(0, frame - 2), frame + 1).map((entry) => entry.joints.root[0]);
  const rootCameraX = average(cameraWindow) - 6.8;
  const worldXs = Object.values(joints).map((joint) => joint[0]);
  const bboxCameraX = (Math.min(...worldXs) + Math.max(...worldXs)) / 2 - 240 / scale;
  const framingBlend = interpolate(frame, [38, 58], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.inOut(Easing.cubic) });
  const cameraX = Math.max(INITIAL_WORLD_X, rootCameraX + (bboxCameraX - rootCameraX) * framingBlend);
  const p = Object.fromEntries(Object.entries(joints).map(([name, joint]) => [name, project(joint, cameraX, scale)])) as Record<string, ScreenPoint>;
  const allPoints = Object.values(p);
  const minX = Math.min(...allPoints.map((point) => point.x));
  const maxX = Math.max(...allPoints.map((point) => point.x));
  const shadowWidth = Math.max(130, Math.min(750, (maxX - minX) * 0.75));
  const bananaProgress = interpolate(frame, [67, 92], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.out(Easing.cubic) });
  const bananaWorldX = mocap.metadata.bananaWorldX + bananaProgress * 3.4;
  const bananaScreen = project([bananaWorldX, FLOOR_WORLD_Y, 0], cameraX, scale);
  const headCenter = {
    x: (p.upperneck.x + p.head.x) / 2,
    y: (p.upperneck.y + p.head.y) / 2,
    depth: (p.upperneck.depth + p.head.depth) / 2,
  };
  const titleOpacity = interpolate(frame, [0, 8, 30, 42], [0, 1, 1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const impact = interpolate(frame, [96, 105, 113], [0, 1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const caption = frame < 48 ? "« Ça ne glisse que dans les dessins animés. »" : frame < 84 ? "Test scientifique en cours…" : "Hypothèse confirmée.";
  const captionAccent = frame < 84 ? COLORS.yellow : COLORS.coral;
  const character = STICKMAN_PRESETS[preset] ?? STICKMAN_PRESETS[DEFAULT_STICKMAN_PRESET];

  return (
    <AbsoluteFill style={{ backgroundColor: COLORS.paper, color: COLORS.ink, fontFamily: "Arial, Helvetica, sans-serif", overflow: "hidden" }}>
      <svg width={WIDTH} height={HEIGHT} viewBox={`0 0 ${WIDTH} ${HEIGHT}`}>
        <defs>
          <linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#edf8ff" />
            <stop offset="0.72" stopColor="#f8f1e7" />
            <stop offset="1" stopColor="#e7d7c1" />
          </linearGradient>
          <filter id="soft-shadow" x="-30%" y="-30%" width="160%" height="160%">
            <feGaussianBlur stdDeviation="16" />
          </filter>
        </defs>

        <rect width={WIDTH} height={HEIGHT} fill="url(#sky)" />
        <circle cx="870" cy="315" r="170" fill="#fff4b8" opacity="0.68" />
        <path d="M0 420 C220 360 350 430 540 390 C760 345 930 400 1080 340 L1080 0 L0 0Z" fill="#d9eff6" opacity="0.62" />
        <g opacity="0.35" stroke="#91b8c6" strokeWidth="4">
          <path d="M80 1160 H260 M42 1210 H180 M865 1090 H1040 M930 1140 H1090" />
        </g>

        <rect x="0" y={FLOOR_SCREEN_Y + 4} width={WIDTH} height={HEIGHT - FLOOR_SCREEN_Y} fill="#dcc5a8" />
        <path d={`M0 ${FLOOR_SCREEN_Y + 4} H1080`} stroke={COLORS.ink} strokeWidth="10" />
        {Array.from({ length: 12 }, (_, index) => {
          const worldX = -18 + index * 5;
          const x = project([worldX, FLOOR_WORLD_Y, 0], cameraX, scale).x;
          return <line key={index} x1={x} y1={FLOOR_SCREEN_Y + 42} x2={x - 55} y2={HEIGHT} stroke="#c2aa8d" strokeWidth="3" opacity="0.65" />;
        })}

        <ellipse
          cx={(minX + maxX) / 2}
          cy={FLOOR_SCREEN_Y + 18}
          rx={shadowWidth / 2}
          ry={44 + impact * 22}
          fill="#172033"
          opacity={0.2 + impact * 0.12}
          filter="url(#soft-shadow)"
        />

        <SpeedLines frame={frame} root={p.root} cameraX={cameraX} scale={scale} />
        <Banana x={bananaScreen.x} y={FLOOR_SCREEN_Y - 3 - Math.sin(bananaProgress * Math.PI) * 45} rotation={bananaProgress * 300} />
        <Dust frame={frame} x={(minX + maxX) / 2} />

        <StickmanCharacter
          points={p}
          headCenter={headCenter}
          frame={frame}
          impact={impact}
          expression={impact > 0.15 ? "impact" : frame > 74 ? "worried" : "smile"}
          accent={character.accent}
          accessory={character.accessory}
        />

        {impact > 0 ? (
          <g transform={`translate(${headCenter.x + 65} ${headCenter.y - 95}) rotate(${frame * 18})`} opacity={impact}>
            <path d="M0 -34 L9 -10 L34 -10 L14 5 L22 31 L0 15 L-22 31 L-14 5 L-34 -10 L-9 -10Z" fill={COLORS.yellow} stroke={COLORS.ink} strokeWidth="7" />
          </g>
        ) : null}
      </svg>

      <div style={{ position: "absolute", top: 74, left: 66, right: 66, display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <div style={{ padding: "18px 27px", border: `5px solid ${COLORS.ink}`, borderRadius: 999, background: "rgba(255,255,255,0.86)", fontSize: 27, fontWeight: 900, letterSpacing: 1.7 }}>
          MOUVEMENT RÉEL · MOCAP
        </div>
        <div style={{ fontSize: 25, fontWeight: 800, color: COLORS.inkSoft }}>5 S · 150 IMAGES</div>
      </div>

      <div style={{ position: "absolute", top: 180, left: 74, right: 74, textAlign: "center", opacity: titleOpacity, transform: `translateY(${(1 - titleOpacity) * -25}px)` }}>
        <div style={{ fontSize: 62, fontWeight: 950, lineHeight: 1.02, letterSpacing: -2.5 }}>LE TEST SCIENTIFIQUE</div>
        <div style={{ fontSize: 34, fontWeight: 800, marginTop: 10, color: COLORS.inkSoft }}>de la peau de banane</div>
      </div>

      <div style={{ position: "absolute", left: 58, right: 58, bottom: 84, border: `7px solid ${COLORS.ink}`, borderRadius: 34, background: "rgba(255,255,255,0.94)", padding: "29px 34px 26px", boxShadow: "0 18px 0 rgba(17,24,39,0.13)" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 16, marginBottom: 15 }}>
          <span style={{ width: 18, height: 18, borderRadius: 999, background: captionAccent, border: `4px solid ${COLORS.ink}` }} />
          <span style={{ fontSize: 22, fontWeight: 950, letterSpacing: 2.2, color: COLORS.inkSoft }}>EXPÉRIENCE Nº 01</span>
        </div>
        <div style={{ fontSize: 43, fontWeight: 950, lineHeight: 1.12, letterSpacing: -1.4 }}>{caption}</div>
        <div style={{ display: "flex", gap: 9, marginTop: 23 }}>
          {mocap.metadata.checkpoints.map((checkpoint) => (
            <span key={checkpoint.index} style={{ flex: 1, height: 9, borderRadius: 999, background: frame >= checkpoint.outputFrame ? captionAccent : "#d4d8dd", border: `2px solid ${COLORS.ink}` }} />
          ))}
        </div>
      </div>
    </AbsoluteFill>
  );
};
