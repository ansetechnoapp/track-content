import path from "node:path";
import { fileURLToPath } from "node:url";
import { resolveAgentScriptResources } from "./resource-scheduler.mjs";

const PROJECT_ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));

const input = (id, label, type = "text", options = {}) => ({ id, label, type, ...options });
const arg = (id, options = {}) => ({ input: id, ...options });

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
    description: "Vérifie FFmpeg, FFprobe et l’environnement Python OTIO pour les conversions et contrôles techniques; le montage est réalisé dans CapCut.",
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
    resources: { profile: "render", memoryMiB: 3072, cpuThreads: 2, locks: ["heavy-render"] },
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
    description: "Produit huit scènes illustrées originales et une narration française locale pour le projet 00000004; rend la composition une seule fois puis extrait et encode les huit clips verticaux pour CapCut et l’aperçu MP4.",
    agentRole: "réalisation vidéo",
    language: "node",
    risk: "render",
    resources: { profile: "render", memoryMiB: 6144, cpuThreads: 3, locks: ["heavy-render"] },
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
    id: "video.overlay-render",
    name: "Rendre les illustrations overlay alpha",
    type: "task",
    family: "Production vidéo",
    description: "Rend via Remotion les scènes du manifeste overlay d’un dossier-projet en ProRes 4444 alpha (MOV), vérifie chaque fichier avec ffprobe et prépare le manifeste d’insertion CapCut.",
    agentRole: "réalisation vidéo",
    language: "node",
    risk: "render",
    resources: { profile: "render", memoryMiB: 4096, cpuThreads: 2, locks: ["heavy-render"] },
    entrypoint: "tools/render-overlay-illustrations.mjs --project <identifiant> [--scene <n>] [--preview]",
    command: { executable: process.execPath, args: ["tools/render-overlay-illustrations.mjs", "--project", arg("localProjectId"), arg("sceneNumber", { flag: "--scene" }), "--preview"] },
    inputs: [
      input("localProjectId", "Identifiant du dossier-projet", "text", { required: true, placeholder: "00000005" }),
      input("sceneNumber", "Numéro de scène (optionnel, 0 = toutes)", "number", { required: false, minimum: 0, integer: true, placeholder: "0" }),
    ],
    steps: [],
    outputs: ["MOV ProRes 4444 alpha par scène", "Manifeste d’insertion capcut-overlay-manifest.json", "Rapport de rendu vérifié ffprobe"],
    estimatedDurationSeconds: 300,
    reversible: true,
  },
  {
    id: "capcut.overlay-insert",
    name: "Incruster les illustrations overlay dans CapCut",
    type: "task",
    family: "CapCut",
    description: "Ajoute les médias overlay du manifeste sur une seule nouvelle piste du brouillon lié, à des positions absolues, sans jamais modifier les pistes existantes; verrou, empreinte, snapshots et restauration automatique.",
    agentRole: "montage CapCut",
    language: "node",
    risk: "write",
    entrypoint: "tools/capcut-overlay-insert.mjs --manifest <chemin-overlay-manifest>",
    command: { executable: process.execPath, args: ["tools/capcut-overlay-insert.mjs", "--manifest", arg("manifestPath")] },
    inputs: [input("manifestPath", "Manifeste overlay local", "path", { required: true, placeholder: "C:\\...\\project\\00000005\\production\\capcut-overlay-manifest.json" })],
    steps: [],
    outputs: ["Nouvelle piste CapCut avec segments positionnés", "Contrôle des 4 miroirs", "Restauration automatique en cas d’échec"],
    estimatedDurationSeconds: 45,
    reversible: true,
  },
  {
    id: "video.overlay-preview",
    name: "Composer l’aperçu overlay",
    type: "task",
    family: "Production vidéo",
    description: "Superpose les MOV alpha du manifeste overlay sur la vidéo source du brouillon CapCut par horodatage absolu, dans une seule passe FFmpeg. La limite borne la durée totale; le chemin de sortie peut être choisi.",
    agentRole: "contrôle qualité vidéo",
    language: "node",
    risk: "render",
    resources: { profile: "render", memoryMiB: 4096, cpuThreads: 3, locks: ["heavy-render"] },
    entrypoint: "tools/compose-overlay-preview.mjs --project <identifiant> [--limit <s>] [--out <mp4>]",
    command: { executable: process.execPath, args: ["tools/compose-overlay-preview.mjs", "--project", arg("localProjectId"), arg("limitSeconds", { flag: "--limit" }), arg("outputPath", { flag: "--out" })] },
    inputs: [
      input("localProjectId", "Identifiant du dossier-projet", "text", { required: true, placeholder: "00000005" }),
      input("limitSeconds", "Durée maximale en secondes (0 = tout)", "number", { required: false, minimum: 0, placeholder: "0" }),
      input("outputPath", "Chemin du MP4 de sortie (facultatif)", "path", { required: false, placeholder: "work/aperçu-overlay.mp4" }),
    ],
    steps: [],
    outputs: ["Aperçu MP4 avec les incrustations aux bons moments", "Une passe d'encodage vidéo", "Durée plafonnée à la limite demandée", "Cadence constante conforme au manifeste", "Timeline continue décodable sans erreur"],
    estimatedDurationSeconds: 240,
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
    id: "capcut.split-preflight",
    name: "Préparer une découpe CapCut sans écrire",
    type: "task",
    family: "CapCut",
    description: "Calcule et valide des points de coupe sur une piste vidéo choisie; lecture seule, à exécuter avant toute écriture.",
    agentRole: "préparation de timeline CapCut",
    language: "python",
    risk: "read",
    entrypoint: "tools/capcut_split.py preflight <projet> --at <secondes> --track-index <index>",
    command: { executable: "python", args: ["tools/capcut_split.py", "preflight", arg("projectPath"), "--at", arg("cutPositions"), "--track-index", arg("trackIndex"), "--json"] },
    inputs: [
      input("projectPath", "Chemin du projet CapCut ou de draft_content.json", "path", { required: true, placeholder: "C:\\...\\draft_content.json" }),
      input("cutPositions", "Points de coupe en secondes, séparés par des virgules", "text", { required: true, placeholder: "3.2,6.5" }),
      input("trackIndex", "Index de la piste vidéo inspectée", "number", { required: true, minimum: 0, integer: true, placeholder: "0" }),
    ],
    steps: [],
    outputs: ["Plan JSON et piste vidéo visée", "Validation de l’adaptateur et des miroirs", "Aucune écriture CapCut"],
    estimatedDurationSeconds: 20,
    reversible: true,
  },
  {
    id: "capcut.split-apply",
    name: "Appliquer une découpe CapCut validée",
    type: "task",
    family: "CapCut",
    description: "Applique les points de coupe à la seule piste vidéo choisie. Exige CapCut fermé, refait le contrôle immédiatement et crée une sauvegarde complète.",
    agentRole: "montage CapCut",
    language: "python",
    risk: "write",
    entrypoint: "tools/capcut_split.py split <projet> --at <secondes> --track-index <index> --apply",
    command: { executable: "python", args: ["tools/capcut_split.py", "split", arg("projectPath"), "--at", arg("cutPositions"), "--track-index", arg("trackIndex"), "--apply", "--json"] },
    inputs: [
      input("projectPath", "Chemin du projet CapCut ou de draft_content.json", "path", { required: true, placeholder: "C:\\...\\draft_content.json" }),
      input("cutPositions", "Points de coupe en secondes, séparés par des virgules", "text", { required: true, placeholder: "3.2,6.5" }),
      input("trackIndex", "Index de la piste vidéo inspectée", "number", { required: true, minimum: 0, integer: true, placeholder: "0" }),
    ],
    steps: [],
    outputs: ["Découpe appliquée à la piste choisie", "Sauvegarde complète et vérification des miroirs"],
    estimatedDurationSeconds: 30,
    reversible: true,
  },
  {
    id: "capcut.remove-preflight",
    name: "Préparer un retrait de plages CapCut",
    type: "task",
    family: "CapCut",
    description: "Simule le retrait de plages avec décalage de timeline. Lecture seule; le contrôle refuse les pistes non vidéo pour éviter leur désynchronisation.",
    agentRole: "préparation de timeline CapCut",
    language: "python",
    risk: "read",
    entrypoint: "tools/capcut_split.py remove <projet> --segments <plages>",
    command: { executable: "python", args: ["tools/capcut_split.py", "remove", arg("projectPath"), "--segments", arg("segments"), "--json"] },
    inputs: [
      input("projectPath", "Chemin du projet CapCut ou de draft_content.json", "path", { required: true, placeholder: "C:\\...\\draft_content.json" }),
      input("segments", "Plages start-end en secondes ou timecodes", "text", { required: true, placeholder: "00:00:02.000-00:00:04.000" }),
    ],
    steps: [],
    outputs: ["Plan de retrait et nouvelle durée", "Vérification des types de piste", "Aucune écriture CapCut"],
    estimatedDurationSeconds: 20,
    reversible: true,
  },
  {
    id: "capcut.remove-apply",
    name: "Appliquer le retrait de plages CapCut",
    type: "task",
    family: "CapCut",
    description: "Retire les plages validées et décale la timeline vidéo. Exige CapCut fermé, refait le contrôle, refuse les pistes non vidéo et crée une sauvegarde complète.",
    agentRole: "montage CapCut",
    language: "python",
    risk: "write",
    entrypoint: "tools/capcut_split.py remove <projet> --segments <plages> --apply",
    command: { executable: "python", args: ["tools/capcut_split.py", "remove", arg("projectPath"), "--segments", arg("segments"), "--apply", "--json"] },
    inputs: [
      input("projectPath", "Chemin du projet CapCut ou de draft_content.json", "path", { required: true, placeholder: "C:\\...\\draft_content.json" }),
      input("segments", "Plages start-end en secondes ou timecodes", "text", { required: true, placeholder: "00:00:02.000-00:00:04.000" }),
    ],
    steps: [],
    outputs: ["Plages retirées et timeline décalée", "Sauvegarde complète et vérification des miroirs"],
    estimatedDurationSeconds: 30,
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
    id: "scripts.catalog-check",
    name: "Vérifier le catalogue des scripts",
    type: "utility",
    family: "Gestion des scripts",
    description: "Vérifie les identifiants, les entrées, les étapes de workflow, les raccourcis et leurs références sans lancer les scripts métier.",
    agentRole: "maintenance du catalogue",
    language: "node",
    risk: "read",
    entrypoint: "scripts/doctor.mjs",
    command: { executable: process.execPath, args: ["scripts/doctor.mjs"] },
    inputs: [],
    steps: [],
    outputs: ["Catalogue contrôlé", "Raccourcis résolus", "Erreurs de contrat détaillées si présentes"],
    estimatedDurationSeconds: 2,
    reversible: true,
  },
  {
    id: "scripts.resource-status",
    name: "Voir le budget RAM/CPU des scripts",
    type: "utility",
    family: "Gestion des scripts",
    description: "Affiche la mémoire disponible, la réserve configurée, les réservations actives entre processus et le plafond CPU utilisé par l’ordonnanceur local.",
    agentRole: "diagnostic des ressources",
    language: "node",
    risk: "read",
    entrypoint: "tools/resource-scheduler-status.mjs",
    command: { executable: process.execPath, args: ["tools/resource-scheduler-status.mjs"] },
    inputs: [],
    steps: [],
    outputs: ["Mémoire libre et réserve RAM", "Plafond CPU", "Réservations actives des scripts"],
    estimatedDurationSeconds: 1,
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
    id: "project.dossier-index",
    name: "Régénérer les vues du registre de dossiers",
    type: "utility",
    family: "Dossiers de production",
    description: "Recalcule project/Index.md (table des dossiers, répertoire par type, mesures, compteurs) à partir des Info.md et de l’inventaire local Studio/CapCut. À lancer après tout changement de type de contenu.",
    agentRole: "tenue du registre project/Index.md",
    language: "bun",
    risk: "write",
    entrypoint: "tools/project-dossier-manager.mjs index",
    command: { executable: "bun", args: ["tools/project-dossier-manager.mjs", "index"] },
    inputs: [],
    steps: [],
    outputs: ["project/Index.md régénéré", "Écarts d’identité encore bloquants", "Réaudit de confirmation"],
    estimatedDurationSeconds: 15,
    reversible: true,
  },
  {
    id: "project.type-reconcile",
    name: "Normaliser le type de contenu d’un dossier",
    type: "task",
    family: "Dossiers de production",
    description: "Aligne le type de contenu d’un dossier-projet sur la typologie : écrit dans le projet Studio par l’API locale, relit la valeur, puis réécrit la ligne canonique d’Info.md. Le type reste une vue : aucun dossier n’est déplacé ni renommé.",
    agentRole: "classement éditorial des projets",
    language: "node",
    risk: "write",
    entrypoint: "tools/project-content-type-reconcile.mjs apply --folder <identifiant> --type <type> [--from <libellé>] [--subject-to <libellé>]",
    command: { executable: process.execPath, args: ["tools/project-content-type-reconcile.mjs", "apply", "--folder", arg("localProjectId"), "--type", arg("contentType")] },
    inputs: [
      input("localProjectId", "Identifiant du dossier-projet", "text", { required: true, placeholder: "00000003" }),
      input("contentType", "Type de contenu confirmé (canonique ou déjà déclaré dans Studio)", "text", { required: true, placeholder: "Transformation avant / après" }),
    ],
    steps: [],
    outputs: ["Projet Studio avec son type de contenu normalisé", "Ligne « Type de contenu » d’Info.md alignée sur Studio", "Description libre repliée sur la ligne sujet du dossier"],
    estimatedDurationSeconds: 15,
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
    id: "project.full-preflight",
    name: "Préflight complet projet et vidéo",
    type: "workflow",
    family: "Diagnostic",
    description: "Vérifie d’abord la cohérence des dossiers Studio / CapCut, puis les runtimes vidéo, FFmpeg et adaptateurs CapCut. Lecture seule.",
    agentRole: "diagnostic de préparation",
    language: "node",
    risk: "read",
    entrypoint: "workflow local séquentiel",
    command: { executable: "workflow", args: [] },
    inputs: [],
    steps: [
      { scriptId: "project.dossier-audit", label: "Identité et liaison des projets" },
      { scriptId: "video.preflight", label: "Runtimes et compatibilité vidéo" },
    ],
    outputs: ["Audit Studio / CapCut", "Journal du préflight vidéo", "Étapes bloquantes clairement identifiées"],
    estimatedDurationSeconds: 45,
    reversible: true,
  },
  {
    id: "video.vertical-baseline",
    name: "Template de préparation verticale",
    type: "template",
    family: "Templates agent",
    description: "Plan consultatif réutilisable pour une vidéo verticale. Prépare les étapes et les ressources à vérifier; ne lance pas les rendus ni l’écriture CapCut.",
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
    outputs: ["Plan de tâche pour l’agent", "Étapes et prérequis CapCut à confirmer"],
    estimatedDurationSeconds: 1,
    reversible: true,
  },
  {
    id: "audio.voice-audition",
    name: "Préparer des auditions vocales pour un projet",
    type: "task",
    family: "Production vidéo",
    description: "Génère des extraits d’audition avec les voix françaises de l’outil Voix, conserve les fichiers dans les sorties publiques du projet et enregistre chaque lecteur audio dans les résultats `/tools`. Les textes proviennent d’un manifeste du dossier de production; cette tâche ne crée pas la narration complète et ne modifie pas CapCut.",
    agentRole: "préparation des auditions vocales",
    language: "node",
    risk: "write",
    registerProjectArtifacts: true,
    resources: { profile: "speech-inference", memoryMiB: 512, cpuThreads: 1, locks: ["voice-tts"] },
    entrypoint: "tools/generate-voice-auditions.mjs --manifest <manifest.json> --voices <all|male|female|henri> --profile <natural|warm|clear|dynamic>",
    command: {
      executable: process.execPath,
      args: ["tools/generate-voice-auditions.mjs", "--manifest", arg("manifestPath"), arg("voices", { flag: "--voices" }), arg("profile", { flag: "--profile" })],
    },
    inputs: [
      input("manifestPath", "Manifeste des extraits d’audition", "path", { required: true, placeholder: "project/00000006/production/voice-audition-manifest.json" }),
      input("voices", "Voix à comparer", "choice", { required: true, choices: ["all", "male", "female", "henri"], placeholder: "all" }),
      input("profile", "Profil vocal", "choice", { required: true, choices: ["natural", "warm", "clear", "dynamic"], placeholder: "natural" }),
    ],
    steps: [],
    outputs: ["Un fichier audio par extrait et par voix", "Lecteurs et textes enregistrés dans les résultats `/tools`", "Rapport JSON des durées et audits vocaux"],
    estimatedDurationSeconds: 180,
    reversible: true,
  },
  {
    id: "audio.kokoro-fr",
    name: "Option sur demande · narration Kokoro locale",
    type: "task",
    family: "Production vidéo",
    description: "Option locale à utiliser uniquement si l’utilisateur demande explicitement Kokoro ou donne son autorisation après demande. Ne jamais basculer vers Kokoro à la suite d’une erreur Edge TTS. Produit une voix française avec Kokoro-82M installé dans `.venv-kokoro` (voix `ff_siwis`), sans service en ligne : découpe par phrases, vitesse et pause réglables, WAV 24 kHz en sortie. Calibrer la cadence sur la piste de textes et faire valider l’audition avant toute narration complète.",
    agentRole: "voix off",
    language: "python",
    risk: "render",
    resources: { profile: "speech-inference", memoryMiB: 2048, cpuThreads: 2, locks: ["heavy-render"] },
    entrypoint: "tools/generate-kokoro-fr.py --input <texte> --output <wav> --user-authorization <demande-explicite|permission-explicite> [--voice ff_siwis] [--speed 1.15] [--pause 0.12]",
    command: {
      executable: process.platform === "win32"
        ? path.join(PROJECT_ROOT, ".venv-kokoro", "Scripts", "python.exe")
        : path.join(PROJECT_ROOT, ".venv-kokoro", "bin", "python"),
      args: ["tools/generate-kokoro-fr.py", "--input", arg("inputText"), "--output", arg("outputWav"), "--user-authorization", arg("authorization"), arg("voice", { flag: "--voice" }), arg("speed", { flag: "--speed" }), arg("pause", { flag: "--pause" })],
    },
    inputs: [
      input("inputText", "Chemin du texte source", "path", { required: true, placeholder: "C:\\...\\project\\00000006\\production\\narration.txt" }),
      input("outputWav", "Chemin du WAV de sortie", "path", { required: true, placeholder: "C:\\...\\project\\00000006\\production\\voix-off.wav" }),
      input("authorization", "Demande ou permission explicite de l’utilisateur", "choice", { required: true, choices: ["demande-explicite", "permission-explicite"] }),
      input("voice", "Voix Kokoro", "text", { required: false, placeholder: "ff_siwis" }),
      input("speed", "Vitesse (0,75 à 1,20)", "number", { required: false, minimum: 0.75, maximum: 1.2, placeholder: "1.15" }),
      input("pause", "Pause entre phrases, en secondes", "number", { required: false, minimum: 0, maximum: 10, placeholder: "0.12" }),
    ],
    steps: [],
    outputs: ["WAV PCM 16 bits 24 kHz", "Durée mesurée affichée par le script"],
    estimatedDurationSeconds: 240,
    reversible: true,
  },
  {
    id: "audio.voice-polish",
    name: "Nettoyer un fichier audio local",
    type: "task",
    family: "Production vidéo",
    description: "Nettoie un fichier audio existant avec FFmpeg; ne génère pas de voix et ne modifie pas CapCut. Cette entrée n’écrase jamais une sortie existante.",
    agentRole: "préparation audio",
    language: "node",
    risk: "write",
    resources: { profile: "audio-processing", memoryMiB: 512, cpuThreads: 1, locks: [] },
    entrypoint: "tools/voice-polish.mjs --input <audio> --output <nouvel-audio>",
    command: {
      executable: process.execPath,
      args: ["tools/voice-polish.mjs", "--input", arg("inputAudio"), "--output", arg("outputAudio"), arg("voiceSource", { flag: "--voice-source" }), arg("voicePace", { flag: "--voice-pace" }), arg("hum", { flag: "--hum" }), arg("reportPath", { flag: "--report" })],
    },
    inputs: [
      input("inputAudio", "Fichier audio source", "path", { required: true, placeholder: "C:\\...\\voix-source.wav" }),
      input("outputAudio", "Nouveau fichier audio de sortie", "path", { required: true, placeholder: "C:\\...\\voix-propre.wav" }),
      input("voiceSource", "Origine de la voix", "choice", { required: false, choices: ["generated", "recorded"], placeholder: "generated" }),
      input("voicePace", "Cadence", "choice", { required: false, choices: ["normal", "calm", "fast"], placeholder: "normal" }),
      input("hum", "Traitement de la ronflette", "choice", { required: false, choices: ["auto", "50", "60", "off"], placeholder: "off" }),
      input("reportPath", "Rapport JSON facultatif", "path", { required: false, placeholder: "C:\\...\\voix-propre.json" }),
    ],
    steps: [],
    outputs: ["Nouvel audio nettoyé", "Rapport JSON si demandé", "Fichier source conservé"],
    estimatedDurationSeconds: 30,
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
  if (value && typeof value === "object" && typeof value.input === "string") {
    return [value.flag, `<${value.input}>`].filter(Boolean).join(" ");
  }
  return String(value);
}

export function commandPreview(script) {
  if (script.type === "workflow") return `workflow · ${script.steps.length} étapes séquentielles`;
  if (script.type === "template") return script.entrypoint;
  return [script.command.executable, ...script.command.args.map(previewArg)].join(" ");
}

export function serializeAgentScript(script) {
  const publicScript = Object.fromEntries(Object.entries(script).filter(([key]) => key !== "command"));
  return { ...publicScript, resources: resolveAgentScriptResources(script), commandPreview: commandPreview(script) };
}

export function resolveAgentCommand(script, values = {}) {
  if (!script.command || !script.command.executable || script.type === "workflow" || script.type === "template") return null;
  const inputDefinitions = new Map((script.inputs || []).map((definition) => [definition.id, definition]));
  const args = [];
  for (const token of script.command.args) {
    if (token && typeof token === "object" && typeof token.input === "string") {
      const definition = inputDefinitions.get(token.input);
      if (!definition) throw new Error(`L’entrée « ${token.input} » n’est pas déclarée par ${script.id}.`);
      const value = String(values[token.input] ?? "").trim();
      if (!value) {
        if (definition.required) throw new Error(`L’entrée « ${definition.label} » est obligatoire.`);
        continue;
      }
      if (token.flag) args.push(String(token.flag));
      args.push(value);
      continue;
    }
    args.push(String(token));
  }
  return { executable: script.command.executable, args, cwd: PROJECT_ROOT };
}

export function validateAgentScriptInputs(script, values = {}) {
  const normalized = {};
  const definitions = script.inputs || [];
  const knownIds = new Set(definitions.map((definition) => definition.id));
  const unknownId = Object.keys(values || {}).find((id) => !knownIds.has(id));
  if (unknownId) throw new Error(`Entrée inconnue pour ${script.id} : ${unknownId}. Utilise « show ${script.id} » pour voir les paramètres disponibles.`);

  for (const definition of definitions) {
    const value = String(values?.[definition.id] ?? "").trim();
    if (definition.required && !value) throw new Error(`L’entrée « ${definition.label} » est obligatoire.`);
    if (value.length > 10000) throw new Error(`L’entrée « ${definition.label} » est trop longue.`);
    if (value && definition.type === "number") {
      const number = Number(value);
      if (!Number.isFinite(number)) throw new Error(`L’entrée « ${definition.label} » doit être un nombre.`);
      if (definition.integer && !Number.isInteger(number)) throw new Error(`L’entrée « ${definition.label} » doit être un nombre entier.`);
      if (typeof definition.minimum === "number" && number < definition.minimum) throw new Error(`L’entrée « ${definition.label} » doit être au moins ${definition.minimum}.`);
      if (typeof definition.maximum === "number" && number > definition.maximum) throw new Error(`L’entrée « ${definition.label} » doit être au plus ${definition.maximum}.`);
    }
    if (value && Array.isArray(definition.choices) && !definition.choices.includes(value)) {
      throw new Error(`Valeur invalide pour « ${definition.label} ». Choix possibles : ${definition.choices.join(", ")}.`);
    }
    normalized[definition.id] = value;
  }
  return normalized;
}

export function resolveWorkflowStepInputs(step, childScript, parentValues = {}) {
  const childIds = new Set((childScript.inputs || []).map((definition) => definition.id));
  const childValues = {};
  for (const definition of childScript.inputs || []) {
    if (Object.hasOwn(parentValues, definition.id)) childValues[definition.id] = parentValues[definition.id];
  }

  for (const [childInputId, source] of Object.entries(step.inputs || {})) {
    if (!childIds.has(childInputId)) throw new Error(`L’entrée « ${childInputId} » n’existe pas dans l’étape ${childScript.id}.`);
    if (source && typeof source === "object" && typeof source.input === "string") {
      if (!Object.hasOwn(parentValues, source.input)) throw new Error(`L’étape ${childScript.id} attend l’entrée parent « ${source.input} », qui n’est pas fournie.`);
      childValues[childInputId] = parentValues[source.input];
    } else {
      childValues[childInputId] = String(source ?? "");
    }
  }

  return validateAgentScriptInputs(childScript, childValues);
}

export function buildAgentScriptCommandPlan(script, values = {}) {
  const rootValues = validateAgentScriptInputs(script, values);
  const plan = [];

  function visit(current, currentValues) {
    if (current.type === "template") {
      plan.push({ scriptId: current.id, name: current.name, template: current.entrypoint });
      return;
    }
    if (current.type === "workflow") {
      for (const step of current.steps || []) {
        const child = getAgentScript(step.scriptId);
        if (!child) throw new Error(`Étape inconnue : ${step.scriptId}.`);
        visit(child, resolveWorkflowStepInputs(step, child, currentValues));
      }
      return;
    }
    const command = resolveAgentCommand(current, currentValues);
    if (!command) throw new Error(`Le script ${current.id} ne possède pas de commande exécutable.`);
    plan.push({ scriptId: current.id, name: current.name, risk: current.risk, resources: resolveAgentScriptResources(current, currentValues), executable: command.executable, args: command.args });
  }

  visit(script, rootValues);
  return plan;
}

export { PROJECT_ROOT };
