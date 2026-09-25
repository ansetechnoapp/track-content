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
    id: "video.codex-training-render",
    name: "Rendre la formation Codex illustrée",
    type: "task",
    family: "Production vidéo",
    description: "Produit huit scènes illustrées originales et une narration française locale pour le projet 00000004; prépare huit clips verticaux destinés au montage CapCut et un aperçu MP4.",
    agentRole: "réalisation vidéo",
    language: "node",
    risk: "render",
    entrypoint: "tools/render-codex-training.mjs",
    command: { executable: process.execPath, args: ["tools/render-codex-training.mjs"] },
    inputs: [],
    steps: [],
    outputs: ["Aperçu 1080×1920 de 60 secondes", "Huit scènes MP4 avec narration", "Manifeste de montage CapCut"],
    estimatedDurationSeconds: 900,
    reversible: true,
  },
  {
    id: "video.capcut-manifest",
    name: "Préparer le manifeste CapCut depuis des MP4",
    type: "task",
    family: "Production vidéo",
    description: "Inspecte les MP4 locaux d’un dossier-projet, lit les identifiants confirmés dans Info.md et produit un manifeste CapCut 9:16 réutilisable.",
    agentRole: "préparation du montage",
    language: "node",
    risk: "write",
    entrypoint: "tools/create-capcut-manifest.mjs --project <identifiant> --media-dir <dossier> --track-name <nom>",
    command: { executable: process.execPath, args: ["tools/create-capcut-manifest.mjs", "--project", arg("localProjectId"), "--media-dir", arg("mediaDirectory"), "--track-name", arg("trackName")] },
    inputs: [
      input("localProjectId", "Identifiant du dossier-projet", "text", { required: true, placeholder: "00000004" }),
      input("mediaDirectory", "Dossier MP4 relatif au projet", "text", { required: true, placeholder: "production/capcut-media" }),
      input("trackName", "Nom de la nouvelle piste CapCut", "text", { required: true, placeholder: "Track Content · Projet · Montage" }),
    ],
    steps: [],
    outputs: ["Manifeste avec projectId et draftId vérifiés", "Durées, dimensions, cadence et audio mesurés avec ffprobe"],
    estimatedDurationSeconds: 15,
    reversible: true,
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
    id: "capcut.production-export",
    name: "Assembler une production dans CapCut",
    type: "task",
    family: "CapCut",
    description: "Ajoute les scènes du manifeste sur une seule nouvelle piste du brouillon lié, après contrôle du titre et des identifiants; préserve les pistes existantes et restaure les timelines en cas d’échec.",
    agentRole: "montage CapCut",
    language: "node",
    risk: "write",
    entrypoint: "tools/capcut-production-export.mjs --manifest <chemin-manifeste>",
    command: { executable: process.execPath, args: ["tools/capcut-production-export.mjs", "--manifest", arg("manifestPath")] },
    inputs: [input("manifestPath", "Manifeste de production local", "path", { required: true, placeholder: "C:\\...\\project\\00000004\\production\\capcut-manifest.json" })],
    steps: [],
    outputs: ["Nouvelle piste CapCut avec tous les clips du manifeste", "Insertion après la fin de la timeline existante", "Contrôle et restauration des miroirs"],
    estimatedDurationSeconds: 45,
    reversible: true,
  },
  {
    id: "project.dossier-audit",
    name: "Auditer les dossiers Studio / CapCut",
    type: "utility",
    family: "Dossiers de production",
    description: "Vérifie les identifiants, les titres exacts, la parité des dossiers avec Studio et les liaisons uniques avec CapCut, sans écriture.",
    agentRole: "audit des projets",
    language: "bun",
    risk: "read",
    entrypoint: "tools/project-dossier-manager.mjs audit",
    command: { executable: "bun", args: ["tools/project-dossier-manager.mjs", "audit"] },
    inputs: [],
    steps: [],
    outputs: ["Parité dossier ↔ Studio ↔ CapCut", "Prochain identifiant numérique réservé", "Erreurs de liaison éventuelles"],
    estimatedDurationSeconds: 10,
    reversible: true,
  },
  {
    id: "project.dossier-create",
    name: "Créer un nouveau projet de production",
    type: "task",
    family: "Dossiers de production",
    description: "Crée un projet Studio et un brouillon CapCut liés au titre exact, attribue le prochain identifiant numérique et prépare un dossier générique que l’agent complète avec les informations connues.",
    agentRole: "orchestration locale des projets",
    language: "bun",
    risk: "write",
    entrypoint: "tools/project-dossier-manager.mjs create --title <titre exact> [options de brief connues]",
    command: { executable: "bun", args: ["tools/project-dossier-manager.mjs", "create", "--title", arg("title")] },
    inputs: [input("title", "Titre exact du nouveau projet Studio / CapCut", "text", { required: true, placeholder: "Titre du nouveau projet" })],
    steps: [],
    outputs: ["Projet CapCut vide", "Projet Studio lié au titre exact", "Dossier numérique avec Info, plan, prompts génériques et users vierge", "Index recalculé et parité auditée"],
    estimatedDurationSeconds: 30,
    reversible: false,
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
      { scriptId: "video.capcut-manifest", label: "Manifeste depuis les MP4 du projet" },
      { scriptId: "capcut.production-export", label: "Assemblage CapCut protégé" },
    ],
    outputs: ["Plan de tâche pour l’agent", "Manifeste MP4 et assemblage CapCut réutilisables"],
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
