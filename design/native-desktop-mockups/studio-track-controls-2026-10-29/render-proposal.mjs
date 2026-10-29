import { fileURLToPath } from "node:url";
import { resolve } from "node:path";
import sharp from "sharp";

const folder = fileURLToPath(new URL(".", import.meta.url));
const root = resolve(folder, "../../..");
const baseline = resolve(
  root,
  "design/native-desktop-mockups/studio-timeline-full-width-2026-10-29/post-build/editing-studio-timeline-integrated-1920x1032.png",
);
const output = resolve(folder, "proposal-track-controls.png");
const screenshotCrop = await sharp(baseline)
  .extract({ left: 270, top: 620, width: 1630, height: 195 })
  .png()
  .toBuffer();

const overlay = Buffer.from([
  '<svg xmlns="http://www.w3.org/2000/svg" width="1630" height="620">',
  '<text x="24" y="29" fill="#f0f0f0" font-family="Segoe UI, sans-serif" font-size="18" font-weight="600">Contrôles de piste — proposition fonctionnelle</text>',
  '<text x="1606" y="29" text-anchor="end" fill="#a6a6a6" font-family="Segoe UI, sans-serif" font-size="13">Référence : capture diagnostique du 29 octobre · fixture synthétique</text>',
  '<rect x="5" y="136" width="156" height="46" rx="4" fill="none" stroke="#00c1cd" stroke-width="2"/>',
  '<rect x="105" y="195" width="306" height="207" rx="6" fill="#303030" stroke="#555555" stroke-width="1"/>',
  '<text x="121" y="220" fill="#f0f0f0" font-family="Segoe UI, sans-serif" font-size="14" font-weight="600">Actions de piste</text>',
  '<path d="M121 232H395" stroke="#4b4b4b"/>',
  '<text x="121" y="255" fill="#e6e6e6" font-family="Segoe UI, sans-serif" font-size="14">Renommer…</text>',
  '<path d="M121 267H395" stroke="#4b4b4b"/>',
  '<text x="121" y="290" fill="#777777" font-family="Segoe UI, sans-serif" font-size="14">Déplacer vers le haut</text>',
  '<text x="121" y="322" fill="#777777" font-family="Segoe UI, sans-serif" font-size="14">Déplacer vers le bas</text>',
  '<path d="M121 334H395" stroke="#4b4b4b"/>',
  '<text x="121" y="358" fill="#777777" font-family="Segoe UI, sans-serif" font-size="14">Supprimer la piste</text>',
  '<text x="121" y="384" fill="#a6a6a6" font-family="Segoe UI, sans-serif" font-size="11">Indisponible ici : la piste contient des clips.</text>',
  '<text x="24" y="447" fill="#d8d8d8" font-family="Segoe UI, sans-serif" font-size="15" font-weight="600">États des commandes · exemples synthétiques</text>',
  '<rect x="24" y="462" width="500" height="136" rx="5" fill="#252525" stroke="#424242"/>',
  '<rect x="40" y="475" width="468" height="40" rx="3" fill="#303030"/>',
  '<g stroke="#a6a6a6" stroke-width="1.4" stroke-linecap="round"><path d="M50 487h13M50 495h10M50 503h7"/><rect x="77" y="492" width="12" height="10" rx="1" fill="none"/><path d="M80 492v-4a3 3 0 0 1 6 0v4" fill="none"/></g>',
  '<text x="101" y="500" fill="#eeeeee" font-family="Segoe UI, sans-serif" font-size="13">Piste verrouillée</text>',
  '<text x="40" y="541" fill="#f0f0f0" font-family="Segoe UI, sans-serif" font-size="15" font-weight="600">Verrouillée</text>',
  '<text x="40" y="563" fill="#bdbdbd" font-family="Segoe UI, sans-serif" font-size="12">Empêche l’ajout, le déplacement, le rognage,</text>',
  '<text x="40" y="581" fill="#bdbdbd" font-family="Segoe UI, sans-serif" font-size="12">la coupe et la suppression des clips.</text>',
  '<rect x="565" y="462" width="500" height="136" rx="5" fill="#252525" stroke="#424242"/>',
  '<rect x="581" y="475" width="468" height="40" rx="3" fill="#303030"/>',
  '<g stroke="#a6a6a6" stroke-width="1.4" stroke-linecap="round" fill="none"><path d="M591 495h13M594 492l3-3h3l3 3-3 3h-3z"/><path d="M618 495c4-6 12-6 16 0-4 6-12 6-16 0z"/><circle cx="626" cy="495" r="2"/><path d="M617 503l17-17"/></g>',
  '<text x="645" y="500" fill="#eeeeee" font-family="Segoe UI, sans-serif" font-size="13">Piste masquée</text>',
  '<text x="581" y="541" fill="#f0f0f0" font-family="Segoe UI, sans-serif" font-size="15" font-weight="600">Masquée</text>',
  '<text x="581" y="563" fill="#bdbdbd" font-family="Segoe UI, sans-serif" font-size="12">Vidéo, image et texte sont retirés de l’aperçu</text>',
  '<text x="581" y="581" fill="#bdbdbd" font-family="Segoe UI, sans-serif" font-size="12">et du rendu; le son reste audible.</text>',
  '<rect x="1106" y="462" width="500" height="136" rx="5" fill="#252525" stroke="#424242"/>',
  '<rect x="1122" y="475" width="468" height="40" rx="3" fill="#303030"/>',
  '<g stroke="#a6a6a6" stroke-width="1.4" stroke-linecap="round" fill="none"><path d="M1132 487h13M1132 495h10M1132 503h7"/><path d="M1157 492h4l6-5v16l-6-5h-4z"/><path d="M1172 490l9 10m0-10l-9 10"/></g>',
  '<text x="1190" y="500" fill="#eeeeee" font-family="Segoe UI, sans-serif" font-size="13">Piste muette</text>',
  '<text x="1122" y="541" fill="#f0f0f0" font-family="Segoe UI, sans-serif" font-size="15" font-weight="600">Muette</text>',
  '<text x="1122" y="563" fill="#bdbdbd" font-family="Segoe UI, sans-serif" font-size="12">Coupe l’audio des clips de la piste dans</text>',
  '<text x="1122" y="581" fill="#bdbdbd" font-family="Segoe UI, sans-serif" font-size="12">l’aperçu et le rendu exporté.</text>',
  '</svg>',
].join(""));

await sharp({
  create: { width: 1630, height: 620, channels: 4, background: "#1b1b1b" },
})
  .composite([
    { input: screenshotCrop, left: 0, top: 46 },
    { input: overlay, left: 0, top: 0 },
  ])
  .png()
  .toFile(output);

console.log(output);
