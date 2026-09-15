import React from "react";

export type CharacterPoint = { x: number; y: number; depth: number };

export type StickmanCharacterProps = {
  points: Record<string, CharacterPoint>;
  headCenter: CharacterPoint;
  expression: "smile" | "worried" | "impact";
  impact: number;
  frame: number;
  accent?: string;
  accessory?: "scarf" | "tie" | "none";
};

const INK = "#111111";
const SKIN = "#fff8ee";
const NEAR = "#171717";
const FAR = "#4b5563";

function segmentAngle(a: CharacterPoint, b: CharacterPoint): number {
  return Math.atan2(b.y - a.y, b.x - a.x) * 180 / Math.PI;
}

function Capsule({ a, b, color, width }: { a: CharacterPoint; b: CharacterPoint; color: string; width: number }) {
  return (
    <g>
      <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={INK} strokeWidth={width + 15} strokeLinecap="round" strokeLinejoin="round" />
      <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={color} strokeWidth={width} strokeLinecap="round" strokeLinejoin="round" />
    </g>
  );
}

function Hand({ point, direction, color }: { point: CharacterPoint; direction: number; color: string }) {
  const spread = direction > 0 ? 1 : -1;
  return (
    <g transform={`translate(${point.x} ${point.y}) rotate(${direction})`}>
      <circle r="16" fill={SKIN} stroke={INK} strokeWidth="9" />
      {[[-12, -10], [-16, 0], [-12, 10]].map(([x, y], index) => (
        <line key={index} x1="0" y1="0" x2={x * spread} y2={y} stroke={color} strokeWidth="7" strokeLinecap="round" />
      ))}
    </g>
  );
}

function Foot({ point, angle, color }: { point: CharacterPoint; angle: number; color: string }) {
  return (
    <ellipse cx={point.x + Math.cos(angle * Math.PI / 180) * 15} cy={point.y + Math.sin(angle * Math.PI / 180) * 15} rx="43" ry="17" transform={`rotate(${angle} ${point.x} ${point.y})`} fill={color} stroke={INK} strokeWidth="10" />
  );
}

function Face({ center, expression }: { center: CharacterPoint; expression: StickmanCharacterProps["expression"] }) {
  const mouth = expression === "impact" ? "M-28 25 Q0 3 28 25" : expression === "worried" ? "M-22 27 Q0 13 22 27" : "M-25 17 Q0 40 25 17";
  return (
    <g transform={`translate(${center.x} ${center.y})`}>
      <circle r="70" fill={SKIN} stroke={INK} strokeWidth="14" />
      <path d="M-42 -31 Q-24 -43 -8 -34" fill="none" stroke={INK} strokeWidth="8" strokeLinecap="round" />
      <path d="M8 -34 Q25 -43 42 -31" fill="none" stroke={INK} strokeWidth="8" strokeLinecap="round" />
      <ellipse cx="-25" cy="-8" rx="11" ry="17" fill={INK} />
      <ellipse cx="25" cy="-8" rx="11" ry="17" fill={INK} />
      <path d={mouth} fill="none" stroke={INK} strokeWidth="9" strokeLinecap="round" />
      <path d="M-40 -67 Q-35 -91 -20 -97 M-13 -69 Q-5 -94 13 -101 M15 -69 Q30 -91 42 -94" fill="none" stroke={INK} strokeWidth="9" strokeLinecap="round" />
    </g>
  );
}

function AccentAccessory({ points, accent, accessory }: Pick<StickmanCharacterProps, "points" | "accent" | "accessory">) {
  if (accessory === "none") return null;
  const upper = points.upperback;
  const thorax = points.thorax;
  const lower = points.lowerback;
  if (!upper || !thorax || !lower) return null;
  if (accessory === "tie") {
    return (
      <path d={`M${thorax.x - 10} ${thorax.y + 4} L${thorax.x + 12} ${thorax.y + 8} L${lower.x + 7} ${lower.y + 72} L${lower.x - 11} ${lower.y + 72}Z`} fill={accent} stroke={INK} strokeWidth="6" strokeLinejoin="round" />
    );
  }
  return (
    <path d={`M${upper.x - 33} ${upper.y - 25} L${thorax.x + 18} ${thorax.y + 16} L${lower.x + 39} ${lower.y + 33}`} fill="none" stroke={accent} strokeWidth="17" strokeLinecap="round" />
  );
}

export const StickmanCharacter: React.FC<StickmanCharacterProps> = ({
  points,
  headCenter,
  expression,
  impact,
  frame,
  accent = "#ffc928",
  accessory = "scarf",
}) => {
  const nearHandDirection = segmentAngle(points.lradius, points.lwrist);
  const farHandDirection = segmentAngle(points.rradius, points.rwrist);
  const nearFootAngle = segmentAngle(points.ltibia, points.lfoot);
  const farFootAngle = segmentAngle(points.rtibia, points.rfoot);
  const pulse = Math.sin(frame / 3) * impact * 5;

  return (
    <g transform={`translate(0 ${pulse})`}>
      {/* Far side: deliberately quieter so the silhouette reads during motion. */}
      <Capsule a={points.root} b={points.rhipjoint} color={FAR} width={31} />
      <Capsule a={points.rhipjoint} b={points.rfemur} color={FAR} width={37} />
      <Capsule a={points.rfemur} b={points.rtibia} color={FAR} width={32} />
      <Capsule a={points.rtibia} b={points.rfoot} color={FAR} width={26} />
      <Capsule a={points.rfoot} b={points.rtoes} color={FAR} width={22} />
      <Capsule a={points.thorax} b={points.rclavicle} color={FAR} width={29} />
      <Capsule a={points.rclavicle} b={points.rhumerus} color={FAR} width={33} />
      <Capsule a={points.rhumerus} b={points.rradius} color={FAR} width={27} />
      <Capsule a={points.rradius} b={points.rwrist} color={FAR} width={23} />
      <Capsule a={points.rwrist} b={points.rhand} color={FAR} width={19} />

      {/* Torso: rounded silhouette inspired by the simple solid references. */}
      <Capsule a={points.root} b={points.lowerback} color={NEAR} width={74} />
      <Capsule a={points.lowerback} b={points.upperback} color={NEAR} width={80} />
      <Capsule a={points.upperback} b={points.thorax} color={NEAR} width={84} />
      <Capsule a={points.thorax} b={points.lowerneck} color={NEAR} width={57} />
      <Capsule a={points.lowerneck} b={points.upperneck} color={NEAR} width={42} />
      <AccentAccessory points={points} accent={accent} accessory={accessory} />

      {/* Near side: slightly warmer black to keep the limbs readable on dark scenes. */}
      <Capsule a={points.root} b={points.lhipjoint} color={NEAR} width={33} />
      <Capsule a={points.lhipjoint} b={points.lfemur} color={NEAR} width={40} />
      <Capsule a={points.lfemur} b={points.ltibia} color={NEAR} width={34} />
      <Capsule a={points.ltibia} b={points.lfoot} color={NEAR} width={28} />
      <Capsule a={points.lfoot} b={points.ltoes} color={NEAR} width={23} />
      <Capsule a={points.thorax} b={points.lclavicle} color={NEAR} width={31} />
      <Capsule a={points.lclavicle} b={points.lhumerus} color={NEAR} width={36} />
      <Capsule a={points.lhumerus} b={points.lradius} color={NEAR} width={30} />
      <Capsule a={points.lradius} b={points.lwrist} color={NEAR} width={25} />
      <Capsule a={points.lwrist} b={points.lhand} color={NEAR} width={21} />

      <Foot point={points.ltoes} angle={nearFootAngle} color={NEAR} />
      <Foot point={points.rtoes} angle={farFootAngle} color={FAR} />
      <Hand point={points.lhand} direction={nearHandDirection} color={NEAR} />
      <Hand point={points.rhand} direction={farHandDirection} color={FAR} />
      <Face center={headCenter} expression={expression} />
    </g>
  );
};
