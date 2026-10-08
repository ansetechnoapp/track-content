import { lstat, realpath } from "node:fs/promises";
import path from "node:path";

function isInside(parent, child) {
  const relative = path.relative(path.resolve(parent), path.resolve(child));
  return relative === "" || (!relative.startsWith(`..${path.sep}`) && relative !== ".." && !path.isAbsolute(relative));
}

export async function assertNoSymlinkPath(root, target, expectedKind, label = "Chemin") {
  const rootPath = path.resolve(root);
  const targetPath = path.resolve(target);
  if (!isInside(rootPath, targetPath)) throw new Error(`${label} sort du dossier de projet.`);

  const rootInfo = await lstat(rootPath);
  if (!rootInfo.isDirectory() || rootInfo.isSymbolicLink()) throw new Error(`La racine de ${label.toLowerCase()} doit être un dossier régulier.`);

  let current = rootPath;
  const segments = path.relative(rootPath, targetPath).split(path.sep).filter(Boolean);
  if (!segments.length) throw new Error(`${label} ne peut pas désigner la racine du projet.`);
  for (const [index, segment] of segments.entries()) {
    current = path.join(current, segment);
    const info = await lstat(current);
    const last = index === segments.length - 1;
    if (info.isSymbolicLink()) throw new Error(`${label} contient un lien symbolique.`);
    if (!last && !info.isDirectory()) throw new Error(`Un parent de ${label.toLowerCase()} n’est pas un dossier.`);
    if (last && expectedKind === "file" && !info.isFile()) throw new Error(`${label} doit être un fichier régulier.`);
    if (last && expectedKind === "directory" && !info.isDirectory()) throw new Error(`${label} doit être un dossier régulier.`);
  }

  const [realRoot, realTarget] = await Promise.all([realpath(rootPath), realpath(targetPath)]);
  if (!isInside(realRoot, realTarget)) throw new Error(`${label} sort du projet après résolution des chemins.`);
  return realTarget;
}
