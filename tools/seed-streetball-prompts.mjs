import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { randomUUID } from 'node:crypto';

let port = 3100;
try {
  const envContent = readFileSync(join(process.cwd(), '.env'), 'utf8');
  for (const line of envContent.split(/\r?\n/)) {
    const match = line.match(/^\s*TRACK_APP_PORT\s*=\s*(\d+)\s*$/);
    if (match) {
      port = Number.parseInt(match[1], 10);
      break;
    }
  }
} catch {
  // .env absent ou illisible : port par défaut 3100
}

const api = `http://127.0.0.1:${port}/api/content-production/projects`;
const targetId = 'streetball-360-reverse-layup-2026-09-01';

const allRes = await fetch(`${api}?includeArchived=true`);
if (!allRes.ok) {
  throw new Error(`HTTP ${allRes.status} lors de la récupération des projets.`);
}
const all = await allRes.json();
const projects = Array.isArray(all.projects) ? all.projects : [];
const existing = projects.find((p) => p.projectId === targetId);
const base = projects.find((p) => p.projectId === 'maison-renovee-verticale') ?? projects[0];
if (!base) {
  throw new Error('Aucun projet de base disponible.');
}

const project = structuredClone(base);

const identity =
  'Preserve exactly the same fictional adult male athlete in every frame: mid-20s, medium-dark brown skin, short tightly curled black hair, clean-shaven face, athletic realistic build, deep-red sleeveless jersey with white number 17, black knee-length shorts, black compression leggings only under the right knee, plain white high-top basketball shoes with blue soles, plain black wristband on the left wrist, no brands or logos. Preserve exactly one orange basketball, the same rooftop neighborhood basketball court, concrete parapet, hazy low-rise city skyline, regulation hoop and backboard, one distant adult defender in a dark green shirt near the left sideline, warm late-golden-hour light from camera-left, realistic long shadows and documentary smartphone texture.';

const prompt1 = `IMAGE-TO-VIDEO PROMPT — CLIP 01, SETUP TO APPROACH. Generate one continuous 3.5-second photorealistic sports shot in vertical 9:16 using the supplied reference image as the exact first frame. ${identity}
Timeline: 0.0–0.7 s hold the exact starting pose with only natural breathing, a small shift of weight and very subtle ambient movement; 0.7–2.8 s the athlete lowers his center of gravity, releases the basketball into one controlled left-hand dribble beside his left knee and takes two short diagonal steps toward the hoop from right to left; 2.8–3.5 s he finishes the second bounce and stabilizes into the approach pose shown by the next reference image, keeping his eyes on the defender and his right hand open near his hip. The ball must remain visible, touch the court only on the described bounces, and never teleport.
Camera: restrained handheld smartphone camera at human eye level, slow lateral follow of less than one metre, no zoom, no whip pan, no change of lens, keep the full athlete and hoop visible. Maintain realistic foot contact, ball weight, shadow direction, fabric movement and anatomy. End on a clean pose that can match the next image. One continuous take, no cut.
Strictly avoid morphing, face or hand deformation, extra fingers, extra limbs, duplicate basketballs, new players, changed clothing, changed court, changed light, floating feet, sliding shoes, impossible ball path, text, subtitles, logos, watermark, UI, CGI, cartoon skin, plastic skin, excessive blur or instant transformation.`;

const prompt2 = `IMAGE-TO-VIDEO PROMPT — CLIP 02, DRIBBLE TO 360-DEGREE PIVOT. Generate one continuous 3.5-second photorealistic documentary sports shot in vertical 9:16. Use the supplied reference image as the exact first frame and preserve its identity and geometry. ${identity}
Timeline: 0.0–0.6 s hold the exact dribble pose; 0.6–1.5 s the athlete completes one controlled left-hand bounce and gathers the ball with both hands near his right hip, keeping both feet planted naturally; 1.5–2.8 s he performs one smooth clockwise 360-degree body rotation around his planted left foot, with the right foot stepping around once and the torso turning progressively, never twisting the knees unnaturally; 2.8–3.5 s he finishes facing toward the hoop at roughly the same orientation as the next reference image, still holding the single ball with both hands and remaining balanced before takeoff.
Camera: eye-level handheld follow, a subtle clockwise arc around the athlete of less than 30 degrees, no sudden camera move, no zoom, keep the hoop in the upper background and the full feet visible. The rotation must have realistic inertia, shoe friction, cloth tension and body weight. The ball stays in the athlete’s hands after the gather and never duplicates. End with a stable pre-jump pose for a clean transition to the airborne image. No internal cut.
No morphing, no identity drift, no deformed hands or face, no extra fingers or limbs, no duplicate ball, no new characters, no changed clothes, no changed court or weather, no floating feet, no impossible contortion, no text, logo, watermark, captions, UI, CGI, cartoon, plastic skin or violent camera shake.`;

const prompt3 = `IMAGE-TO-VIDEO PROMPT — CLIP 03, TAKEOFF AND REVERSE FINISH. Generate one continuous 3.5-second ultra-realistic sports shot in portrait 9:16 from the supplied reference image. ${identity}
Timeline: 0.0–0.7 s hold the pre-jump pivot pose with both hands on the ball and believable weight on the left foot; 0.7–1.8 s the athlete pushes from the planted left foot and rises, continuing the same clockwise rotation without an extra spin, lifting the right knee naturally and bringing the ball from both hands into the right hand; 1.8–2.8 s at the peak of the jump, the athlete is turned away from the camera beside the right side of the backboard, extends the right arm toward the near side of the rim and keeps the left arm open for balance; 2.8–3.5 s he begins the reverse layup release, the right hand lets go of the ball with clear contact separation while the body remains balanced, and the ball travels toward the backboard on a short believable arc.
The athlete must move as one continuous human action, not teleport between poses. Camera: slight low-angle handheld follow, a very small upward tilt during takeoff, no zoom, no whip pan, keep the rim and full airborne body in frame. Ball physics: one ball, one release, realistic speed and gravity, no ball passing through the hand or rim. Preserve natural shadows and fabric movement. End immediately after release so the next close-up can show the ball entering the net. No cut and no slow-motion effect inside the generated clip.
No morphing, deformed hands, extra fingers, extra limbs, broken joints, duplicated ball, altered face or clothing, new characters, warped hoop, floating feet, impossible body position, text, captions, logos, watermark, UI, CGI, cartoon or plastic skin.`;

const prompt4 = `IMAGE-TO-VIDEO PROMPT — CLIP 04, BALL THROUGH THE NET. Generate one continuous 3.5-second photorealistic payoff shot in vertical 9:16 using the supplied reference image as the exact first frame. Preserve the same single orange basketball, the same regulation backboard, rim and nylon net, the same rooftop court, hazy city skyline and warm sunset light. Preserve the continuity cue of the same fictional adult male athlete at lower right: medium-dark brown skin, short tightly curled black hair, red sleeveless jersey with white number 17, black shorts, right-knee compression leggings and plain black wristband; only his upper back, shoulder and finishing right arm need to remain visible in this close framing. No brands or logos.
Timeline: 0.0–0.8 s hold the ball centered halfway through the net with the net stretched naturally around it and the athlete’s hand already separated; 0.8–1.7 s let gravity carry the ball downward through the net, with the nylon strands flexing and then releasing naturally; 1.7–2.5 s the ball exits below the net and drops out of frame while the net settles, with no second ball; 2.5–3.5 s hold the hoop and warm skyline for a clean ending frame.
Camera: slightly low upward angle, extremely subtle handheld movement and a gentle tilt following the ball downward, no zoom, no reframing that warps the rim, no cut. Preserve realistic metal, net fibers, ball seams, light and shadows. The sequence must read as the direct continuation of a reverse layup: one backboard contact before the shown frame, one ball, one hoop, one successful score.
Strictly avoid duplicate basketballs, multiple hoops, extra hands, malformed fingers, warped rim, melted net, floating ball, changed athlete identity or clothing, new people, logos, captions, text, watermark, UI, CGI, cartoon, plastic skin, excessive motion blur, impossible geometry, morphing or instant transformation.`;

project.projectId = targetId;
project.title = '360° Reverse Layup · série image-vers-vidéo';
project.revision = existing ? Number.parseInt(existing.revision, 10) : 0;
project.updatedAt = new Date().toISOString();
project.archivedAt = null;
project.origin = null;
project.workflow = {
  attempts: [],
  media: [],
  reviews: [],
  selectedClips: {},
  learnings: [],
  events: [],
  packages: [],
  finalMediaId: null,
  finalInputSnapshot: null,
};
project.niche = 'Streetball et création vidéo IA';
project.editorialLine = 'Mouvements sportifs spectaculaires et réalistes';
project.role = 'expérimentation';
project.contentType = 'Démonstration';
project.format = 'Short 9:16';
project.style = 'Photographie sportive documentaire ultra-réaliste';
project.audience = 'Spectateurs de Shorts et amateurs de basketball spectaculaire';
project.promise = 'Montrer un lay-up inversé à 360° en gardant une physique crédible et une continuité parfaite.';
project.referenceUrl = 'Création originale — inspiration de structure, aucune image source réutilisée';
project.rights = 'creation-originale';
project.rightsNote = 'Cinq images générées pour ce projet. Aucun fichier visuel, audio ou texte du Short de référence n’est réutilisé.';
project.script = 'Un seul ballon. Une rotation complète. Aucun regard vers le panier. Le mouvement paraît impossible, mais chaque étape reste lisible.';
project.storyboardNote = '01 Position de départ → 02 Approche et dribble → 03 Pivot à 360° → 04 Saut et finition inversée → 05 Ballon dans le filet. Générer quatre clips image-vers-vidéo courts, puis assembler dans CapCut.';
project.animationNote = 'Tester manuellement les clips dans une offre gratuite visible au moment de l’utilisation, sans carte bancaire. Utiliser l’image de chaque scène comme première image, copier son prompt exact depuis le Studio, conserver un seul mouvement par clip et vérifier visage, mains, ballon, pieds, filet et raccord avant de retenir un essai.';
project.voiceNote = 'Pas de narration obligatoire pour le premier test. Ajouter seulement des sons de dribble, chaussures, planche et filet provenant d’une source autorisée.';
project.capcutNote = 'Assembler les quatre clips dans CapCut en 9:16. Garder la vitesse normale pendant l’approche, ralentir très brièvement la rotation si le mouvement reste propre, puis revenir à la vitesse normale au panier. Exporter en MP4 vertical après contrôle sur téléphone.';
project.publicationChannel = 'TikTok + YouTube Shorts';
project.publicationNote = 'Publication manuelle uniquement après validation humaine de l’image, du mouvement, des droits, du son et du format.';
project.scenes = [
  { id: 'scene-01', order: 1, title: 'Position de départ', function: 'accroche', visual: 'Le joueur fictif tient le ballon à deux mains sur un terrain urbain en hauteur, le panier visible derrière lui, avant de lancer le mouvement.', duration: '0–2 s' },
  { id: 'scene-02', order: 2, title: 'Approche et dribble', function: 'progression', visual: 'Le joueur abaisse son centre de gravité et avance avec un dribble gauche contrôlé vers le panier.', duration: '2–4 s' },
  { id: 'scene-03', order: 3, title: 'Pivot à 360°', function: 'action', visual: 'Il rassemble le ballon et effectue une rotation complète autour du pied gauche, sans perdre son équilibre.', duration: '4–6 s' },
  { id: 'scene-04', order: 4, title: 'Saut et finition inversée', function: 'révélation', visual: 'Il poursuit la rotation, saute près du panneau et relâche le ballon de la main droite pour une finition inversée.', duration: '6–8 s' },
  { id: 'scene-05', order: 5, title: 'Ballon dans le filet', function: 'payoff', visual: 'La balle touche la planche puis traverse le filet ; la caméra suit le ballon et garde le joueur en repère de continuité.', duration: '8–10 s' },
];
project.assets = [
  { id: 'asset-01', fileName: '01_master_setup.png', sceneId: 'scene-01', generator: 'imagegen', promptType: 'prompt vidéo', referenceAssetId: '', prompt: prompt1, version: 'video-v1', status: 'à vérifier', src: '/production/streetball-360-reverse-layup-2026-09-01/01_master_setup.png' },
  { id: 'asset-02', fileName: '02_approche_dribble.png', sceneId: 'scene-02', generator: 'imagegen', promptType: 'prompt vidéo', referenceAssetId: 'asset-01', prompt: prompt2, version: 'video-v1', status: 'à vérifier', src: '/production/streetball-360-reverse-layup-2026-09-01/02_approche_dribble.png' },
  { id: 'asset-03', fileName: '03_pivot_360.png', sceneId: 'scene-03', generator: 'imagegen', promptType: 'prompt vidéo', referenceAssetId: 'asset-02', prompt: prompt3, version: 'video-v1', status: 'à vérifier', src: '/production/streetball-360-reverse-layup-2026-09-01/03_pivot_360.png' },
  { id: 'asset-04', fileName: '04_saut_finition_inversee.png', sceneId: 'scene-04', generator: 'imagegen', promptType: 'prompt vidéo', referenceAssetId: 'asset-03', prompt: prompt3, version: 'video-v1', status: 'à vérifier', src: '/production/streetball-360-reverse-layup-2026-09-01/04_saut_finition_inversee.png' },
  { id: 'asset-05', fileName: '05_panier_filet.png', sceneId: 'scene-05', generator: 'imagegen', promptType: 'prompt vidéo', referenceAssetId: 'asset-04', prompt: prompt4, version: 'video-v1', status: 'à vérifier', src: '/production/streetball-360-reverse-layup-2026-09-01/05_panier_filet.png' },
];
project.stages = (Array.isArray(project.stages) ? project.stages : []).map((stage) => ({
  ...stage,
  done: false,
  humanValidated: false,
  status:
    stage.id === 'idea'
      ? 'brief'
      : stage.id === 'prompts'
        ? 'a-generer'
        : stage.id === 'images'
          ? 'genere'
          : 'a-verifier',
}));

const payload = JSON.stringify({ project, requestId: randomUUID() });
const saveRes = await fetch(existing ? `${api}/${targetId}` : api, {
  method: existing ? 'PUT' : 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: payload,
});
if (!saveRes.ok) {
  throw new Error(`HTTP ${saveRes.status} lors de la sauvegarde du projet.`);
}
const saved = await saveRes.json();
console.log(`HTTP ${saveRes.status}`);
console.log(
  JSON.stringify(
    {
      projectId: saved.project.projectId,
      title: saved.project.title,
      revision: saved.project.revision,
      scenes: saved.project.scenes?.length ?? 0,
      assets: saved.project.assets?.length ?? 0,
      rights: saved.project.rights,
    },
    null,
    2,
  ),
);
