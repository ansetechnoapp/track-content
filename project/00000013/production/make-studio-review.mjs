import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const productionRoot = path.dirname(fileURLToPath(import.meta.url));
const projectRoot = path.resolve(productionRoot, '..');
const projectId = 'projet-f51d50ce-4c24-470f-b11e-9aeceff8e95f';
const beatData = [
  ['Situer le lieu, le travail et le point de vue fictif.', 'La meule, le four et l’apprentie sont réunis dans un plan d’ensemble; le repère temporel reste prudent.', '00:00–00:02 : rapprochement lent de 2 % vers la meule; le carton se stabilise tôt et reste immobile.'],
  ['Montrer la tâche répétitive de la meule.', 'Le grain au premier plan donne un foyer lisible et conduit vers la pierre tournante.', '00:02–00:04 : glissement court le long du grain; raccord de forme par le cercle de la meule.'],
  ['Faire sentir le travail des mains.', 'Mains, pâte et pains sont les seuls éléments dominants.', '00:04–00:06 : pan latéral lent des mains à la pâte; texte fixe pendant sa lecture.'],
  ['Installer la fournée avant le changement.', 'La pelle forme une diagonale simple entre l’apprentie, le pain et le four.', '00:06–00:08 : avancer doucement le long de la pelle puis maintenir sur les pains.'],
  ['Signaler le premier trouble.', 'Les ustensiles qui oscillent et la farine renversée montrent le tremblement sans montrer une destruction.', '00:08–00:10 : secousse mesurée au début, amortie avant la fin du beat; aucun mouvement sous le texte tenu.'],
  ['Révéler le volcan depuis le point de vue de l’apprentie.', 'Le profil et l’embrasure relient le personnage au panache lointain.', '00:10–00:12 : coupe nette puis rapprochement léger du Vésuve; garder la taille du panache crédible.'],
  ['Montrer les premières chutes claires.', 'Quelques pierres sur le seuil distinguent la pierre ponce d’un nuage de cendres uniforme.', '00:12–00:14 : faire apparaître quelques pierres en cascade courte; maintenir l’image pour la lecture.'],
  ['Faire comprendre l’accumulation sur les toits.', 'Les lignes de toiture et les habitants donnent l’échelle à la chute.', '00:14–00:16 : pan lent sur les tuiles; mouvement des pierres discret et orienté vers le bas.'],
  ['Montrer la contrainte du poids.', 'La poutre fléchie et la poussière rendent la pression visible sans montrer une victime.', '00:16–00:18 : incliner doucement vers la poutre; un seul filet de poussière, pas d’effondrement complet.'],
  ['Ouvrir la boulangerie vers la rue.', 'Le seuil cadre le passage de l’atelier vers les autres habitants.', '00:18–00:20 : léger recul qui accompagne le pas vers la rue; garder le sens de déplacement.'],
  ['Créer une pause et relier pain et pierre ponce.', 'Les formes rondes sont comparables; aucune phrase ne concurrence l’image.', '00:20–00:22 : rapprochement très lent de 2–3 % puis maintien; aucun carton ni accent sonore.'],
  ['Terminer en distinguant la fiction du fait.', 'Le plan large revient à la ville et au volcan; la silhouette reste anonyme.', '00:22–00:24 : élargissement léger puis maintien final; fin sans fondu sonore.'],
];
const captions = [
  'POV : tu aides à la boulangerie. (repère : Pompéi · 79 apr. J.-C.)',
  'Tu fais tourner la meule.',
  'Tu pétris. Tu enfournes.',
  'La fournée est presque prête.',
  'Puis, le sol tremble.',
  'Le Vésuve entre en éruption.',
  'La pierre ponce tombe.',
  'Les lapilli gagnent les toits.',
  'Leur poids fait céder les toits.',
  "Tu quittes l'atelier.",
  'Sans texte : pause visuelle.',
  'Personnage fictif · éruption réelle.',
];

const frames = [];
const uniqueHashes = new Set();
for (let index = 0; index < 12; index += 1) {
  const order = index + 1;
  const pathFromProject = `production/design-frames/scene-01/frame-${String(order).padStart(2, '0')}.png`;
  const bytes = await readFile(path.join(projectRoot, pathFromProject));
  const sha256 = createHash('sha256').update(bytes).digest('hex');
  if (uniqueHashes.has(sha256)) throw new Error(`La frame ${order} est identique à une autre frame.`);
  uniqueHashes.add(sha256);
  frames.push({
    order,
    path: pathFromProject,
    sha256,
    intent: `Beat ${String(order).padStart(2, '0')} — ${beatData[index][0]} Texte proposé : « ${captions[index]} »`,
    visualRationale: beatData[index][1],
    motionPlan: beatData[index][2],
  });
}

const manifest = {
  format: 'track-content-studio-review-v2',
  schemaVersion: 2,
  projectId,
  agentId: 'codex-track-content',
  view: 'design',
  scenes: [{ order: 1, title: 'La fournée interrompue — 24 secondes', frames }],
  videos: [],
};
const manifestPath = path.join(productionRoot, 'studio-review.json');
await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, 'utf8');
console.log(JSON.stringify({ manifestPath, frameCount: frames.length, uniqueSha256: uniqueHashes.size, audio: 'none', durationSeconds: 24 }));
