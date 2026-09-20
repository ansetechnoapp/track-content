import path from "node:path";
import { fileURLToPath } from "node:url";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));

const input = (id, label, type = "text", options = {}) => ({ id, label, type, ...options });
const arg = (id) => ({ input: id });

/**
 * Registre explicite des commandes que les agents peuvent demander.
 * Aucun texte saisi dans l'interface ne devient une commande shell sans shell
 * arbitraire : les
 * exécutables et leurs arguments sont résolus depuis ce registre uniquement.
 */
export const AGENT_SCRIPTS = Object.freeze([
  {
    id: "runtime.node-version",
    name: "Vérifier Node.js",
    type: "utility",
    family: "Diagnostic",
    description: "Confirme que le runtime Node.js attendu par les scripts est disponible.",
    agentRole: "diagnostic",
    language: "node",
    risk: "read",
    entrypoint: "node --version",
    command: { executable: process.execPath, args: ["--version"] },
    inputs: [],
    steps: [],
    outputs: ["Version Node.js dans le journal"],
    estimatedDurationSeconds: 2,
    reversible: true,
  },
  {
    id: "runtime.python-version",
    name: "Vérifier Python",
    type: "utility",
    family: "Diagnostic",
    description: "Confirme que Python est disponible pour les scripts CapCut et vidéo.",
    agentRole: "diagnostic",
    language: "python",
    risk: "read",
    entrypoint: "python --version",
    command: { executable: "python", args: ["--version"] },
    inputs: [],
    steps: [],
    outputs: ["Version Python dans le journal"],
    estimatedDurationSeconds: 2,
    reversible: true,
  },
  {
    id: "video.ffmpeg-version",
    name: "Vérifier FFmpeg",
    type: "utility",
    family: "Diagnostic",
    description: "Confirme que FFmpeg est trouvable avant toute préparation ou rendu vidéo.",
    agentRole: "diagnostic",
    language: "binary",
    risk: "read",
    entrypoint: "ffmpeg -version",
    command: { executable: "ffmpeg", args: ["-version"] },
    inputs: [],
    steps: [],
    outputs: ["Version et build FFmpeg dans le journal"],
    estimatedDurationSeconds: 3,
    reversible: true,
  },
  {
    id: "video.tools-check",
    name: "Contrôler les outils vidéo locaux",
    type: "task",
    family: "Diagnostic",
    description: "Exécute le contrôle projet des outils nécessaires au montage local : FFmpeg, Kdenlive détecté pour diagnostic et environnement OTIO.",
    agentRole: "préparation vidéo",
    language: "powershell",
    risk: "read",
    entrypoint: "tools/check-video-tools.ps1",
    command: { executable: "powershell", args: ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "tools/check-video-tools.ps1"] },
    inputs: [],
    steps: [],
    outputs: ["Rapport de disponibilité des outils"],
    estimatedDurationSeconds: 15,
    reversible: true,
  },
  {
    id: "video.prepare-workspace",
    name: "Préparer un workspace vidéo",
    type: "task",
    family: "Production vidéo",
    description: "Crée l’arborescence locale de production depuis un manifeste et bloque la préparation média si les droits ne sont pas exploitables.",
    agentRole: "préparation vidéo",
    language: "node",
    risk: "write",
    entrypoint: "tools/studio-prepare.mjs",
    command: { executable: process.execPath, args: ["tools/studio-prepare.mjs", "--manifest", arg("manifestPath"), "--output", arg("outputPath")] },
    inputs: [
      input("manifestPath", "Manifeste de production JSON", "path", { required: true, placeholder: "C:\\...\\manifest.json" }),
      input("outputPath", "Dossier de sortie vide", "path", { required: true, placeholder: "C:\\...\\production" }),
    ],
    steps: [],
    outputs: ["Workspace de production", "Contrôle des droits", "Storyboard CSV"],
    estimatedDurationSeconds: 5,
    reversible: true,
  },
  {
    id: "video.render-vertical",
    name: "Rendre une vidéo verticale",
    type: "task",
    family: "Production vidéo",
    description: "Encode localement un MP4 vertical 1080×1920 avec FFmpeg après vérification du manifeste, des droits et des assets image/audio.",
    agentRole: "rendu vidéo",
    language: "node",
    risk: "render",
    entrypoint: "tools/studio-render.mjs",
    command: { executable: process.execPath, args: ["tools/studio-render.mjs", "--manifest", arg("manifestPath"), "--image", arg("imagePath"), "--audio", arg("audioPath"), "--output", arg("outputPath"), "--force"] },
    inputs: [
      input("manifestPath", "Manifeste de production JSON", "path", { required: true, placeholder: "C:\\...\\manifest.json" }),
      input("imagePath", "Image locale principale", "path", { required: true, placeholder: "C:\\...\\image.png" }),
      input("audioPath", "Narration audio locale", "path", { required: true, placeholder: "C:\\...\\voix.wav" }),
      input("outputPath", "MP4 de sortie", "path", { required: true, placeholder: "C:\\...\\video.mp4" }),
    ],
    steps: [],
    outputs: ["MP4 1080×1920", "Validation technique du rendu"],
    estimatedDurationSeconds: 900,
    reversible: false,
  },
  {
    id: "capcut.adapters",
    name: "Lister les adaptateurs CapCut",
    type: "task",
    family: "CapCut",
    description: "Expose les versions de schéma et opérations CapCut connues par la chaîne locale.",
    agentRole: "audit CapCut",
    language: "python",
    risk: "read",
    entrypoint: "tools/capcut_split.py adapters",
    command: { executable: "python", args: ["tools/capcut_split.py", "adapters", "--json"] },
    inputs: [],
    steps: [],
    outputs: ["Registre JSON des adaptateurs"],
    estimatedDurationSeconds: 5,
    reversible: true,
  },
  {
    id: "capcut.inspect",
    name: "Inspecter un projet CapCut",
    type: "task",
    family: "CapCut",
    description: "Produit un rapport de lecture seule sur une timeline CapCut locale avant toute modification.",
    agentRole: "audit CapCut",
    language: "python",
    risk: "read",
    entrypoint: "tools/capcut_split.py inspect <projet>",
    command: { executable: "python", args: ["tools/capcut_split.py", "inspect", arg("projectPath"), "--json"] },
    inputs: [input("projectPath", "Chemin du projet ou de draft_content.json", "path", { required: true, placeholder: "C:\\...\\draft_content.json" })],
    steps: [],
    outputs: ["Rapport JSON de timeline", "Empreinte de projet"],
    estimatedDurationSeconds: 20,
    reversible: true,
  },
  {
    id: "video.preflight",
    name: "Préflight montage vidéo",
    type: "workflow",
    family: "Production vidéo",
    description: "Enchaîne les contrôles de runtime, FFmpeg, outils vidéo et adaptateurs CapCut avant de laisser un agent préparer un montage.",
    agentRole: "chef d’orchestre vidéo",
    language: "node",
    risk: "read",
    entrypoint: "workflow local séquentiel",
    command: { executable: "workflow", args: [] },
    inputs: [],
    steps: [
      { scriptId: "runtime.node-version", label: "Runtime Node.js" },
      { scriptId: "runtime.python-version", label: "Runtime Python" },
      { scriptId: "video.ffmpeg-version", label: "FFmpeg" },
      { scriptId: "video.tools-check", label: "Outils vidéo" },
      { scriptId: "capcut.adapters", label: "Adaptateurs CapCut" },
    ],
    outputs: ["Journal de préflight", "Décision prête / à corriger"],
    estimatedDurationSeconds: 30,
    reversible: true,
  },
  {
    id: "video.vertical-baseline",
    name: "Template de préparation verticale",
    type: "template",
    family: "Templates agent",
    description: "Blueprint réutilisable pour une vidéo verticale : préflight, vérification des ressources, plan de montage et validation finale CapCut.",
    agentRole: "producteur vidéo",
    language: "node",
    risk: "read",
    entrypoint: "template://video.vertical-baseline",
    command: { executable: "template", args: [] },
    inputs: [input("brief", "Brief ou objectif de la vidéo", "text", { required: false, placeholder: "Ex. expliquer une transformation en 45 s" })],
    steps: [
      { scriptId: "video.preflight", label: "Préflight environnement" },
      { scriptId: "capcut.adapters", label: "Compatibilité CapCut" },
    ],
    outputs: ["Plan de tâche pour l’agent", "Checklist de validation humaine"],
    estimatedDurationSeconds: 1,
    reversible: true,
  },
]);

export function getAgentScript(scriptId) {
  return AGENT_SCRIPTS.find((script) => script.id === String(scriptId || "")) || null;
}

export function listAgentScripts() {
  return AGENT_SCRIPTS.map((script) => serializeAgentScript(script));
}

function previewArg(value) {
  if (value && typeof value === "object" && typeof value.input === "string") return `<${value.input}>`;
  return String(value);
}

export function commandPreview(script) {
  if (script.type === "workflow") return `workflow · ${script.steps.length} étapes séquentielles`;
  if (script.type === "template") return script.entrypoint;
  return [script.command.executable, ...script.command.args.map(previewArg)].join(" ");
}

export function serializeAgentScript(script) {
  const publicScript = Object.fromEntries(Object.entries(script).filter(([key]) => key !== "command"));
  return { ...publicScript, commandPreview: commandPreview(script) };
}

export function resolveAgentCommand(script, values = {}) {
  if (!script.command || !script.command.executable || script.type === "workflow" || script.type === "template") return null;
  const args = script.command.args.map((value) => {
    if (value && typeof value === "object" && typeof value.input === "string") return String(values[value.input] || "");
    return String(value);
  });
  if (args.some((value, index) => script.command.args[index] && typeof script.command.args[index] === "object" && !value.trim())) {
    throw new Error("Une entrée obligatoire du script est absente.");
  }
  return { executable: script.command.executable, args, cwd: PROJECT_ROOT };
}

export function validateAgentScriptInputs(script, values = {}) {
  const normalized = {};
  for (const definition of script.inputs || []) {
    const value = String(values[definition.id] || "").trim();
    if (definition.required && !value) throw new Error(`L’entrée « ${definition.label} » est obligatoire.`);
    if (value.length > 10000) throw new Error(`L’entrée « ${definition.label} » est trop longue.`);
    normalized[definition.id] = value;
  }
  return normalized;
}

export { PROJECT_ROOT };
