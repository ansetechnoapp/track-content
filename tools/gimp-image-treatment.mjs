import { createHash, randomUUID } from "node:crypto";
import { copyFile, lstat, mkdir, readFile, realpath, rename, rm, stat, writeFile } from "node:fs/promises";
import { spawn, spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { terminateProcessTree } from "./local-process.mjs";
import { getMediaRoot, getProjectMediaDir } from "./media-path-resolver.mjs";
import { resolvePrimaryWorktreeRoot } from "./worktree-runtime.mjs";

const ROOT = path.resolve(fileURLToPath(new URL("../", import.meta.url)));
const MANIFEST_FORMAT = "track-content-gimp-image-treatment";
const REPORT_FORMAT = "track-content-gimp-image-treatment-report";
const PROTECTED_CLASSES = new Set(["interface", "chart", "diagram", "infographic", "document", "map", "logo", "text"]);
const IMAGE_EXTENSIONS = new Set([".png", ".jpg", ".jpeg", ".gif"]);
const MAX_ASSETS = 24;

function fail(message) {
  throw new Error(message);
}

function parseArgs(argv) {
  const values = {};
  const allowed = new Set(["--action", "--project-id", "--local-project-id", "--manifest"]);
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i];
    if (!allowed.has(flag) || values[flag]) fail(`Argument non reconnu ou répété : ${flag}`);
    const value = argv[i + 1];
    if (!value || value.startsWith("--")) fail(`Valeur manquante pour ${flag}`);
    values[flag] = value;
    i += 1;
  }
  const action = values["--action"] || "";
  if (!["preflight", "apply"].includes(action)) fail("Utilise --action preflight ou --action apply.");
  for (const flag of ["--project-id", "--local-project-id", "--manifest"]) {
    if (!values[flag]) fail(`Argument obligatoire : ${flag}`);
  }
  return {
    action,
    projectId: values["--project-id"],
    localProjectId: values["--local-project-id"],
    manifestPath: values["--manifest"],
  };
}

function isWithin(root, target) {
  const relative = path.relative(root, target);
  return relative !== "" && !relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative);
}

function isAtOrWithin(root, target) {
  const relative = path.relative(path.resolve(root), path.resolve(target));
  return relative === "" || (!relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative));
}

function resolveRelative(root, relative, label) {
  if (typeof relative !== "string" || !relative.trim() || path.isAbsolute(relative) || path.win32.isAbsolute(relative)) fail(`${label} doit être un chemin relatif.`);
  if (relative.split(/[\\/]/).some((part) => part === "..")) fail(`${label} ne peut pas sortir de son dossier autorisé.`);
  const resolved = path.resolve(root, relative);
  if (!isWithin(root, resolved)) fail(`${label} doit rester dans son dossier autorisé.`);
  return resolved;
}

function isReservedWindowsName(value) {
  return /^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(value);
}

function requireRunDirectory(value) {
  const name = requireText(value, "outputDirectory", 1);
  if (!/^[a-z0-9][a-z0-9_-]{0,79}$/.test(name) || isReservedWindowsName(name)) {
    fail("outputDirectory doit être un nom de run simple en minuscules, sans séparateur ni nom réservé Windows.");
  }
  return name;
}

function canonicalRoots({ env = process.env, cwd = ROOT, primaryWorktreeRoot } = {}) {
  const configuredProjectRoot = String(env.TRACK_CONTENT_PROJECT_ROOT || "").trim();
  if (configuredProjectRoot && !path.isAbsolute(configuredProjectRoot)) {
    fail("TRACK_CONTENT_PROJECT_ROOT doit désigner le dossier project/ canonique avec un chemin absolu.");
  }
  const primaryRoot = primaryWorktreeRoot || (configuredProjectRoot ? undefined : resolvePrimaryWorktreeRoot(cwd));
  const projectRoot = configuredProjectRoot
    ? path.resolve(configuredProjectRoot)
    : path.join(primaryRoot, "project");
  if (!path.isAbsolute(projectRoot) || path.basename(projectRoot).toLowerCase() !== "project") {
    fail("TRACK_CONTENT_PROJECT_ROOT doit désigner le dossier project/ canonique avec un chemin absolu.");
  }
  const resolverOptions = { env, cwd, primaryWorktreeRoot: primaryRoot };
  const mediaRoot = getMediaRoot(resolverOptions);
  return { projectRoot, repositoryRoot: path.dirname(projectRoot), mediaRoot, resolverOptions };
}

function assertSeparateRoots(projectRoot, mediaRoot, repositoryRoot) {
  if (isAtOrWithin(projectRoot, mediaRoot) || isAtOrWithin(mediaRoot, projectRoot)) {
    fail("La racine médias doit rester séparée de project/ pour éviter tout passage entre les deux racines.");
  }
  for (const name of ["project", "work", "analysis", "public"]) {
    const blockedRoot = path.join(repositoryRoot, name);
    if (isAtOrWithin(blockedRoot, mediaRoot)) {
      fail(`TRACK_CONTENT_MEDIA_ROOT ne peut pas placer les binaires sous ${name}/.`);
    }
  }
}

async function pathEntryExists(target) {
  try {
    await lstat(target);
    return true;
  } catch (error) {
    if (error?.code === "ENOENT") return false;
    throw error;
  }
}

function requireText(value, label, minimum = 3) {
  if (typeof value !== "string" || value.trim().length < minimum) fail(`${label} doit contenir au moins ${minimum} caractères utiles.`);
  return value.trim();
}

function requireNormalizedPoint(point, label) {
  if (!point || !Number.isFinite(point.x) || !Number.isFinite(point.y)
    || point.x < 0 || point.x > 1 || point.y < 0 || point.y > 1) {
    fail(`${label} doit utiliser des coordonnées x/y comprises entre 0 et 1.`);
  }
  return { x: point.x, y: point.y };
}

function requireColor(value, label) {
  if (typeof value !== "string" || !/^#[0-9a-f]{6}$/i.test(value)) fail(`${label} doit être une couleur hexadécimale #RRGGBB.`);
  return value.toUpperCase();
}

function validateEffect(effect, label) {
  if (!effect || !["focal-light", "directional-wash", "edge-vignette"].includes(effect.type)) {
    fail(`${label} : type autorisé : focal-light, directional-wash ou edge-vignette.`);
  }
  const color = requireColor(effect.color, `${label}.color`);
  const opacity = Number(effect.opacity);
  if (!Number.isFinite(opacity) || opacity <= 0 || opacity > 0.18) fail(`${label}.opacity doit être entre 0 et 0,18 pour préserver le détail source.`);
  if (effect.type === "focal-light") {
    const center = requireNormalizedPoint(effect.center, `${label}.center`);
    const radius = Number(effect.radius);
    if (!Number.isFinite(radius) || radius < 0.08 || radius > 1.2) fail(`${label}.radius doit être entre 0,08 et 1,2 de la dimension la plus courte.`);
    return { type: effect.type, color, opacity, center, radius };
  }
  if (effect.type === "directional-wash") {
    const from = requireNormalizedPoint(effect.from, `${label}.from`);
    const to = requireNormalizedPoint(effect.to, `${label}.to`);
    if (Math.hypot(from.x - to.x, from.y - to.y) < 0.2) fail(`${label} doit avoir une direction visible, avec un écart d’au moins 0,2.`);
    return { type: effect.type, color, opacity, from, to };
  }
  return { type: effect.type, color, opacity };
}

function validateAsset(asset, index) {
  const label = `assets[${index}]`;
  const id = requireText(asset?.id, `${label}.id`);
  if (!/^[a-z0-9][a-z0-9_-]{0,59}$/.test(id) || /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/.test(id)) {
    fail(`${label}.id doit être un identifiant simple en minuscules sans espace ni nom réservé Windows.`);
  }
  const assetClass = requireText(asset?.assetClass, `${label}.assetClass`).toLowerCase();
  const allowedClasses = new Set(["illustration", "photograph", "portrait", "product", ...PROTECTED_CLASSES]);
  if (!allowedClasses.has(assetClass)) fail(`${label}.assetClass n’est pas pris en charge.`);
  const storyFunction = requireText(asset?.storyFunction, `${label}.storyFunction`, 12);
  const visualFocus = requireText(asset?.visualFocus, `${label}.visualFocus`, 8);
  const protectedDetails = Array.isArray(asset?.protectedDetails) ? asset.protectedDetails.map((item, itemIndex) => requireText(item, `${label}.protectedDetails[${itemIndex}]`, 4)) : [];
  if (protectedDetails.length === 0) fail(`${label}.protectedDetails doit nommer au moins un détail à préserver.`);
  const signature = asset?.signature;
  const strategy = signature?.strategy;
  if (!["treat", "preserve"].includes(strategy)) fail(`${label}.signature.strategy doit être treat ou preserve.`);
  const name = requireText(signature?.name, `${label}.signature.name`, 4);
  const rationale = requireText(signature?.rationale, `${label}.signature.rationale`, 30);
  const effects = Array.isArray(signature?.effects) ? signature.effects.map((effect, effectIndex) => validateEffect(effect, `${label}.signature.effects[${effectIndex}]`)) : [];
  if (strategy === "preserve" && effects.length !== 0) fail(`${label} est en mode preserve et ne peut pas contenir d’effets.`);
  if (strategy === "treat" && (effects.length < 1 || effects.length > 2)) fail(`${label} doit choisir une ou deux interventions précises.`);
  if (PROTECTED_CLASSES.has(assetClass) && effects.length > 0) fail(`${label} (${assetClass}) doit préserver les données, les mots et les formes; choisis strategy=preserve.`);
  const focalPoint = asset.focalPoint ? requireNormalizedPoint(asset.focalPoint, `${label}.focalPoint`) : null;
  if (effects.length > 0 && !focalPoint) fail(`${label}.focalPoint est obligatoire pour guider la retouche.`);
  return {
    id,
    sceneId: requireText(asset.sceneId, `${label}.sceneId`),
    source: asset.source,
    assetClass,
    storyFunction,
    visualFocus,
    focalPoint,
    protectedDetails,
    signature: { strategy, name, rationale, effects },
  };
}

function readImageSize(buffer, extension) {
  if (extension === ".png") {
    if (buffer.length < 24 || buffer.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a" || buffer.toString("ascii", 12, 16) !== "IHDR") fail("PNG source illisible ou sans en-tête IHDR valide.");
    return { width: buffer.readUInt32BE(16), height: buffer.readUInt32BE(20), colorType: buffer[25] };
  }
  if (extension === ".gif") {
    if (buffer.length < 10 || !["GIF87a", "GIF89a"].includes(buffer.toString("ascii", 0, 6))) fail("GIF source illisible.");
    return { width: buffer.readUInt16LE(6), height: buffer.readUInt16LE(8), colorType: 3 };
  }
  if (extension === ".jpg" || extension === ".jpeg") {
    if (buffer.length < 4 || buffer[0] !== 0xff || buffer[1] !== 0xd8) fail("JPEG source illisible.");
    const frameMarkers = new Set([0xc0, 0xc1, 0xc2, 0xc3, 0xc5, 0xc6, 0xc7, 0xc9, 0xca, 0xcb, 0xcd, 0xce, 0xcf]);
    let offset = 2;
    while (offset + 4 < buffer.length) {
      if (buffer[offset] !== 0xff) { offset += 1; continue; }
      while (buffer[offset] === 0xff) offset += 1;
      const marker = buffer[offset];
      offset += 1;
      if ([0xd8, 0xd9, 0x01, ...Array.from({ length: 8 }, (_, index) => 0xd0 + index)].includes(marker)) continue;
      if (offset + 2 > buffer.length) break;
      const length = buffer.readUInt16BE(offset);
      if (length < 2 || offset + length > buffer.length) break;
      if (frameMarkers.has(marker) && length >= 8) {
        const components = buffer[offset + 7];
        return { height: buffer.readUInt16BE(offset + 3), width: buffer.readUInt16BE(offset + 5), colorType: components === 1 ? 0 : 2 };
      }
      offset += length;
    }
    fail("JPEG source : dimensions introuvables dans les marqueurs de frame.");
  }
  fail("Format d’image non pris en charge. Utilise PNG, JPEG ou GIF.");
}

function toProjectRelative(projectRoot, absolute) {
  return path.relative(projectRoot, absolute).split(path.sep).join("/");
}

async function existingFile(root, relative, label) {
  const candidate = resolveRelative(root, relative, label);
  const real = await realpath(candidate);
  if (!isWithin(root, real)) fail(`${label} sort de son dossier canonique via un lien symbolique.`);
  const info = await stat(real);
  if (!info.isFile()) fail(`${label} n’est pas un fichier.`);
  return real;
}

async function verifyExistingAncestors(root, target, label = "Le chemin") {
  if (!isWithin(root, target)) fail(`${label} doit rester dans sa racine canonique.`);
  const relative = path.relative(root, target);
  let current = root;
  for (const segment of relative.split(path.sep).filter(Boolean)) {
    current = path.join(current, segment);
    try {
      const real = await realpath(current);
      if (!isWithin(root, real)) fail(`${label} traverse un lien symbolique qui sort de sa racine canonique.`);
      const info = await stat(real);
      if (!info.isDirectory()) fail(`${label} traverse un fichier qui n’est pas un dossier.`);
    } catch (error) {
      if (error?.code === "ENOENT") return;
      throw error;
    }
  }
}

async function ensureDirectoryWithin(root, target, label) {
  await verifyExistingAncestors(root, target, label);
  let current = root;
  for (const segment of path.relative(root, target).split(path.sep).filter(Boolean)) {
    current = path.join(current, segment);
    await mkdir(current).catch((error) => {
      if (error?.code !== "EEXIST") throw error;
    });
    const real = await realpath(current);
    if (!isWithin(root, real)) fail(`${label} traverse un lien symbolique qui sort de sa racine canonique.`);
    const info = await stat(real);
    if (!info.isDirectory()) fail(`${label} contient un élément qui n’est pas un dossier.`);
  }
}

async function requireDirectory(target, label, parentRoot = null, { rejectSymlink = false } = {}) {
  const entry = await lstat(target);
  if (rejectSymlink && entry.isSymbolicLink()) fail(`${label} ne peut pas être un lien symbolique.`);
  const real = await realpath(target);
  const info = await stat(real);
  if (!info.isDirectory()) fail(`${label} n’est pas un dossier.`);
  if (parentRoot && !isWithin(parentRoot, real)) fail(`${label} sort de sa racine canonique via un lien symbolique.`);
  return real;
}

export async function loadManifest(args, options = {}) {
  if (!/^\d{8}$/.test(args.localProjectId)) fail("local-project-id doit être le numéro à huit chiffres du dossier project/.");
  if (!/^projet-[a-z0-9-]+$/i.test(args.projectId)) fail("project-id doit être l’identifiant Studio de Info.md.");
  const roots = canonicalRoots(options);
  const projectRegistryRoot = await requireDirectory(roots.projectRoot, "TRACK_CONTENT_PROJECT_ROOT");
  const repositoryRoot = path.dirname(projectRegistryRoot);
  const mediaRoot = await requireDirectory(roots.mediaRoot, "TRACK_CONTENT_MEDIA_ROOT");
  assertSeparateRoots(projectRegistryRoot, mediaRoot, repositoryRoot);

  const projectDirectory = path.join(projectRegistryRoot, args.localProjectId);
  const projectEntry = await lstat(projectDirectory).catch((error) => {
    if (error?.code === "ENOENT") fail(`Dossier project/${args.localProjectId} introuvable dans le registre canonique.`);
    throw error;
  });
  if (projectEntry.isSymbolicLink() || !projectEntry.isDirectory()) fail(`project/${args.localProjectId} doit être un dossier canonique sans lien symbolique.`);
  const projectReal = await requireDirectory(projectDirectory, `project/${args.localProjectId}`, projectRegistryRoot);
  const productionRoot = await requireDirectory(path.join(projectReal, "production"), "production/", projectReal);
  const manifestCandidate = resolveRelative(repositoryRoot, args.manifestPath, "manifest");
  const manifestFile = await realpath(manifestCandidate);
  if (!isWithin(productionRoot, manifestFile)) fail("Le manifeste doit se trouver sous production/ du projet canonique demandé.");
  if (!(await stat(manifestFile)).isFile()) fail("Le manifeste n’est pas un fichier.");
  const manifestBytes = await readFile(manifestFile);
  let manifest;
  try { manifest = JSON.parse(manifestBytes.toString("utf8")); } catch { fail("Le manifeste JSON est invalide."); }
  if (manifest?.format !== MANIFEST_FORMAT || manifest?.schemaVersion !== 1) fail(`Le manifeste doit utiliser ${MANIFEST_FORMAT}, schemaVersion 1.`);
  if (manifest.localProjectId !== args.localProjectId || manifest.projectId !== args.projectId) fail("Les identifiants du manifeste ne correspondent pas au projet sélectionné.");
  const infoPath = await existingFile(projectReal, "Info.md", "Info.md");
  const info = await readFile(infoPath, "utf8");
  const registeredId = info.match(/Identifiant Studio[^\r\n]*?:\s*`([^`]+)`/i)?.[1];
  if (registeredId !== args.projectId) fail("project-id ne correspond pas à l’identifiant Studio inscrit dans Info.md.");

  const context = manifest.context;
  if (!context || typeof context !== "object") fail("context est obligatoire; l’agent doit expliquer ce qu’il a lu et compris du projet.");
  requireText(context.summary, "context.summary", 60);
  requireText(context.visualDirection, "context.visualDirection", 12);
  if ([context.summary, context.visualDirection, context.styleContinuity].some((value) => /replace (this|with)|à remplacer|à compléter/i.test(String(value || "")))) {
    fail("Remplace les textes d’exemple par une lecture réelle du projet avant le préflight.");
  }
  if (!Array.isArray(context.documentsRead)) fail("context.documentsRead doit lister les documents réellement lus par l’agent.");
  const documentPaths = [];
  for (const [index, item] of context.documentsRead.entries()) {
    const file = requireText(item, `context.documentsRead[${index}]`);
    const absolute = await existingFile(projectReal, file, `context.documentsRead[${index}]`);
    const sha256 = createHash("sha256").update(await readFile(absolute)).digest("hex");
    documentPaths.push({ relative: file, absolute, sha256 });
  }
  const documents = new Set(documentPaths.map(({ relative }) => relative.replaceAll("\\", "/")));
  for (const required of ["Info.md", "plan.md"]) {
    if (!documents.has(required)) fail(`context.documentsRead doit inclure ${required}.`);
  }
  for (const optional of ["Prompts.md", "production/storyboard.md"]) {
    try {
      await stat(path.join(projectReal, optional));
      if (!documents.has(optional)) fail(`Lis ${optional}, puis ajoute-le à context.documentsRead.`);
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
  }

  requireText(context.styleContinuity, "context.styleContinuity", 15);
  if (!Array.isArray(manifest.assets) || manifest.assets.length < 1 || manifest.assets.length > MAX_ASSETS) {
    fail(`assets doit contenir de 1 à ${MAX_ASSETS} images.`);
  }
  const mediaProjectDirectory = path.join(mediaRoot, args.localProjectId);
  const mediaProjectEntry = await lstat(mediaProjectDirectory).catch((error) => {
    if (error?.code === "ENOENT") fail(`Le dossier medias/${args.localProjectId} est introuvable.`);
    throw error;
  });
  if (mediaProjectEntry.isSymbolicLink() || !mediaProjectEntry.isDirectory()) fail(`medias/${args.localProjectId} doit être un dossier réel, sans lien symbolique.`);
  const mediaProjectRoot = await requireDirectory(mediaProjectDirectory, `medias/${args.localProjectId}`, mediaRoot);
  const mediaImagePath = getProjectMediaDir(args.localProjectId, "01_sources/images", roots.resolverOptions);
  const mediaImageRoot = await requireDirectory(mediaImagePath, `medias/${args.localProjectId}/01_sources/images/`, mediaProjectRoot);
  const mediaOutputPath = getProjectMediaDir(args.localProjectId, "02_generations/retouches_gimp", roots.resolverOptions);
  const outputBase = path.join(mediaRoot, args.localProjectId, "02_generations", "retouches_gimp");
  const resolverMediaRoot = path.resolve(roots.mediaRoot);
  if (!isWithin(resolverMediaRoot, mediaImagePath)
    || !isWithin(resolverMediaRoot, mediaOutputPath)
    || !isWithin(mediaProjectRoot, outputBase)
    || path.resolve(mediaOutputPath) === path.resolve(mediaImagePath)) {
    fail("Les chemins d’entrée et de sortie GIMP doivent rester dans leurs catégories dédiées du hub média.");
  }
  const assets = [];
  const ids = new Set();
  const signatureNames = new Set();
  const treatmentFingerprints = new Set();
  for (const [index, rawAsset] of manifest.assets.entries()) {
    const asset = validateAsset(rawAsset, index);
    if (ids.has(asset.id)) fail(`Identifiant d’image dupliqué : ${asset.id}.`);
    ids.add(asset.id);
    if (asset.signature.strategy === "treat") {
      const signatureKey = asset.signature.name.toLocaleLowerCase("fr");
      if (signatureNames.has(signatureKey)) fail(`Chaque image traitée doit avoir un nom d’intervention propre; doublon : ${asset.signature.name}.`);
      signatureNames.add(signatureKey);
      const fingerprint = JSON.stringify(asset.signature.effects);
      if (treatmentFingerprints.has(fingerprint)) fail(`${asset.id} reprend à l’identique une intervention d’une autre image; varie son intention, sa géométrie ou sa couleur.`);
      treatmentFingerprints.add(fingerprint);
    }
    const sourcePath = await existingFile(mediaImageRoot, rawAsset.source, `${asset.id}.source`);
    const extension = path.extname(sourcePath).toLowerCase();
    if (!IMAGE_EXTENSIONS.has(extension)) fail(`${asset.id}.source doit être une image PNG, JPEG ou GIF.`);
    const sourceBytes = await readFile(sourcePath);
    const size = readImageSize(sourceBytes, extension);
    if (!size.width || !size.height || size.width * size.height > 50_000_000) fail(`${asset.id} dépasse la limite de 50 mégapixels ou a des dimensions invalides.`);
    assets.push({
      ...asset,
      sourceAbsolute: sourcePath,
      sourceRelative: `medias/${toProjectRelative(mediaRoot, sourcePath)}`,
      sourceSha256: createHash("sha256").update(sourceBytes).digest("hex"),
      requiresRgbConversion: asset.signature.effects.length > 0 && ![2, 6].includes(size.colorType),
      ...size,
    });
  }

  const runDirectory = requireRunDirectory(manifest.outputDirectory);
  const outputAbsolute = path.join(outputBase, runDirectory);
  const outputRelative = `medias/${toProjectRelative(mediaRoot, outputAbsolute)}`;
  const reportBase = path.join(productionRoot, "gimp-image-treatment");
  const reportAbsolute = path.join(reportBase, runDirectory);
  const reportRelative = toProjectRelative(projectReal, reportAbsolute);
  await verifyExistingAncestors(mediaProjectRoot, path.dirname(outputAbsolute), "Le dossier des exports PNG/XCF");
  await verifyExistingAncestors(productionRoot, reportBase, "Le dossier des rapports");
  const manifestHash = createHash("sha256").update(manifestBytes).digest("hex");
  return {
    manifest,
    manifestFile,
    manifestRelative: toProjectRelative(projectReal, manifestFile),
    manifestHash,
    projectRoot: projectReal,
    productionRoot,
    mediaRoot,
    mediaProjectRoot,
    mediaImageRoot,
    outputAbsolute,
    outputRelative,
    reportAbsolute,
    reportRelative,
    contextDocuments: documentPaths.map(({ relative }) => relative.replaceAll("\\", "/")),
    contextDocumentFingerprints: documentPaths.map(({ relative, absolute, sha256 }) => ({
      path: relative.replaceAll("\\", "/"),
      resolvedPath: toProjectRelative(projectReal, absolute),
      sha256,
    })),
    assets,
  };
}

function candidatePaths() {
  const names = process.platform === "win32"
    ? ["gimp-console.exe", "gimp-console-3.0.exe", "gimp-console-3.2.exe"]
    : ["gimp-console-3.0", "gimp-console", "gimp-console-3.2"];
  const paths = [];
  const envPath = process.env.GIMP_CONSOLE_EXE?.trim();
  if (envPath) paths.push(envPath);
  for (const directory of (process.env.PATH || "").split(path.delimiter).filter(Boolean)) {
    for (const name of names) paths.push(path.join(directory, name));
  }
  if (process.platform === "win32") {
    for (const root of [process.env.ProgramFiles, process.env["ProgramFiles(x86)"]].filter(Boolean)) {
      paths.push(...names.map((name) => path.join(root, "GIMP 3", "bin", name)));
      paths.push(...names.map((name) => path.join(root, "GIMP 3.0", "bin", name)));
    }
  } else {
    paths.push("/usr/bin/gimp-console-3.0", "/usr/local/bin/gimp-console-3.0");
  }
  return [...new Set(paths)];
}

async function findGimp() {
  for (const candidate of candidatePaths()) {
    try {
      const info = await stat(candidate);
      if (!info.isFile()) continue;
      const result = spawnSync(candidate, ["--version"], { encoding: "utf8", windowsHide: true, timeout: 15_000 });
      const output = `${result.stdout || ""}\n${result.stderr || ""}`;
      const version = output.match(/GIMP\s+(\d+\.\d+(?:\.\d+)?)/i)?.[1] || "";
      if (result.error || result.status !== 0 || !version || Number(version.split(".")[0]) < 3) continue;
      return { executable: candidate, version };
    } catch {
      // Continue through PATH and the documented Windows install locations.
    }
  }
  return null;
}

function svgForEffect(effect, width, height) {
  const minDimension = Math.min(width, height);
  let shape;
  if (effect.type === "focal-light") {
    const cx = effect.center.x * width;
    const cy = effect.center.y * height;
    const radius = effect.radius * minDimension;
    shape = `<defs><radialGradient id="wash" gradientUnits="userSpaceOnUse" cx="${cx}" cy="${cy}" r="${radius}"><stop offset="0" stop-color="${effect.color}" stop-opacity="${effect.opacity}"/><stop offset="1" stop-color="${effect.color}" stop-opacity="0"/></radialGradient></defs><rect width="${width}" height="${height}" fill="url(#wash)"/>`;
  } else if (effect.type === "directional-wash") {
    const x1 = effect.from.x * width;
    const y1 = effect.from.y * height;
    const x2 = effect.to.x * width;
    const y2 = effect.to.y * height;
    shape = `<defs><linearGradient id="wash" gradientUnits="userSpaceOnUse" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"><stop offset="0" stop-color="${effect.color}" stop-opacity="${effect.opacity}"/><stop offset="1" stop-color="${effect.color}" stop-opacity="0"/></linearGradient></defs><rect width="${width}" height="${height}" fill="url(#wash)"/>`;
  } else {
    const radius = Math.hypot(width / 2, height / 2);
    shape = `<defs><radialGradient id="wash" gradientUnits="userSpaceOnUse" cx="${width / 2}" cy="${height / 2}" r="${radius}"><stop offset="0.64" stop-color="${effect.color}" stop-opacity="0"/><stop offset="1" stop-color="${effect.color}" stop-opacity="${effect.opacity}"/></radialGradient></defs><rect width="${width}" height="${height}" fill="url(#wash)"/>`;
  }
  return `<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" width="${width}px" height="${height}px" viewBox="0 0 ${width} ${height}">${shape}</svg>\n`;
}

function schemeString(value) {
  return `"${String(value).replaceAll("\\", "\\\\").replaceAll('"', '\\"').replace(/[\r\n\u0000-\u001f]/g, " ")}"`;
}

function schemePath(value) {
  return schemeString(String(value).replaceAll("\\", "/"));
}

function buildScript(assets, stagingDirectory) {
  const expressions = [];
  for (const asset of assets) {
    const image = `(gimp-file-load #:run-mode RUN-NONINTERACTIVE #:file ${schemePath(asset.sourceAbsolute)})`;
    expressions.push(`(let* ((image ${image}))
      (if (not image) (error ${schemeString("Impossible de charger " + asset.id)}))
      (begin
        ${asset.requiresRgbConversion ? "(gimp-image-convert-rgb image)" : ""}
        ${asset.signature.effects.map((effect, index) => {
          const svgFile = path.join(stagingDirectory, "layers", `${asset.id}-${String(index + 1).padStart(2, "0")}.svg`);
          const layerName = `${asset.signature.name} · ${effect.type}`;
          return `(let* ((layer (gimp-file-load-layer #:run-mode RUN-NONINTERACTIVE #:image image #:file ${schemePath(svgFile)})))
          (if (not layer) (error ${schemeString("Impossible de charger la couche " + layerName)}))
          (begin (gimp-image-insert-layer image layer -1 0) (gimp-item-set-name layer ${schemeString(layerName)}))))`;
        }).join("\n        ")}
        (gimp-file-save #:run-mode RUN-NONINTERACTIVE #:image image #:drawables (gimp-image-get-layers image) #:file ${schemePath(path.join(stagingDirectory, `${asset.id}.xcf`))})
        (gimp-file-save #:run-mode RUN-NONINTERACTIVE #:image image #:drawables (gimp-image-get-layers image) #:file ${schemePath(path.join(stagingDirectory, `${asset.id}.png`))})
        (gimp-image-delete image))))`);
  }
  return `(script-fu-use-v3)\n${expressions.join("\n")}\n(gimp-message "TRACK_CONTENT_GIMP_IMAGE_TREATMENT_COMPLETE")\n`;
}

function runProcess(executable, args, timeoutMs = 20 * 60 * 1000) {
  return new Promise((resolve, reject) => {
    let stdout = "";
    let stderr = "";
    const child = spawn(executable, args, { cwd: ROOT, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
    const timer = setTimeout(() => {
      terminateProcessTree(child);
      reject(new Error(`GIMP a dépassé ${Math.round(timeoutMs / 60_000)} minutes.`));
    }, timeoutMs);
    child.stdout.on("data", (chunk) => { stdout = `${stdout}${chunk.toString()}`.slice(-60_000); });
    child.stderr.on("data", (chunk) => { stderr = `${stderr}${chunk.toString()}`.slice(-30_000); });
    child.once("error", (error) => { clearTimeout(timer); reject(error); });
    child.once("close", (code, signal) => {
      clearTimeout(timer);
      resolve({ code: code ?? -1, signal: signal ?? null, stdout, stderr });
    });
  });
}

async function readRegularFileWithin(root, file, label) {
  const entry = await lstat(file);
  if (entry.isSymbolicLink() || !entry.isFile()) fail(`${label} doit être un fichier régulier, sans lien symbolique.`);
  const real = await realpath(file);
  if (!isWithin(root, real)) fail(`${label} sort de sa racine canonique via un lien symbolique.`);
  return readFile(real);
}

async function verifyPng(root, file, expected) {
  const bytes = await readRegularFileWithin(root, file, path.basename(file));
  const actual = readImageSize(bytes, ".png");
  if (bytes.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a" || actual.width !== expected.width || actual.height !== expected.height) {
    fail(`PNG produit invalide ou dimensions modifiées : ${path.basename(file)}.`);
  }
  return createHash("sha256").update(bytes).digest("hex");
}

async function preflight(args) {
  const loaded = await loadManifest(args);
  const gimp = await findGimp();
  if (await pathEntryExists(loaded.outputAbsolute)) fail(`Le dossier de sortie existe déjà : ${loaded.outputRelative}. Choisis un nouveau outputDirectory.`);
  if (await pathEntryExists(loaded.reportAbsolute)) fail(`Le dossier de rapport existe déjà : ${loaded.reportRelative}. Choisis un nouveau outputDirectory.`);
  await verifyExistingAncestors(loaded.mediaProjectRoot, path.dirname(loaded.outputAbsolute), "Le dossier des exports PNG/XCF");
  await verifyExistingAncestors(loaded.productionRoot, path.dirname(loaded.reportAbsolute), "Le dossier des rapports");
  if (!gimp) fail("GIMP 3 est introuvable. Installe GIMP 3 ou renseigne GIMP_CONSOLE_EXE; aucun traitement de remplacement n’est lancé.");
  return {
    action: "preflight",
    gimp: { version: gimp.version, executable: path.basename(gimp.executable), batchInterpreter: "plug-in-script-fu-eval" },
    project: { localProjectId: args.localProjectId, projectId: args.projectId },
    contextDocuments: loaded.contextDocuments,
    manifest: loaded.manifestRelative,
    manifestSha256: loaded.manifestHash,
    contextDocumentFingerprints: loaded.contextDocumentFingerprints,
    outputDirectory: loaded.outputRelative,
    reportDirectory: loaded.reportRelative,
    assets: loaded.assets.map((asset) => ({ id: asset.id, source: asset.sourceRelative, sourceSha256: asset.sourceSha256, width: asset.width, height: asset.height, rgbConversionInGimp: asset.requiresRgbConversion, strategy: asset.signature.strategy, intervention: asset.signature.name })),
  };
}

async function apply(args) {
  const plan = await preflight(args);
  const loaded = await loadManifest(args);
  if (loaded.manifestHash !== plan.manifestSha256) fail("Le manifeste a changé entre le préflight et le lancement; relance le précontrôle.");
  if (JSON.stringify(loaded.contextDocumentFingerprints) !== JSON.stringify(plan.contextDocumentFingerprints)) {
    fail("Un document de contexte a changé entre le préflight et le lancement; relance le précontrôle.");
  }
  const plannedAssets = new Map(plan.assets.map((asset) => [asset.id, { source: asset.source, sha256: asset.sourceSha256 }]));
  for (const asset of loaded.assets) {
    const planned = plannedAssets.get(asset.id);
    if (!planned || planned.source !== asset.sourceRelative || planned.sha256 !== asset.sourceSha256) {
      fail(`La source ${asset.id} a changé entre le préflight et le lancement; relance le précontrôle.`);
    }
  }
  const gimp = await findGimp();
  const parent = path.dirname(loaded.outputAbsolute);
  const reportParent = path.dirname(loaded.reportAbsolute);
  await ensureDirectoryWithin(loaded.mediaProjectRoot, parent, "Le dossier des exports PNG/XCF");
  await ensureDirectoryWithin(loaded.productionRoot, reportParent, "Le dossier des rapports");
  const stagingDirectory = path.join(parent, `.gimp-image-treatment-${randomUUID()}.staging`);
  const reportStagingDirectory = path.join(reportParent, `.gimp-image-treatment-${randomUUID()}.staging`);
  let scriptPath = "";
  try {
    await mkdir(stagingDirectory);
    await mkdir(path.join(stagingDirectory, "layers"));
    await mkdir(path.join(stagingDirectory, "sources"));
    await mkdir(reportStagingDirectory);
    const gimpAssets = [];
    for (const asset of loaded.assets) {
      const sourceSnapshot = path.join(stagingDirectory, "sources", `${asset.id}${path.extname(asset.sourceAbsolute).toLowerCase()}`);
      await copyFile(asset.sourceAbsolute, sourceSnapshot);
      const sourceSnapshotBytes = await readRegularFileWithin(stagingDirectory, sourceSnapshot, `copie temporaire de ${asset.id}`);
      const snapshotSha256 = createHash("sha256").update(sourceSnapshotBytes).digest("hex");
      if (snapshotSha256 !== asset.sourceSha256) fail(`La source ${asset.id} a changé après le préflight; relance le précontrôle.`);
      gimpAssets.push({ ...asset, sourceAbsolute: sourceSnapshot });
      for (const [index, effect] of asset.signature.effects.entries()) {
        const svgPath = path.join(stagingDirectory, "layers", `${asset.id}-${String(index + 1).padStart(2, "0")}.svg`);
        await writeFile(svgPath, svgForEffect(effect, asset.width, asset.height), "utf8");
      }
    }
    scriptPath = path.join(stagingDirectory, "batch.scm");
    await writeFile(scriptPath, buildScript(gimpAssets, stagingDirectory), "utf8");
    const batch = `(load ${schemePath(scriptPath)})`;
    const result = await runProcess(gimp.executable, [
      "--new-instance",
      "--no-interface",
      "--console-messages",
      "--batch-interpreter=plug-in-script-fu-eval",
      `--batch=${batch}`,
      "--quit",
    ]);
    const batchOutput = `${result.stdout}\n${result.stderr}`;
    if (result.code !== 0 || !batchOutput.includes("TRACK_CONTENT_GIMP_IMAGE_TREATMENT_COMPLETE")) {
      fail(`La passe GIMP n’a pas confirmé sa fin (code ${result.code}).\n${result.stderr || result.stdout}`);
    }

    const afterGimp = await loadManifest(args);
    if (afterGimp.manifestHash !== loaded.manifestHash) fail("Le manifeste a changé pendant la passe GIMP; les exports ne seront pas publiés.");
    if (JSON.stringify(afterGimp.contextDocumentFingerprints) !== JSON.stringify(loaded.contextDocumentFingerprints)) {
      fail("Un document de contexte a changé pendant la passe GIMP; les exports ne seront pas publiés.");
    }
    const afterGimpAssets = new Map(afterGimp.assets.map((asset) => [asset.id, asset]));
    await requireDirectory(stagingDirectory, "Le dossier temporaire des exports", loaded.mediaProjectRoot, { rejectSymlink: true });
    await requireDirectory(reportStagingDirectory, "Le dossier temporaire des rapports", loaded.productionRoot, { rejectSymlink: true });
    const reportAssets = [];
    for (const asset of loaded.assets) {
      const sourceAfter = afterGimpAssets.get(asset.id);
      if (!sourceAfter || path.resolve(sourceAfter.sourceAbsolute) !== path.resolve(asset.sourceAbsolute)
        || sourceAfter.sourceSha256 !== asset.sourceSha256) {
        fail(`La source ${asset.id} a changé ou traverse un lien symbolique différent pendant la passe GIMP.`);
      }
      const sourceSha256After = sourceAfter.sourceSha256;
      const pngPath = path.join(stagingDirectory, `${asset.id}.png`);
      const xcfPath = path.join(stagingDirectory, `${asset.id}.xcf`);
      const pngSha256 = await verifyPng(stagingDirectory, pngPath, asset);
      const xcfBytes = await readRegularFileWithin(stagingDirectory, xcfPath, `${asset.id}.xcf`);
      if (xcfBytes.length < 8 || !xcfBytes.toString("ascii", 0, 8).startsWith("gimp xcf")) fail(`XCF GIMP manquant ou invalide : ${asset.id}.xcf.`);
      reportAssets.push({
        id: asset.id,
        sceneId: asset.sceneId,
        sourcePath: asset.sourceRelative,
        sourceSha256: asset.sourceSha256,
        sourceSha256After,
        pngPath: `${loaded.outputRelative}/${asset.id}.png`,
        pngSha256,
        xcfPath: `${loaded.outputRelative}/${asset.id}.xcf`,
        xcfSha256: createHash("sha256").update(xcfBytes).digest("hex"),
        dimensions: { width: asset.width, height: asset.height },
        rgbConversionInGimp: asset.requiresRgbConversion,
        assetClass: asset.assetClass,
        storyFunction: asset.storyFunction,
        visualFocus: asset.visualFocus,
        protectedDetails: asset.protectedDetails,
        signature: asset.signature,
      });
    }
    await rm(scriptPath, { force: true });
    const report = {
      format: REPORT_FORMAT,
      schemaVersion: 1,
      status: "gimp-export-verified",
      createdAt: new Date().toISOString(),
      localProjectId: args.localProjectId,
      projectId: args.projectId,
      gimp: { version: gimp.version, exitCode: result.code, batchMarker: "TRACK_CONTENT_GIMP_IMAGE_TREATMENT_COMPLETE" },
      manifestPath: loaded.manifestRelative,
      manifestSha256: loaded.manifestHash,
      contextDocuments: loaded.contextDocuments,
      outputDirectory: loaded.outputRelative,
      assets: reportAssets,
      review: {
        visualReviewRequired: true,
        status: "pending",
        reviewer: "",
        notes: "",
        checks: { nativeSize: false, protectedDetails: false, sequenceContinuity: false, signatureDistinct: false },
        checklist: ["Comparer original et export à taille native", "Vérifier sujet, identité, texte, logos et détails protégés", "Contrôler la cohérence avec les scènes voisines", "Confirmer que l’intervention renforce le beat sans ressembler à un preset répété"],
      },
    };
    await rm(path.join(stagingDirectory, "sources"), { recursive: true, force: true });
    const reportFile = path.join(reportStagingDirectory, "gimp-image-treatment-report.json");
    const snapshotFile = path.join(reportStagingDirectory, "manifest.snapshot.json");
    await writeFile(reportFile, `${JSON.stringify(report, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
    await writeFile(snapshotFile, `${JSON.stringify(loaded.manifest, null, 2)}\n`, { encoding: "utf8", flag: "wx" });
    await rename(stagingDirectory, loaded.outputAbsolute);
    try {
      await rename(reportStagingDirectory, loaded.reportAbsolute);
    } catch (error) {
      await rm(loaded.outputAbsolute, { recursive: true, force: true }).catch(() => undefined);
      throw error;
    }
    return {
      ...plan,
      action: "apply",
      status: report.status,
      report: `${loaded.reportRelative}/gimp-image-treatment-report.json`,
      assets: reportAssets.map(({ id, pngPath, xcfPath, pngSha256 }) => ({ id, pngPath, xcfPath, pngSha256 })),
      review: report.review,
    };
  } catch (error) {
    await rm(stagingDirectory, { recursive: true, force: true }).catch(() => undefined);
    await rm(reportStagingDirectory, { recursive: true, force: true }).catch(() => undefined);
    throw error;
  }
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const result = args.action === "preflight" ? await preflight(args) : await apply(args);
  process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
}

export { main };

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  main().catch((error) => {
    process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
    process.exitCode = 1;
  });
}
