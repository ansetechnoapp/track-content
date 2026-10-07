import React from "react";
import { AbsoluteFill, Easing, interpolate, spring, useCurrentFrame, useVideoConfig } from "remotion";

type Point = { x: number; y: number };

type Pose = {
  head: Point;
  neck: Point;
  shoulder: Point;
  elbowL: Point;
  handL: Point;
  elbowR: Point;
  handR: Point;
  hip: Point;
  kneeL: Point;
  ankleL: Point;
  kneeR: Point;
  ankleR: Point;
  rotation: number;
  expression: "smile" | "serious" | "sleep" | "shock" | "laugh";
};

export type StickmanDemoProps = Record<string, never>;

const WIDTH = 1080;
const HEIGHT = 1920;
const FPS = 30;

const SCENES = [
  { start: 0, end: 6, label: "OBJECTIF DU JOUR", title: "Je deviens productif.", detail: "Enfin… aujourd’hui, c’est sûr.", accent: "#ffcf5c", bg: "#17152b" },
  { start: 6, end: 14, label: "ÉTAPE 01 · PLANIFIER", title: "D’abord, une petite liste.", detail: "Une toute petite liste de 47 tâches.", accent: "#6ee7b7", bg: "#102b2a" },
  { start: 14, end: 23, label: "ÉTAPE 02 · OPTIMISER", title: "Je vais optimiser mon temps.", detail: "Après cette vidéo sur l’optimisation du temps.", accent: "#8ab4ff", bg: "#12223b" },
  { start: 23, end: 32, label: "PAUSE STRATÉGIQUE", title: "Juste cinq minutes…", detail: "Le cerveau aussi a besoin d’une réunion.", accent: "#f9a8d4", bg: "#321b35" },
  { start: 32, end: 41, label: "DANS SA TÊTE", title: "Pendant ce temps, dans son imagination…", detail: "Il a déjà créé trois entreprises.", accent: "#fda4af", bg: "#321927" },
  { start: 41, end: 49, label: "RETOUR À LA RÉALITÉ", title: "17 h 03.", detail: "La productivité vient de changer de fuseau horaire.", accent: "#fbbf24", bg: "#34250f" },
  { start: 49, end: 57, label: "DERNIÈRE TENTATIVE", title: "Au moins, je range le bureau.", detail: "Le tiroir avait d’autres projets.", accent: "#67e8f9", bg: "#102c37" },
  { start: 57, end: 60, label: "BILAN", title: "Demain, je commence.", detail: "Promis. Enfin… probablement.", accent: "#c4b5fd", bg: "#211a3d" },
] as const;

const PARTICLES = Array.from({ length: 34 }, (_, index) => ({
  x: (index * 137 + 43) % WIDTH,
  y: 120 + ((index * 197 + 71) % 1560),
  size: 3 + (index % 4) * 2,
  phase: (index * 0.37) % 1,
  color: index % 3 === 0 ? "#ffffff" : index % 3 === 1 ? "#8ab4ff" : "#6ee7b7",
}));

function clamp(value: number, min = 0, max = 1): number {
  return Math.min(max, Math.max(min, value));
}

function lerp(left: number, right: number, amount: number): number {
  return left + (right - left) * amount;
}

function point(x: number, y: number): Point {
  return { x, y };
}

function line(a: Point, b: Point, key: string, color = "#f8fafc", width = 4.4): React.ReactNode {
  return <line key={key} x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={color} strokeWidth={width} strokeLinecap="round" strokeLinejoin="round" />;
}

function basePose(expression: Pose["expression"] = "smile"): Pose {
  return {
    head: point(50, 20), neck: point(50, 38), shoulder: point(50, 44),
    elbowL: point(35, 61), handL: point(28, 78), elbowR: point(65, 61), handR: point(72, 78),
    hip: point(50, 82), kneeL: point(40, 106), ankleL: point(36, 132), kneeR: point(60, 106), ankleR: point(66, 132),
    rotation: 0, expression,
  };
}

function poseForScene(sceneIndex: number, local: number, frame: number): Pose {
  const t = local / Math.max(0.01, SCENES[sceneIndex].end - SCENES[sceneIndex].start);
  const breathe = Math.sin(frame / 18) * 1.4;
  const walk = Math.sin(frame / 5.1);
  const pose = basePose(sceneIndex === 3 ? "sleep" : sceneIndex === 5 ? "shock" : sceneIndex === 4 ? "laugh" : "smile");

  if (sceneIndex === 0) {
    pose.handL = point(29, 59 + Math.sin(frame / 12) * 3);
    pose.handR = point(71, 59 - Math.sin(frame / 12) * 3);
    pose.elbowL = point(34, 49); pose.elbowR = point(66, 49);
    pose.head.y += breathe;
  }
  if (sceneIndex === 1) {
    pose.elbowL = point(32, 52); pose.handL = point(23, 66 + walk * 3);
    pose.elbowR = point(67, 55); pose.handR = point(77, 48);
    pose.kneeL = point(38 + walk * 7, 106); pose.ankleL = point(33 + walk * 10, 132);
    pose.kneeR = point(62 - walk * 7, 106); pose.ankleR = point(68 - walk * 10, 132);
    pose.head.y += breathe;
  }
  if (sceneIndex === 2) {
    pose.elbowL = point(31, 54); pose.handL = point(23, 68);
    pose.elbowR = point(64, 54); pose.handR = point(76, 70 + Math.sin(frame / 4) * 2);
    pose.head.y += breathe;
    pose.rotation = Math.sin(frame / 24) * 1.5;
  }
  if (sceneIndex === 3) {
    pose.rotation = -18 + Math.sin(frame / 18) * 2;
    pose.head = point(51, 21); pose.neck = point(51, 39); pose.shoulder = point(51, 44); pose.hip = point(48, 82);
    pose.elbowL = point(35, 56); pose.handL = point(28, 68); pose.elbowR = point(66, 58); pose.handR = point(74, 71);
    pose.kneeL = point(41, 106); pose.ankleL = point(37, 132); pose.kneeR = point(60, 106); pose.ankleR = point(67, 132);
  }
  if (sceneIndex === 4) {
    pose.head.y += Math.sin(frame / 8) * 2;
    pose.shoulder.y += Math.sin(frame / 8) * 2;
    pose.elbowL = point(26, 47 + walk * 6); pose.handL = point(17, 36 + walk * 7);
    pose.elbowR = point(73, 57 - walk * 6); pose.handR = point(85, 68 - walk * 7);
    pose.kneeL = point(35 + walk * 7, 101); pose.ankleL = point(24 + walk * 12, 127);
    pose.kneeR = point(67 - walk * 7, 108); pose.ankleR = point(79 - walk * 12, 132);
    pose.rotation = walk * 4;
  }
  if (sceneIndex === 5) {
    const shock = clamp(t * 1.5);
    pose.head.y -= shock * 3;
    pose.elbowL = point(25, 35); pose.handL = point(14, 18);
    pose.elbowR = point(75, 35); pose.handR = point(86, 18);
    pose.kneeL = point(37, 108); pose.ankleL = point(31, 133); pose.kneeR = point(63, 108); pose.ankleR = point(69, 133);
    pose.rotation = Math.sin(frame / 3) * (1 - t) * 4;
  }
  if (sceneIndex === 6) {
    pose.head.y = 27; pose.neck.y = 43; pose.shoulder.y = 48; pose.hip.y = 84;
    pose.elbowL = point(32, 69); pose.handL = point(22, 89); pose.elbowR = point(68, 65); pose.handR = point(80, 85);
    pose.kneeL = point(36, 108); pose.ankleL = point(30, 132); pose.kneeR = point(64, 108); pose.ankleR = point(72, 132);
    pose.rotation = Math.sin(frame / 14) * 2;
  }
  if (sceneIndex === 7) {
    pose.head.y = 25; pose.neck.y = 45; pose.shoulder.y = 51; pose.hip.y = 86;
    pose.elbowL = point(33, 65); pose.handL = point(23, 81); pose.elbowR = point(67, 65); pose.handR = point(77, 81);
    pose.kneeL = point(40, 108); pose.ankleL = point(35, 132); pose.kneeR = point(60, 108); pose.ankleR = point(65, 132);
    pose.rotation = Math.sin(frame / 20) * 1.2;
  }

  return pose;
}

function Stickman({ pose, x, y, scale = 1, color = "#f8fafc", accent = "#ffcf5c", opacity = 1, label }: { pose: Pose; x: number; y: number; scale?: number; color?: string; accent?: string; opacity?: number; label?: string }) {
  return <div style={{ position: "absolute", left: x, top: y, width: 360, height: 500, transform: `translate(-50%, -50%) scale(${scale}) rotate(${pose.rotation}deg)`, transformOrigin: "50% 50%", opacity, filter: "drop-shadow(0 18px 18px rgba(0,0,0,.22))" }}>
    <svg viewBox="0 0 100 140" width="360" height="500" aria-label="stickman" role="img">
      <g fill="none">
        {line(pose.shoulder, pose.elbowL, "left-upper", color, 4.7)}
        {line(pose.elbowL, pose.handL, "left-lower", color, 4.7)}
        {line(pose.shoulder, pose.elbowR, "right-upper", color, 4.7)}
        {line(pose.elbowR, pose.handR, "right-lower", color, 4.7)}
        {line(pose.hip, pose.kneeL, "left-thigh", color, 5)}
        {line(pose.kneeL, pose.ankleL, "left-shin", color, 5)}
        {line(pose.hip, pose.kneeR, "right-thigh", color, 5)}
        {line(pose.kneeR, pose.ankleR, "right-shin", color, 5)}
        {line(pose.neck, pose.hip, "body", accent, 6.2)}
        <circle cx={pose.handL.x} cy={pose.handL.y} r="2.8" fill={accent} stroke="none" />
        <circle cx={pose.handR.x} cy={pose.handR.y} r="2.8" fill={accent} stroke="none" />
        <circle cx={pose.elbowL.x} cy={pose.elbowL.y} r="2.4" fill={color} stroke="none" />
        <circle cx={pose.elbowR.x} cy={pose.elbowR.y} r="2.4" fill={color} stroke="none" />
        <circle cx={pose.kneeL.x} cy={pose.kneeL.y} r="2.6" fill={color} stroke="none" />
        <circle cx={pose.kneeR.x} cy={pose.kneeR.y} r="2.6" fill={color} stroke="none" />
        <circle cx={pose.ankleL.x} cy={pose.ankleL.y} r="2" fill={color} stroke="none" />
        <circle cx={pose.ankleR.x} cy={pose.ankleR.y} r="2" fill={color} stroke="none" />
        <path d={`M${pose.ankleL.x - 3} ${pose.ankleL.y} q-4 4 -10 3`} stroke={accent} strokeWidth="3.2" strokeLinecap="round" />
        <path d={`M${pose.ankleR.x + 3} ${pose.ankleR.y} q4 4 10 3`} stroke={accent} strokeWidth="3.2" strokeLinecap="round" />
      </g>
      <circle cx={pose.head.x} cy={pose.head.y} r="13" fill="#f4c7a1" stroke={color} strokeWidth="4.2" />
      {pose.expression === "sleep" ? <g stroke="#25213d" strokeWidth="2.2" strokeLinecap="round"><path d="M44 19 l4 2" /><path d="M56 21 l4 -2" /></g> : <g fill="#25213d"><circle cx="46" cy="20" r="1.8" /><circle cx="55" cy="20" r="1.8" /></g>}
      {pose.expression === "shock" ? <circle cx="50.5" cy="28" r="3.2" fill="none" stroke="#25213d" strokeWidth="2" /> : pose.expression === "sleep" ? <path d="M47 28 Q50 30 53 28" fill="none" stroke="#25213d" strokeWidth="1.8" strokeLinecap="round" /> : <path d="M44 26 Q50 31 56 26" fill="none" stroke="#25213d" strokeWidth="2" strokeLinecap="round" />}
      {pose.expression === "laugh" ? <path d="M43 25 Q50 34 57 25" fill="#25213d" stroke="#25213d" strokeWidth="1.8" /> : null}
    </svg>
    {label ? <div style={{ position: "absolute", zIndex: 2, top: -42, left: "50%", transform: "translateX(-50%)", whiteSpace: "nowrap", fontFamily: "Arial, sans-serif", fontSize: 16, fontWeight: 800, letterSpacing: 2, color: accent }}>{label}</div> : null}
  </div>;
}

function Background({ sceneIndex, frame }: { sceneIndex: number; frame: number }) {
  const scene = SCENES[sceneIndex];
  return <>
    <AbsoluteFill style={{ background: `radial-gradient(circle at ${35 + Math.sin(frame / 100) * 14}% ${22 + Math.cos(frame / 90) * 8}%, ${scene.bg} 0%, #080914 78%)` }} />
    <AbsoluteFill style={{ opacity: .09, backgroundImage: "linear-gradient(rgba(255,255,255,.2) 1px, transparent 1px), linear-gradient(90deg, rgba(255,255,255,.2) 1px, transparent 1px)", backgroundSize: "72px 72px", transform: `translateY(${(frame % 72) * .35}px)` }} />
    {PARTICLES.map((particle) => {
      const drift = Math.sin(frame / 32 + particle.phase * Math.PI * 2) * 18;
      const opacity = .15 + .25 * (0.5 + .5 * Math.sin(frame / 26 + particle.phase * Math.PI * 2));
      return <div key={`${particle.x}-${particle.y}`} style={{ position: "absolute", left: particle.x + drift, top: particle.y, width: particle.size, height: particle.size, borderRadius: "50%", background: particle.color, opacity }} />;
    })}
  </>;
}

function TopChrome({ sceneIndex, frame, accent }: { sceneIndex: number; frame: number; accent: string }) {
  const progress = clamp(frame / (FPS * 60));
  return <>
    <div style={{ position: "absolute", top: 72, left: 62, right: 62, display: "flex", justifyContent: "space-between", alignItems: "center", color: "rgba(255,255,255,.72)", fontFamily: "Arial, sans-serif", fontSize: 17, fontWeight: 800, letterSpacing: 3 }}>
      <span>STICKMAN LAB · 001</span><span style={{ color: accent }}>{String(sceneIndex + 1).padStart(2, "0")} / 08</span>
    </div>
    <div style={{ position: "absolute", top: 114, left: 62, right: 62, height: 5, background: "rgba(255,255,255,.14)", borderRadius: 10, overflow: "hidden" }}><div style={{ width: `${progress * 100}%`, height: "100%", background: accent, boxShadow: `0 0 16px ${accent}` }} /></div>
  </>;
}

function SpeechCard({ sceneIndex, local, accent }: { sceneIndex: number; local: number; accent: string }) {
  const scene = SCENES[sceneIndex];
  const duration = scene.end - scene.start;
  const fadeIn = spring({ frame: local * FPS, fps: FPS, config: { damping: 20, stiffness: 120, mass: .55 } });
  const fadeOut = interpolate(local, [Math.max(.1, duration - .45), duration], [1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.inOut(Easing.quad) });
  return <div style={{ position: "absolute", left: 62, right: 62, bottom: 112, padding: "20px 26px 22px", borderRadius: 24, background: "rgba(8,9,20,.76)", border: `2px solid ${accent}99`, boxShadow: `0 18px 60px rgba(0,0,0,.32), 0 0 0 8px ${accent}12`, transform: `translateY(${(1 - fadeIn) * 34}px)`, opacity: fadeIn * fadeOut, fontFamily: "Arial, sans-serif" }}>
    <div style={{ color: accent, fontSize: 16, fontWeight: 900, letterSpacing: 2.2 }}>{scene.label}</div>
    <div style={{ color: "#ffffff", fontSize: 34, lineHeight: 1.05, fontWeight: 900, marginTop: 8 }}>{scene.title}</div>
    <div style={{ color: "rgba(255,255,255,.72)", fontSize: 20, lineHeight: 1.2, marginTop: 8 }}>{scene.detail}</div>
  </div>;
}

function AnimatedFX({ sceneIndex, local, accent }: { sceneIndex: number; local: number; accent: string }) {
  const pulse = 0.7 + 0.3 * Math.sin(local * Math.PI * 4);
  if (sceneIndex === 1) return <>
    {[0, 1, 2, 3].map((index) => <div key={index} style={{ position: "absolute", left: 80 + index * 250, top: 780 - index * 26, width: 130, height: 5, borderRadius: 4, background: accent, opacity: .28 + pulse * .2, transform: `translateX(${Math.sin(local * 7 + index) * 28}px) rotate(${-7 + index * 3}deg)` }} />)}
    <div style={{ position: "absolute", left: 785, top: 390, color: accent, fontFamily: "Arial, sans-serif", fontSize: 58, fontWeight: 900, transform: `scale(${1 + Math.sin(local * 8) * .08}) rotate(8deg)` }}>+1</div>
  </>;
  if (sceneIndex === 2) return <>
    <div style={{ position: "absolute", left: 510, top: 425, width: 190, height: 190, border: `6px solid ${accent}`, borderRadius: "50%", opacity: .18 + pulse * .12, transform: `scale(${.85 + pulse * .18})` }} />
    <div style={{ position: "absolute", left: 735, top: 720, width: 190, height: 14, borderRadius: 8, background: `${accent}33`, overflow: "hidden" }}><div style={{ width: `${clamp(local / 7.5) * 100}%`, height: "100%", background: accent }} /></div>
  </>;
  if (sceneIndex === 3) return <>
    {[0, 1, 2].map((index) => <div key={index} style={{ position: "absolute", left: 545 + index * 48, top: 640 - index * 62 + Math.sin(local * 3 + index) * 10, color: accent, fontFamily: "Arial, sans-serif", fontSize: 34 + index * 8, fontWeight: 900, opacity: .35 + index * .16 }}>Z</div>)}
    <div style={{ position: "absolute", left: 390, top: 790, color: "rgba(255,255,255,.52)", fontFamily: "Arial, sans-serif", fontSize: 17, fontWeight: 800, letterSpacing: 2 }}>RESPIRATION : {Math.round(50 + pulse * 8)} BPM</div>
  </>;
  if (sceneIndex === 4) return <>
    {[0, 1, 2, 3, 4].map((index) => <div key={index} style={{ position: "absolute", left: 110 + index * 190, top: 875 + (index % 2) * 38, width: 105, height: 6, borderRadius: 4, background: accent, opacity: .35, transform: `translateX(${Math.sin(local * 8 + index) * 38}px) skewX(-24deg)` }} />)}
    <div style={{ position: "absolute", left: 412, top: 390, color: accent, fontFamily: "Arial, sans-serif", fontSize: 30, fontWeight: 900, letterSpacing: 4, transform: `rotate(${Math.sin(local * 5) * 4}deg)` }}>WOUHOU !</div>
  </>;
  if (sceneIndex === 5) return <>
    {[0, 1, 2, 3, 4, 5].map((index) => <div key={index} style={{ position: "absolute", left: 540 + Math.cos(index * Math.PI / 3) * (160 + pulse * 30), top: 960 + Math.sin(index * Math.PI / 3) * (160 + pulse * 30), width: 42, height: 7, borderRadius: 5, background: accent, opacity: .42, transform: `rotate(${index * 60}deg)` }} />)}
  </>;
  if (sceneIndex === 6) return <div style={{ position: "absolute", left: 480, top: 690, color: accent, fontFamily: "Arial, sans-serif", fontSize: 34, fontWeight: 900, transform: `scale(${1 + pulse * .1}) rotate(-4deg)` }}>CRAC !</div>;
  return null;
}

function Desk({ accent, frame, showList = false }: { accent: string; frame: number; showList?: boolean }) {
  return <svg viewBox="0 0 1080 500" width="1080" height="500" style={{ position: "absolute", left: 0, top: 880, overflow: "visible" }}>
    <ellipse cx="540" cy="385" rx="410" ry="38" fill="rgba(0,0,0,.26)" />
    <rect x="130" y="275" width="820" height="36" rx="16" fill="#4b3b66" stroke={accent} strokeWidth="3" />
    <path d="M190 312 L220 420 M890 312 L860 420" stroke="#b59ad9" strokeWidth="16" strokeLinecap="round" />
    <rect x="420" y="190" width="238" height="80" rx="12" fill="#12182d" stroke="#8ab4ff" strokeWidth="4" />
    <rect x="441" y="207" width="196" height="48" rx="6" fill="#254c68" />
    <path d="M390 276 H688" stroke="#8ab4ff" strokeWidth="8" strokeLinecap="round" />
    <rect x="742" y="221" width="64" height="55" rx="9" fill="#f9a8d4" />
    <path d="M750 216 Q774 193 798 216" fill="none" stroke="#f9a8d4" strokeWidth="7" />
    <path d="M766 205 Q774 ${190 + Math.sin(frame / 12) * 4} 782 205" stroke="#ffffff" strokeWidth="3" opacity=".55" />
    {showList ? <g transform="translate(190 90) rotate(-4)"><rect width="180" height="190" rx="12" fill="#fff7d6" /><text x="18" y="31" fill="#372c51" fontFamily="Arial" fontSize="16" fontWeight="800">MA LISTE</text>{[0, 1, 2, 3, 4].map((index) => <g key={index}><rect x="18" y={52 + index * 26} width="14" height="14" rx="3" fill={index < 2 ? accent : "none"} stroke="#372c51" strokeWidth="2" /><path d={`M42 ${62 + index * 26} H${145 - index * 9}`} stroke="#372c51" strokeWidth="5" strokeLinecap="round" opacity={index < 2 ? .45 : .9} /></g>)}</g> : null}
  </svg>;
}

function Clock({ accent, frame }: { accent: string; frame: number }) {
  const second = (frame / FPS) % 60;
  const minute = (frame / FPS / 60) % 60;
  return <div style={{ position: "absolute", left: 780, top: 510, width: 180, height: 240 }}>
    <div style={{ position: "absolute", left: 0, top: 0, width: 180, height: 180, borderRadius: "50%", background: "#fff7d6", border: `8px solid ${accent}`, boxShadow: `0 0 0 14px ${accent}22`, transform: `rotate(${Math.sin(frame / 22) * 2}deg)` }}>
      <div style={{ position: "absolute", left: 84, top: 25, width: 6, height: 62, borderRadius: 5, background: "#372c51", transformOrigin: "50% 65px", transform: `rotate(${minute * 6}deg)` }} />
      <div style={{ position: "absolute", left: 84, top: 49, width: 6, height: 54, borderRadius: 5, background: "#372c51", transformOrigin: "50% 42px", transform: `rotate(${second * 6}deg)` }} />
      <div style={{ position: "absolute", left: 75, top: 75, width: 24, height: 24, borderRadius: "50%", background: accent, border: "5px solid #372c51" }} />
    </div>
    <div style={{ position: "absolute", left: 0, right: 0, top: 208, textAlign: "center", color: "#fff", fontFamily: "Arial, sans-serif", fontWeight: 900, fontSize: 26 }}>5 MINUTES</div>
  </div>;
}

function Couch({ accent }: { accent: string }) {
  return <svg viewBox="0 0 820 430" width="820" height="430" style={{ position: "absolute", left: 120, top: 700, overflow: "visible" }}>
    <ellipse cx="410" cy="370" rx="330" ry="30" fill="rgba(0,0,0,.28)" />
    <rect x="80" y="126" width="660" height="220" rx="54" fill="#7d477d" stroke={accent} strokeWidth="5" />
    <rect x="38" y="74" width="150" height="250" rx="52" fill="#9a5b8e" stroke={accent} strokeWidth="5" />
    <rect x="630" y="74" width="150" height="250" rx="52" fill="#9a5b8e" stroke={accent} strokeWidth="5" />
    <path d="M135 155 H685 M155 222 H665" stroke="#d69ac4" strokeWidth="8" opacity=".35" strokeLinecap="round" />
    <path d="M170 346 L148 393 M650 346 L674 393" stroke="#d69ac4" strokeWidth="14" strokeLinecap="round" />
  </svg>;
}

function DreamClouds({ frame }: { frame: number }) {
  return <>{[0, 1, 2].map((index) => <div key={index} style={{ position: "absolute", left: 110 + index * 330 + Math.sin(frame / 18 + index) * 16, top: 410 + (index % 2) * 100, color: "#ffd6f5", opacity: .55, fontFamily: "Arial, sans-serif", fontWeight: 900, fontSize: 46, transform: `scale(${1 + Math.sin(frame / 15 + index) * .06})` }}>Z</div>)}</>;
}

function PaperBurst({ frame, accent }: { frame: number; accent: string }) {
  return <>{[0, 1, 2, 3, 4, 5, 6].map((index) => {
    const angle = -32 + index * 13;
    const distance = 35 + clamp((frame - 1500) / 50) * (80 + index * 12);
    const left = 540 + Math.cos((angle * Math.PI) / 180) * distance * 2.3;
    const top = 980 + Math.sin((angle * Math.PI) / 180) * distance;
    return <div key={index} style={{ position: "absolute", left, top, width: 112, height: 78, borderRadius: 8, background: index % 2 ? "#fff7d6" : "#d9f7ff", border: `3px solid ${accent}`, transform: `translate(-50%, -50%) rotate(${angle + Math.sin(frame / 7 + index) * 12}deg)`, opacity: clamp((frame - 1470) / 26), boxShadow: "0 14px 24px rgba(0,0,0,.18)" }}><div style={{ height: 5, margin: "17px 14px 8px", background: "#4d4265", borderRadius: 4 }} /><div style={{ height: 5, margin: "0 14px 8px", width: "62%", background: "#4d4265", borderRadius: 4, opacity: .55 }} /><div style={{ height: 5, margin: "0 14px", width: "75%", background: "#4d4265", borderRadius: 4, opacity: .35 }} /></div>;
  })}</>;
}

function Calendar({ accent }: { accent: string }) {
  return <div style={{ position: "absolute", left: 170, top: 510, width: 740, height: 280, borderRadius: 26, background: "#fff7d6", border: `7px solid ${accent}`, transform: "rotate(-2deg)", boxShadow: "0 22px 50px rgba(0,0,0,.25)", fontFamily: "Arial, sans-serif", color: "#342750" }}>
    <div style={{ height: 74, padding: "20px 30px", boxSizing: "border-box", background: accent, borderRadius: "17px 17px 0 0", fontSize: 28, fontWeight: 900, letterSpacing: 3 }}>CALENDRIER DE LA PRODUCTIVITÉ</div>
    <div style={{ display: "grid", gridTemplateColumns: "repeat(7, 1fr)", gap: 13, padding: 24, fontSize: 22, textAlign: "center" }}>{Array.from({ length: 14 }, (_, index) => <div key={index} style={{ padding: 8, borderRadius: 8, background: index === 12 ? "#f9a8d4" : "transparent", fontWeight: index === 12 ? 900 : 700 }}>{index === 12 ? "DEMAIN" : index + 1}</div>)}</div>
  </div>;
}

export const StickmanDemoComposition: React.FC<StickmanDemoProps> = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const time = frame / fps;
  const sceneIndex = Math.min(SCENES.length - 1, SCENES.findIndex((scene) => time >= scene.start && time < scene.end) < 0 ? 0 : SCENES.findIndex((scene) => time >= scene.start && time < scene.end));
  const scene = SCENES[sceneIndex];
  const local = time - scene.start;
  const pose = poseForScene(sceneIndex, local, frame);
  const entrance = spring({ frame: Math.max(0, frame - scene.start * fps), fps, config: { damping: 18, stiffness: 110, mass: .6 } });
  const characterX = sceneIndex === 0
    ? lerp(260, 540, clamp(entrance))
    : sceneIndex === 1
      ? interpolate(local, [0, 1.4, 5.6, 8], [-170, 440, 600, 1180], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.inOut(Easing.cubic) })
      : sceneIndex === 2
        ? 540 + Math.sin(local * 2.3) * 52
        : sceneIndex === 4
          ? interpolate(local, [0, 3.5, 8.5], [150, 900, 540], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.inOut(Easing.cubic) })
          : sceneIndex === 6
            ? 540 + Math.sin(local * 3.6) * 35
            : 540;
  const characterY = sceneIndex === 3
    ? 900 + Math.sin(local * 2.2) * 10
    : sceneIndex === 5
      ? interpolate(local, [0, .8, 1.8, 3.4, 8], [1180, 910, 1050, 970, 1020], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.out(Easing.cubic) })
      : sceneIndex === 4
        ? 1005 - Math.abs(Math.sin(local * Math.PI * 1.7)) * 70
        : 1030 + Math.sin(frame / 10) * 10;
  const characterScale = sceneIndex === 0 ? lerp(.9, 1.25, entrance) : sceneIndex === 4 ? 1.34 : sceneIndex === 5 ? 1.28 : 1.22;

  return <AbsoluteFill style={{ width: WIDTH, height: HEIGHT, overflow: "hidden", color: "white" }}>
    <Background sceneIndex={sceneIndex} frame={frame} />
    <TopChrome sceneIndex={sceneIndex} frame={frame} accent={scene.accent} />

    {sceneIndex === 0 ? <>
      <div style={{ position: "absolute", left: 64, top: 190, right: 64, fontFamily: "Arial, sans-serif", fontWeight: 900, fontSize: 76, lineHeight: .96, letterSpacing: -2 }}>NOUVELLE<br /><span style={{ color: scene.accent }}>VERSION DE MOI</span></div>
      <div style={{ position: "absolute", left: 68, top: 405, color: "rgba(255,255,255,.64)", fontFamily: "Arial, sans-serif", fontSize: 24, letterSpacing: 1 }}>Un plan simple. Une énergie immense.</div>
      <div style={{ position: "absolute", left: 170, top: 620, width: 740, height: 8, borderRadius: 10, background: `${scene.accent}44` }}><div style={{ width: `${clamp(local / 4.8) * 100}%`, height: "100%", borderRadius: 10, background: scene.accent }} /></div>
      <div style={{ position: "absolute", left: 200, top: 660, color: scene.accent, fontFamily: "Arial, sans-serif", fontSize: 22, fontWeight: 900, letterSpacing: 4 }}>MOTIVATION : 100%</div>
    </> : null}

    {sceneIndex === 1 ? <><Desk accent={scene.accent} frame={frame} showList /><div style={{ position: "absolute", left: 765, top: 455, padding: "16px 22px", borderRadius: 16, background: "#fff7d6", color: "#342750", fontFamily: "Arial, sans-serif", fontSize: 20, fontWeight: 900, transform: `rotate(6deg)` }}>TÂCHE 1 / 47</div></> : null}
    {sceneIndex === 2 ? <><Desk accent={scene.accent} frame={frame} /><div style={{ position: "absolute", left: 120, top: 550, width: 310, height: 220, borderRadius: 24, padding: 24, boxSizing: "border-box", background: "#e7f0ff", color: "#1b2c55", fontFamily: "Arial, sans-serif", transform: "rotate(-5deg)", boxShadow: "0 18px 34px rgba(0,0,0,.2)" }}><div style={{ fontSize: 17, fontWeight: 900, letterSpacing: 2 }}>VIDÉO UTILE</div><div style={{ marginTop: 22, fontSize: 30, fontWeight: 900, lineHeight: 1.05 }}>Comment gagner du temps</div><div style={{ marginTop: 18, color: "#4e6797", fontWeight: 700 }}>Durée · 47 minutes</div></div><div style={{ position: "absolute", left: 625, top: 500, fontFamily: "Arial, sans-serif", fontSize: 108, fontWeight: 900, color: scene.accent, transform: `rotate(${-10 + Math.sin(frame / 16) * 3}deg)` }}>▶</div></> : null}
    {sceneIndex === 3 ? <><Couch accent={scene.accent} /><Clock accent={scene.accent} frame={frame} /><div style={{ position: "absolute", left: 155, top: 530, fontFamily: "Arial, sans-serif", fontSize: 24, fontWeight: 900, color: scene.accent, letterSpacing: 3 }}>MODE ÉCONOMIE D’ÉNERGIE</div></> : null}
    {sceneIndex === 4 ? <><DreamClouds frame={frame} /><div style={{ position: "absolute", left: 110, top: 510, color: scene.accent, fontFamily: "Arial, sans-serif", fontSize: 22, fontWeight: 900, letterSpacing: 3 }}>DANS LE MULTIVERS PRODUCTIF</div><div style={{ position: "absolute", left: 140, top: 835, width: 800, height: 18, borderRadius: 20, background: `${scene.accent}55`, boxShadow: `0 0 30px ${scene.accent}` }} /><div style={{ position: "absolute", left: 175, top: 790, color: "rgba(255,255,255,.7)", fontFamily: "Arial, sans-serif", fontSize: 18, fontWeight: 800, letterSpacing: 2 }}>PDG · SPORTIF · CHEF · ASTRONAUTE</div></> : null}
    {sceneIndex === 5 ? <><div style={{ position: "absolute", left: 125, top: 500, width: 830, height: 340, borderRadius: 36, background: "#15182b", border: `5px solid ${scene.accent}`, boxShadow: "0 24px 50px rgba(0,0,0,.3)" }}><div style={{ textAlign: "center", marginTop: 48, color: scene.accent, fontFamily: "Arial, sans-serif", fontSize: 24, fontWeight: 900, letterSpacing: 4 }}>HEURE OFFICIELLE</div><div style={{ textAlign: "center", marginTop: 12, color: "#fff", fontFamily: "Arial, sans-serif", fontSize: 132, fontWeight: 900, letterSpacing: -5 }}>17:03</div><div style={{ textAlign: "center", color: "rgba(255,255,255,.6)", fontFamily: "Arial, sans-serif", fontSize: 20, fontWeight: 800 }}>La journée reste techniquement ouverte.</div></div><div style={{ position: "absolute", left: 450, top: 890, padding: "10px 18px", borderRadius: 14, background: "#fff7d6", border: `3px solid ${scene.accent}`, color: "#342750", fontFamily: "Arial, sans-serif", fontSize: 24, fontWeight: 900 }}>OUPS.</div></> : null}
    {sceneIndex === 6 ? <><Desk accent={scene.accent} frame={frame} /><div style={{ position: "absolute", left: 720, top: 590, width: 230, height: 180, borderRadius: 18, background: "#243a4a", border: `5px solid ${scene.accent}`, boxShadow: "0 18px 28px rgba(0,0,0,.28)" }}><div style={{ margin: 22, color: scene.accent, fontFamily: "Arial, sans-serif", fontWeight: 900, fontSize: 20, letterSpacing: 2 }}>TIROIR</div><div style={{ margin: "0 22px", color: "#fff", fontFamily: "Arial, sans-serif", fontWeight: 700, fontSize: 22 }}>NE PAS OUVRIR</div></div><PaperBurst frame={frame} accent={scene.accent} /></> : null}
    {sceneIndex === 7 ? <><Calendar accent={scene.accent} /><div style={{ position: "absolute", left: 210, top: 845, width: 660, height: 150, borderRadius: 72, background: "#5f4c88", border: `5px solid ${scene.accent}`, boxShadow: "0 24px 50px rgba(0,0,0,.3)" }} /><div style={{ position: "absolute", left: 470, top: 830, width: 140, height: 140, borderRadius: "50%", background: "#f4c7a1", border: "5px solid #f8fafc" }}><div style={{ position: "absolute", left: 35, top: 50, width: 13, height: 4, borderRadius: 5, background: "#30254c" }} /><div style={{ position: "absolute", left: 90, top: 50, width: 13, height: 4, borderRadius: 5, background: "#30254c" }} /><div style={{ position: "absolute", left: 60, top: 82, width: 24, height: 5, borderRadius: 5, background: "#30254c" }} /></div><div style={{ position: "absolute", left: 370, top: 1020, color: scene.accent, fontFamily: "Arial, sans-serif", fontSize: 20, fontWeight: 900, letterSpacing: 3 }}>À SUIVRE…</div></> : null}

    <AnimatedFX sceneIndex={sceneIndex} local={local} accent={scene.accent} />
    {sceneIndex !== 7 ? <Stickman pose={pose} x={characterX} y={characterY} scale={characterScale} accent={scene.accent} label={sceneIndex === 4 ? "MOI · VERSION HÉROÏQUE" : undefined} /> : null}
    {sceneIndex === 4 ? <><Stickman pose={poseForScene(4, local + 1, frame + 10)} x={260} y={1015} scale={.55} accent={scene.accent} opacity={.25} /><Stickman pose={poseForScene(4, local + 2, frame + 20)} x={820} y={1015} scale={.55} accent={scene.accent} opacity={.25} /></> : null}
    {sceneIndex === 6 ? <div style={{ position: "absolute", left: 335, top: 920, color: scene.accent, fontFamily: "Arial, sans-serif", fontWeight: 900, fontSize: 28, transform: `rotate(${-8 + Math.sin(frame / 10) * 4}deg)` }}>MISSION : SURVIVRE AU RANGEMENT</div> : null}

    <SpeechCard sceneIndex={sceneIndex} local={local} accent={scene.accent} />
    <div style={{ position: "absolute", left: 62, bottom: 66, color: "rgba(255,255,255,.78)", fontFamily: "Arial, sans-serif", fontSize: 15, fontWeight: 800, letterSpacing: 2 }}>PROTOYPE AUTOMATISÉ · ANIMATION VECTORIELLE · 60 S</div>
  </AbsoluteFill>;
};
