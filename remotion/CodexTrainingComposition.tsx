import React from "react";
import {
  AbsoluteFill,
  Audio,
  Sequence,
  interpolate,
  spring,
  staticFile,
  useCurrentFrame,
  useVideoConfig,
} from "remotion";

const FPS = 30;
const SCENE_FRAMES = [240, 240, 240, 240, 240, 240, 240, 120];
const SCENES = [
  {
    title: "Un projet\nqui bloque ?",
    kicker: "DÉMARRE AVEC UN OBJECTIF",
    caption: "Une tâche bloque ton projet ? Codex explore le code, propose des changements concrets et t’aide à avancer.",
    accent: "#55E6D2",
    kind: "hook",
  },
  {
    title: "Ouvre le bon projet",
    kicker: "DONNE LE BON CONTEXTE",
    caption: "Ouvre d’abord le bon projet ou dossier. Ajoute le contexte utile et indique où Codex doit concentrer ses recherches.",
    accent: "#A792FF",
    kind: "context",
  },
  {
    title: "Explique ce que tu veux",
    kicker: "OBJECTIF · CONTEXTE · LIMITES",
    caption: "Décris le résultat attendu, le problème rencontré et les limites à respecter. Ajoute un exemple ou le fichier utile.",
    accent: "#D8FF5C",
    kind: "prompt",
  },
  {
    title: "Planifie avant d’agir",
    kicker: "POUR LES TÂCHES COMPLEXES",
    caption: "Pour une tâche complexe, demande un plan. Relis les étapes, ajuste le périmètre, puis lance le travail.",
    accent: "#55E6D2",
    kind: "plan",
  },
  {
    title: "Examine, puis avance",
    kicker: "UN OBJECTIF À LA FOIS",
    caption: "Codex examine les fichiers concernés et prépare les changements selon tes consignes. Tu peux demander une proposition sans modification.",
    accent: "#FF9777",
    kind: "work",
  },
  {
    title: "Ajuste avec précision",
    kicker: "GUIDE LA PROCHAINE ÉTAPE",
    caption: "Pour corriger le résultat, précise quoi changer, quoi conserver et ce qu’il faut ignorer. Une correction ciblée suffit.",
    accent: "#A792FF",
    kind: "adjust",
  },
  {
    title: "Relis les changements",
    kicker: "GARDE UN ŒIL SUR LE RÉSULTAT",
    caption: "Parcours le résumé et le diff. Vérifie les fichiers modifiés, puis demande une explication sur les points importants.",
    accent: "#D8FF5C",
    kind: "review",
  },
  {
    title: "Tu gardes la main",
    kicker: "VÉRIFIE · DÉCIDE · AJUSTE",
    caption: "Vérifie, décide, ajuste. Tu gardes la main.",
    accent: "#55E6D2",
    kind: "close",
  },
] as const;

type SceneKind = (typeof SCENES)[number]["kind"];

const COLORS = {
  ink: "#0A1020",
  card: "#111A2D",
  card2: "#17233A",
  white: "#F4F6FC",
  soft: "#9EABC4",
  line: "rgba(222,232,255,0.14)",
  green: "#73E5A3",
  red: "#FF7F8C",
};

function reveal(frame: number, delay = 0, fps = FPS) {
  const value = spring({
    fps,
    frame: Math.max(0, frame - delay),
    config: { damping: 17, stiffness: 125, mass: 0.8 },
  });
  return {
    opacity: interpolate(value, [0, 1], [0.15, 1]),
    transform: `translateY(${interpolate(value, [0, 1], [42, 0])}px) scale(${interpolate(value, [0, 1], [0.94, 1])})`,
  } as React.CSSProperties;
}

function Card({
  children,
  accent = "#55E6D2",
  style,
  className,
}: {
  children: React.ReactNode;
  accent?: string;
  style?: React.CSSProperties;
  className?: string;
}) {
  return (
    <div
      className={className}
      style={{
        position: "absolute",
        borderRadius: 27,
        border: `1px solid ${COLORS.line}`,
        background: "linear-gradient(150deg, rgba(27,40,65,0.97), rgba(16,25,43,0.97))",
        boxShadow: "0 24px 70px rgba(0,0,0,0.28)",
        overflow: "hidden",
        ...style,
      }}
    >
      <div style={{ position: "absolute", left: 0, top: 0, bottom: 0, width: 6, background: accent }} />
      {children}
    </div>
  );
}

function Label({ children, color = COLORS.soft }: { children: React.ReactNode; color?: string }) {
  return <div style={{ color, fontSize: 24, letterSpacing: 2.6, fontWeight: 800 }}>{children}</div>;
}

function ProgressBar({ index, frame, duration, accent }: { index: number; frame: number; duration: number; accent: string }) {
  const percent = ((index + Math.min(frame, duration) / duration) / SCENES.length) * 100;
  return (
    <div style={{ position: "absolute", left: 65, right: 65, top: 147, height: 8, borderRadius: 8, background: "rgba(220,232,255,0.12)" }}>
      <div style={{ width: `${percent}%`, height: "100%", borderRadius: 8, background: `linear-gradient(90deg, ${accent}, #D8FF5C)`, boxShadow: `0 0 24px ${accent}88` }} />
      <div style={{ position: "absolute", left: `${percent}%`, top: "50%", width: 18, height: 18, borderRadius: 20, background: COLORS.white, border: `4px solid ${accent}`, transform: "translate(-50%,-50%)", boxShadow: `0 0 22px ${accent}` }} />
    </div>
  );
}

function BrowserFrame({ children, style }: { children: React.ReactNode; style?: React.CSSProperties }) {
  return (
    <div style={{ position: "absolute", borderRadius: 28, border: `1px solid ${COLORS.line}`, background: "#0F1728", boxShadow: "0 30px 90px rgba(0,0,0,.35)", overflow: "hidden", ...style }}>
      <div style={{ height: 66, display: "flex", alignItems: "center", gap: 11, padding: "0 24px", borderBottom: `1px solid ${COLORS.line}`, background: "rgba(255,255,255,.035)" }}>
        {["#FF807F", "#FFC861", "#61DCA5"].map((color) => <div key={color} style={{ width: 12, height: 12, borderRadius: 12, background: color }} />)}
        <div style={{ marginLeft: "auto", color: COLORS.soft, fontSize: 17, fontWeight: 800, letterSpacing: 2 }}>ILLUSTRATION</div>
      </div>
      {children}
    </div>
  );
}

function HookArt({ frame, accent }: { frame: number; accent: string }) {
  const fileCards = [
    { name: "src/app.tsx", x: 77, y: 123, delay: 8, tint: "#A792FF" },
    { name: "tests/ui.test.ts", x: 586, y: 88, delay: 18, tint: "#D8FF5C" },
    { name: "README.md", x: 110, y: 526, delay: 28, tint: "#FF9777" },
    { name: "styles.css", x: 630, y: 486, delay: 37, tint: "#55E6D2" },
  ];
  const pulse = 1 + Math.sin(frame / 8) * 0.035;
  return (
    <>
      <div style={{ position: "absolute", left: 312, top: 182, width: 395, height: 395, borderRadius: 400, border: `2px solid ${accent}55`, transform: `scale(${pulse})`, boxShadow: `0 0 90px ${accent}20` }} />
      <div style={{ position: "absolute", left: 363, top: 232, width: 294, height: 294, borderRadius: 300, border: `2px dashed ${accent}99`, transform: `rotate(${frame * 0.24}deg)` }} />
      {fileCards.map((file, i) => (
        <Card key={file.name} accent={file.tint} style={{ ...reveal(frame, file.delay), left: file.x, top: file.y, width: 330, height: 122, padding: "29px 30px 20px 38px", boxSizing: "border-box", transform: `${reveal(frame, file.delay).transform} rotate(${i % 2 ? 3 : -3}deg)` }}>
          <div style={{ display: "flex", alignItems: "center", gap: 14 }}>
            <div style={{ width: 42, height: 50, borderRadius: 10, border: `2px solid ${file.tint}`, color: file.tint, display: "grid", placeItems: "center", fontSize: 20, fontWeight: 900 }}>▤</div>
            <div style={{ color: COLORS.white, fontWeight: 750, fontSize: 24 }}>{file.name}</div>
          </div>
        </Card>
      ))}
      <Card accent={accent} style={{ ...reveal(frame, 14), left: 340, top: 278, width: 345, height: 235, padding: "34px 28px 24px 39px", boxSizing: "border-box", borderColor: `${accent}88`, background: "linear-gradient(145deg,#172C41,#102033)" }}>
        <Label color={accent}>OBJECTIF</Label>
        <div style={{ color: COLORS.white, fontSize: 36, lineHeight: 1.12, fontWeight: 850, marginTop: 23 }}>Faire avancer<br />le projet</div>
        <div style={{ position: "absolute", right: 26, bottom: 23, width: 46, height: 46, borderRadius: 50, background: accent, color: COLORS.ink, fontSize: 28, display: "grid", placeItems: "center", fontWeight: 900 }}>↗</div>
      </Card>
    </>
  );
}

function ContextArt({ frame, accent }: { frame: number; accent: string }) {
  const files = ["src/", "app/page.tsx", "components/", "button.tsx", "package.json"];
  // Conserver le texte affiché tel quel sans déclencher un faux positif du lint sur les hooks React.
  const codeLines = ["export function SearchPanel() {", "  const [query, setQuery] = use" + "State(\"\");", "  return <Panel title=\"Projects\">", "    <ProjectList filter={query} />", "  </Panel>;", "}"];
  const selected = Math.floor(frame / 38) % files.length;
  return (
    <BrowserFrame style={{ ...reveal(frame, 8), left: 62, top: 84, width: 956, height: 670 }}>
      <div style={{ display: "flex", height: 604 }}>
        <div style={{ width: 338, padding: 22, borderRight: `1px solid ${COLORS.line}` }}>
          <div style={{ color: COLORS.soft, fontSize: 22, fontWeight: 800, margin: "4px 0 16px 5px" }}>PROJET OUVERT</div>
          {files.map((file, i) => (
            <div key={file} style={{ height: 68, borderRadius: 14, display: "flex", alignItems: "center", padding: "0 15px", marginBottom: 6, background: selected === i ? `${accent}25` : "transparent", border: selected === i ? `1px solid ${accent}77` : "1px solid transparent", color: selected === i ? COLORS.white : COLORS.soft, fontSize: 22, fontWeight: selected === i ? 800 : 600 }}>
              <span style={{ color: selected === i ? accent : "#687793", marginRight: 13 }}>{i === 0 || i === 2 ? "▸" : "▤"}</span>{file}
            </div>
          ))}
        </div>
        <div style={{ flex: 1, padding: "25px 24px" }}>
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 25 }}>
            <div style={{ color: COLORS.white, fontSize: 24, fontWeight: 800 }}>app/page.tsx</div>
            <div style={{ borderRadius: 30, padding: "9px 15px", background: `${accent}20`, color: accent, fontSize: 16, fontWeight: 850, letterSpacing: 1.3 }}>DOSSIER SÉLECTIONNÉ</div>
          </div>
          {codeLines.map((line, i) => <div key={line} style={{ display: "flex", gap: 19, height: 62, alignItems: "center", borderBottom: `1px solid rgba(255,255,255,.035)`, color: i === selected % codeLines.length ? accent : "#B4C0D7", fontFamily: "Consolas, monospace", fontSize: 20 }}><span style={{ width: 25, color: "#61708C", textAlign: "right" }}>{i + 1}</span>{line}</div>)}
        </div>
      </div>
      <div style={{ position: "absolute", left: 33, bottom: -79, color: COLORS.soft, fontSize: 22 }}>Le dossier donne à Codex un point de départ clair.</div>
    </BrowserFrame>
  );
}

function PromptArt({ frame, accent }: { frame: number; accent: string }) {
  const cards = [
    { title: "OBJECTIF", text: "Ajouter une recherche", color: "#55E6D2", x: 57, delay: 5 },
    { title: "CONTEXTE", text: "Dans la liste des projets", color: "#A792FF", x: 370, delay: 17 },
    { title: "LIMITES", text: "Garder le style existant", color: "#D8FF5C", x: 683, delay: 29 },
  ];
  const cursor = interpolate(frame, [30, 130], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  return (
    <>
      {cards.map((card) => (
        <Card key={card.title} accent={card.color} style={{ ...reveal(frame, card.delay), left: card.x, top: 100, width: 290, height: 202, padding: "28px 25px 20px 34px", boxSizing: "border-box" }}>
          <Label color={card.color}>{card.title}</Label>
          <div style={{ color: COLORS.white, fontSize: 28, fontWeight: 800, lineHeight: 1.18, marginTop: 19 }}>{card.text}</div>
        </Card>
      ))}
      <div style={{ position: "absolute", left: 195, top: 331, width: 690, height: 113, borderTop: `3px solid ${accent}66`, borderLeft: `3px solid ${accent}66`, borderRight: `3px solid ${accent}66`, borderRadius: "28px 28px 0 0" }} />
      <Card accent={accent} style={{ ...reveal(frame, 39), left: 115, top: 451, width: 850, height: 258, padding: "29px 33px 25px 42px", boxSizing: "border-box", borderColor: `${accent}77` }}>
        <Label color={accent}>TA DEMANDE</Label>
        <div style={{ color: COLORS.white, fontSize: 34, fontWeight: 700, lineHeight: 1.32, marginTop: 21 }}>
          Ajoute une recherche à la liste des projets.<br />
          <span style={{ color: "#C2CEE2" }}>Garde le style déjà en place.</span>
          <span style={{ color: accent, opacity: cursor > 0.2 ? 1 : 0 }}> ▍</span>
        </div>
      </Card>
      <div style={{ position: "absolute", left: 440, top: 722, display: "flex", alignItems: "center", gap: 14, color: COLORS.soft, fontSize: 20, fontWeight: 750 }}><span style={{ color: accent, fontSize: 32 }}>✦</span> Une demande précise réduit les allers-retours.</div>
    </>
  );
}

function PlanArt({ frame, accent }: { frame: number; accent: string }) {
  const steps = ["Comprendre le besoin", "Repérer les fichiers", "Proposer les étapes"];
  const complete = Math.max(0, Math.min(3, Math.floor((frame - 26) / 47) + 1));
  return (
    <>
      <div style={{ position: "absolute", left: 78, top: 52, width: 287, height: 100, borderRadius: 28, border: `1px solid ${accent}77`, background: `${accent}18`, display: "flex", alignItems: "center", justifyContent: "center", color: accent, fontFamily: "Consolas, monospace", fontSize: 36, fontWeight: 900, ...reveal(frame, 6) }}>/plan <span style={{ color: COLORS.white, marginLeft: 8 }}>↵</span></div>
      <div style={{ position: "absolute", left: 222, top: 183, width: 4, height: 425, background: `linear-gradient(${accent},rgba(85,230,210,.08))` }} />
      {steps.map((step, i) => {
        const done = complete > i;
        return (
          <Card key={step} accent={done ? accent : "#667490"} style={{ ...reveal(frame, 16 + i * 18), left: 98, top: 184 + i * 171, width: 876, height: 132, padding: "24px 30px 20px 79px", boxSizing: "border-box", borderColor: done ? `${accent}70` : COLORS.line }}>
            <div style={{ position: "absolute", left: -1, top: 33, width: 62, height: 62, borderRadius: 60, display: "grid", placeItems: "center", background: done ? accent : "#202D47", color: done ? COLORS.ink : COLORS.soft, fontSize: 25, fontWeight: 900, border: `4px solid #10182A` }}>{done ? "✓" : `0${i + 1}`}</div>
            <Label color={done ? accent : COLORS.soft}>ÉTAPE 0{i + 1}</Label>
            <div style={{ marginTop: 10, color: COLORS.white, fontSize: 30, fontWeight: 800 }}>{step}</div>
            {done && <div style={{ position: "absolute", right: 28, top: 53, color: accent, fontSize: 20, fontWeight: 800 }}>PRÊTE</div>}
          </Card>
        );
      })}
      <div style={{ position: "absolute", right: 93, top: 688, color: COLORS.soft, fontSize: 20, fontWeight: 750 }}>Tu peux corriger le plan avant de continuer.</div>
    </>
  );
}

function WorkArt({ frame, accent }: { frame: number; accent: string }) {
  const files = ["app/page.tsx", "components/list.tsx", "styles.css"];
  const chosen = Math.floor(frame / 41) % files.length;
  return (
    <>
      <Card accent={accent} style={{ ...reveal(frame, 9), left: 45, top: 132, width: 390, height: 412, padding: "28px 22px 20px 35px", boxSizing: "border-box" }}>
        <Label color={accent}>FICHIERS CONCERNÉS</Label>
        {files.map((file, i) => <div key={file} style={{ height: 72, marginTop: 15, borderRadius: 16, display: "flex", alignItems: "center", padding: "0 16px", background: chosen === i ? `${accent}22` : "rgba(255,255,255,.025)", color: chosen === i ? COLORS.white : COLORS.soft, border: chosen === i ? `1px solid ${accent}66` : `1px solid ${COLORS.line}`, fontSize: 20, fontWeight: 750 }}><span style={{ color: chosen === i ? accent : "#667490", marginRight: 12 }}>▤</span>{file}</div>)}
      </Card>
      <div style={{ position: "absolute", left: 434, top: 330, color: accent, fontSize: 50, fontWeight: 900, ...reveal(frame, 28) }}>→</div>
      <Card accent={COLORS.green} style={{ ...reveal(frame, 31), left: 510, top: 77, width: 523, height: 534, padding: "30px 27px 25px 40px", boxSizing: "border-box" }}>
        <Label color={COLORS.green}>PROPOSITION DE CHANGEMENT</Label>
        <div style={{ color: COLORS.soft, fontFamily: "Consolas, monospace", fontSize: 19, lineHeight: 1.8, marginTop: 23 }}>
          <div style={{ color: COLORS.red }}>− const items = projects;</div>
          <div style={{ color: COLORS.green }}>+ const visible = projects.filter(...);</div>
          <div style={{ color: COLORS.soft }}>  return visible.map(project =&gt;</div>
          <div style={{ color: COLORS.green }}>+   &lt;ProjectCard key=... /&gt;</div>
          <div style={{ color: COLORS.soft }}>  );</div>
        </div>
        <div style={{ position: "absolute", left: 41, right: 25, bottom: 24, height: 65, borderRadius: 16, background: `${COLORS.green}17`, display: "flex", alignItems: "center", paddingLeft: 19, color: COLORS.green, fontSize: 19, fontWeight: 850 }}>Résumé clair · fichiers visibles</div>
      </Card>
      <div style={{ position: "absolute", left: 181, top: 593, width: 710, textAlign: "center", color: COLORS.white, fontSize: 26, fontWeight: 850 }}>Les propositions restent lisibles et à relire.</div>
    </>
  );
}

function AdjustArt({ frame, accent }: { frame: number; accent: string }) {
  const orbit = frame * 0.38;
  return (
    <>
      <div style={{ position: "absolute", left: 310, top: 155, width: 455, height: 455, borderRadius: 500, border: `2px dashed ${accent}77`, transform: `rotate(${orbit}deg)` }} />
      <div style={{ position: "absolute", left: 459, top: 17, width: 156, height: 156, borderRadius: 160, display: "grid", placeItems: "center", background: accent, color: COLORS.ink, fontSize: 69, fontWeight: 900, boxShadow: `0 0 70px ${accent}66` }}>↻</div>
      <Card accent={accent} style={{ ...reveal(frame, 7), left: 67, top: 113, width: 590, height: 207, padding: "27px 25px 20px 39px", boxSizing: "border-box" }}>
        <Label color={accent}>CORRECTION CIBLÉE</Label>
        <div style={{ color: COLORS.white, fontSize: 30, fontWeight: 800, lineHeight: 1.2, marginTop: 21 }}>Réduis la taille du titre.</div>
        <div style={{ color: COLORS.soft, fontSize: 22, marginTop: 11 }}>Change une chose à la fois.</div>
      </Card>
      <Card accent="#D8FF5C" style={{ ...reveal(frame, 20), left: 430, top: 319, width: 564, height: 203, padding: "27px 22px 20px 39px", boxSizing: "border-box" }}>
        <Label color="#D8FF5C">À CONSERVER</Label>
        <div style={{ color: COLORS.white, fontSize: 29, fontWeight: 800, lineHeight: 1.2, marginTop: 21 }}>Garde la recherche telle quelle.</div>
        <div style={{ color: COLORS.soft, fontSize: 22, marginTop: 11 }}>Le comportement fonctionne déjà.</div>
      </Card>
      <div style={{ position: "absolute", left: 267, top: 580, width: 546, height: 76, borderRadius: 70, display: "flex", alignItems: "center", justifyContent: "center", gap: 16, background: `${accent}18`, border: `1px solid ${accent}55`, color: COLORS.white, fontSize: 24, fontWeight: 800, ...reveal(frame, 34) }}><span style={{ color: accent, fontSize: 31 }}>↗</span> Une instruction précise, un résultat plus net.</div>
    </>
  );
}

function ReviewArt({ frame, accent }: { frame: number; accent: string }) {
  const checks = ["Le résumé correspond à la demande", "Les fichiers modifiés sont attendus", "Le diff ne contient rien d’inutile"];
  const checked = Math.min(3, Math.floor((frame - 20) / 38) + 1);
  return (
    <>
      <Card accent={COLORS.red} style={{ ...reveal(frame, 6), left: 48, top: 114, width: 432, height: 412, padding: "27px 20px 22px 36px", boxSizing: "border-box" }}>
        <Label color={COLORS.red}>AVANT</Label>
        {Array.from({ length: 5 }, (_, i) => <div key={i} style={{ height: 28, width: [260, 215, 300, 180, 240][i], marginTop: 27, borderRadius: 6, background: i === 2 ? `${COLORS.red}55` : "rgba(230,237,255,.16)" }} />)}
        <div style={{ position: "absolute", bottom: 20, left: 39, color: COLORS.red, fontSize: 19, fontWeight: 850 }}>UNE LIGNE À REVOIR</div>
      </Card>
      <div style={{ position: "absolute", left: 484, top: 281, width: 107, height: 87, display: "grid", placeItems: "center", color: accent, fontSize: 58, fontWeight: 900 }}>→</div>
      <Card accent={COLORS.green} style={{ ...reveal(frame, 18), left: 600, top: 114, width: 432, height: 412, padding: "27px 20px 22px 36px", boxSizing: "border-box" }}>
        <Label color={COLORS.green}>APRÈS · DIFF</Label>
        {Array.from({ length: 5 }, (_, i) => <div key={i} style={{ height: 28, width: [260, 215, 300, 180, 240][i], marginTop: 27, borderRadius: 6, background: i === 2 || i === 3 ? `${COLORS.green}78` : "rgba(230,237,255,.16)" }} />)}
        <div style={{ position: "absolute", bottom: 20, left: 39, color: COLORS.green, fontSize: 19, fontWeight: 850 }}>CHANGEMENTS VISIBLES</div>
      </Card>
      <div style={{ position: "absolute", left: 58, right: 58, top: 560, height: 147, display: "flex", gap: 12 }}>
        {checks.map((check, i) => <div key={check} style={{ flex: 1, borderRadius: 20, border: `1px solid ${checked > i ? `${accent}70` : COLORS.line}`, background: checked > i ? `${accent}14` : "rgba(255,255,255,.025)", padding: "19px 15px", color: checked > i ? COLORS.white : COLORS.soft, textAlign: "center", fontSize: 19, lineHeight: 1.25, fontWeight: 750, ...reveal(frame, 30 + i * 11) }}><div style={{ fontSize: 29, color: checked > i ? accent : "#667490", marginBottom: 10 }}>{checked > i ? "✓" : "○"}</div>{check}</div>)}
      </div>
    </>
  );
}

function CloseArt({ frame, accent }: { frame: number; accent: string }) {
  const pulse = 1 + Math.sin(frame / 7) * 0.025;
  const steps = [
    { word: "VÉRIFIE", icon: "✓", x: 84, y: 164, color: "#55E6D2" },
    { word: "DÉCIDE", icon: "◆", x: 530, y: 57, color: "#A792FF" },
    { word: "AJUSTE", icon: "↻", x: 632, y: 535, color: "#D8FF5C" },
  ];
  return (
    <>
      <div style={{ position: "absolute", left: 280, top: 121, width: 509, height: 509, borderRadius: 600, border: `3px solid ${accent}80`, transform: `scale(${pulse})`, boxShadow: `0 0 75px ${accent}20` }} />
      <div style={{ position: "absolute", left: 340, top: 181, width: 389, height: 389, borderRadius: 500, border: `2px dashed ${accent}88`, transform: `rotate(${frame * 0.42}deg)` }} />
      {steps.map((step, i) => <div key={step.word} style={{ position: "absolute", left: step.x, top: step.y, width: 325, height: 127, borderRadius: 25, background: "#121D30", border: `1px solid ${step.color}66`, display: "flex", alignItems: "center", padding: "0 26px", gap: 17, color: COLORS.white, fontSize: 25, fontWeight: 900, boxShadow: "0 20px 55px rgba(0,0,0,.28)", ...reveal(frame, 8 + i * 13) }}><span style={{ width: 55, height: 55, display: "grid", placeItems: "center", borderRadius: 60, background: step.color, color: COLORS.ink, fontSize: 28 }}>{step.icon}</span>{step.word}</div>)}
      <div style={{ position: "absolute", left: 269, top: 279, width: 543, height: 208, borderRadius: 35, display: "grid", placeItems: "center", textAlign: "center", padding: 18, boxSizing: "border-box", background: "linear-gradient(145deg,#172944,#101B30)", border: `1px solid ${accent}90`, boxShadow: `0 0 90px ${accent}24`, color: COLORS.white, fontSize: 43, lineHeight: 1.12, fontWeight: 900, ...reveal(frame, 4) }}>Le prochain pas<br /><span style={{ color: accent }}>reste le tien.</span></div>
    </>
  );
}

function SceneArt({ kind, frame, accent }: { kind: SceneKind; frame: number; accent: string }) {
  if (kind === "hook") return <HookArt frame={frame} accent={accent} />;
  if (kind === "context") return <ContextArt frame={frame} accent={accent} />;
  if (kind === "prompt") return <PromptArt frame={frame} accent={accent} />;
  if (kind === "plan") return <PlanArt frame={frame} accent={accent} />;
  if (kind === "work") return <WorkArt frame={frame} accent={accent} />;
  if (kind === "adjust") return <AdjustArt frame={frame} accent={accent} />;
  if (kind === "review") return <ReviewArt frame={frame} accent={accent} />;
  return <CloseArt frame={frame} accent={accent} />;
}

function Scene({ index }: { index: number }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const scene = SCENES[index];
  const duration = SCENE_FRAMES[index];
  const revealTitle = spring({ fps, frame: Math.max(0, frame - 3), config: { damping: 18, stiffness: 110 } });
  const titleY = interpolate(revealTitle, [0, 1], [28, 0]);
  return (
    <AbsoluteFill style={{ color: COLORS.white, fontFamily: "Segoe UI Variable Display, Segoe UI, Arial, sans-serif", background: "radial-gradient(ellipse at 80% 28%, #1A2944 0%, #11182A 34%, #0A1020 78%)", overflow: "hidden" }}>
      <div style={{ position: "absolute", inset: 0, opacity: 0.18, backgroundImage: "linear-gradient(rgba(179,197,230,.11) 1px, transparent 1px), linear-gradient(90deg, rgba(179,197,230,.11) 1px, transparent 1px)", backgroundSize: "54px 54px", maskImage: "linear-gradient(to bottom, black, transparent 86%)" }} />
      <div style={{ position: "absolute", left: -230, top: 530, width: 580, height: 580, borderRadius: 600, background: `${scene.accent}12`, filter: "blur(60px)" }} />
      <div style={{ position: "absolute", right: -260, top: 745, width: 620, height: 620, borderRadius: 600, background: "rgba(148,124,255,.09)", filter: "blur(70px)" }} />
      <div style={{ position: "absolute", left: 65, top: 62, display: "flex", alignItems: "center", gap: 16 }}>
        <div style={{ width: 45, height: 45, borderRadius: 14, display: "grid", placeItems: "center", background: scene.accent, color: COLORS.ink, fontSize: 26, fontWeight: 1000, boxShadow: `0 0 32px ${scene.accent}44` }}>✦</div>
        <div style={{ color: COLORS.white, fontSize: 24, fontWeight: 900, letterSpacing: 2.4 }}>CODEX <span style={{ color: COLORS.soft, fontWeight: 600 }}>· GUIDE EXPRESS</span></div>
      </div>
      <div style={{ position: "absolute", top: 75, right: 66, color: scene.accent, fontSize: 20, fontWeight: 900, letterSpacing: 2 }}>00:{String(Math.floor((index * 8 + frame / FPS))).padStart(2, "0")}</div>
      <ProgressBar index={index} frame={frame} duration={duration} accent={scene.accent} />
      <div style={{ position: "absolute", left: 66, top: 197, right: 66, height: 239, transform: `translateY(${titleY}px)`, opacity: interpolate(revealTitle, [0, 1], [0.2, 1]) }}>
        <div style={{ color: scene.accent, fontSize: 20, fontWeight: 900, letterSpacing: 3, marginBottom: 18 }}>{scene.kicker}</div>
        <div style={{ color: COLORS.white, fontSize: scene.title.includes("\n") ? 82 : 69, fontWeight: 900, letterSpacing: -2.6, lineHeight: 1.04, whiteSpace: "pre-line", maxWidth: 965 }}>{scene.title}</div>
      </div>
      <div style={{ position: "absolute", left: 28, right: 28, top: 470, height: 773, transform: `scale(${interpolate(frame, [0, 18], [0.985, 1], { extrapolateRight: "clamp" })})` }}>
        <SceneArt kind={scene.kind} frame={frame} accent={scene.accent} />
      </div>
      <div style={{ position: "absolute", left: 66, right: 66, bottom: 157, minHeight: 196, boxSizing: "border-box", padding: "22px 27px 23px 33px", borderRadius: 25, border: `1px solid ${scene.accent}4A`, background: "rgba(10,16,32,.88)", boxShadow: "0 20px 70px rgba(0,0,0,.26)", display: "flex", alignItems: "center", ...reveal(frame, 9) }}>
        <div style={{ position: "absolute", left: 0, top: 24, bottom: 24, width: 6, borderRadius: 10, background: scene.accent }} />
        <div style={{ color: COLORS.white, fontSize: 35, fontWeight: 650, lineHeight: 1.25 }}>{scene.caption}</div>
      </div>
      <div style={{ position: "absolute", left: 68, bottom: 62, color: COLORS.soft, fontSize: 19, fontWeight: 800, letterSpacing: 2 }}>FORMATION · PRISE EN MAIN</div>
      <div style={{ position: "absolute", right: 68, bottom: 61, color: scene.accent, fontSize: 20, fontWeight: 900, letterSpacing: 2 }}>{String(index + 1).padStart(2, "0")} / 08</div>
    </AbsoluteFill>
  );
}

export const CodexTrainingComposition: React.FC = () => (
  <AbsoluteFill style={{ backgroundColor: COLORS.ink }}>
    {SCENES.map((scene, index) => {
      const from = SCENE_FRAMES.slice(0, index).reduce((sum, value) => sum + value, 0);
      const duration = SCENE_FRAMES[index];
      return (
        <Sequence key={scene.kind} from={from} durationInFrames={duration}>
          <Scene index={index} />
          <Audio src={staticFile(`codex-training-60s/audio/voice-${String(index + 1).padStart(2, "0")}.wav`)} volume={0.92} />
        </Sequence>
      );
    })}
  </AbsoluteFill>
);
