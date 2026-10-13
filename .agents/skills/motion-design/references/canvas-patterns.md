# Patterns Canvas pour une animation reproductible

Lire avant de modifier une composition codée. Cette référence est un guide de dessin et de temporalité; les exigences du moteur appartiennent à [08](../../../../memory/agents/08-remotion-hyperframes.md) et les options exécutables au [guide vidéo](../../../../tools/video-production/README.md).

## 1. Partir du vrai contrat

Le runner générique est [`tools/canvas-webcodecs-render.mjs`](../../../../tools/canvas-webcodecs-render.mjs), avec [`canvas-webcodecs-browser-runtime.js`](../../../../tools/canvas-webcodecs-browser-runtime.js). Sa composition JavaScript autonome exporte :

```js
export async function renderFrame(ctx, frameIndex, timeSeconds, assets, config) {
  // Dessiner cette frame depuis le temps explicite fourni.
}
```

À la lecture du code le 12 octobre 2026, `config` transmet `width`, `height`, `fps`, `frames`, `bitrate` et les descripteurs `assets` (`id`, `type`). Les champs créatifs ajoutés au manifeste ne sont pas automatiquement transmis. Le runtime appelle la fonction avec `timeSeconds = frameIndex / fps` et attend sa promesse.

L'état effectif doit être revérifié dans ces fichiers lorsque l'intégration change. Ne pas confondre ce runner avec `tools/project-canvas-webcodecs-render.mjs`, spécialisé pour un ancien exercice et doté d'une autre signature. Les exemples historiques HTML/GSAP ne sont pas des modules directement importables dans une nouvelle composition.

Le runtime courant crée un Canvas opaque sRGB et produit du H.264 MP4 avec audio obligatoire. Il n'expose ni export alpha, ni manifeste de polices, ni capture de frame par une option de ce runner. Un brief de titre silencieux ou d'overlay transparent doit donc choisir un chemin réellement adapté selon le guide; ne pas ajouter une narration factice ou promettre une transparence absente pour faire passer le contrat.

## 2. Garder un repère de conception

La preview du runner générique divise la résolution par deux. Elle ne réduit pas les nombres écrits dans la composition. Définir les dimensions de conception dans les données autonomes de la composition et appliquer une mise à l'échelle globale au dessin.

Garder le même ratio. Si le ratio change, recomposer les poses, les lignes et les crops; une mise à l'échelle non uniforme déforme les caractères. Ne pas déduire le repère de conception de `config.width`, qui change entre preview et final.

## 3. Calculer le mouvement depuis le temps absolu

Cet exemple autonome illustre un reveal de titre; il ne constitue pas un film fini. La police système `Georgia` y est un choix d'exercice explicite, à vérifier sur la machine. Les fonctions sont définies localement parce que le runner refuse les imports statiques.

```js
const DESIGN = { width: 1920, height: 1080 };
const clamp01 = (v) => Math.max(0, Math.min(1, v));
const lerp = (a, b, p) => a + (b - a) * p;
const progress = (t, start, duration) => {
  if (duration <= 0) return t < start ? 0 : 1;
  return clamp01((t - start) / duration);
};
const easeOutCubic = (p) => 1 - (1 - p) ** 3;
const easeInCubic = (p) => p ** 3;
const easeInOut = (p) => p * p * (3 - 2 * p);
const easeOutBack = (p, amount = 1.1) => {
  const q = p - 1;
  return 1 + (amount + 1) * q ** 3 + amount * q ** 2;
};

export function renderFrame(ctx, frameIndex, timeSeconds, assets, config) {
  const sx = config.width / DESIGN.width;
  const sy = config.height / DESIGN.height;
  if (Math.abs(sx - sy) > 1e-6) throw new Error("Recomposer le ratio du film.");
  ctx.reset();
  ctx.fillStyle = "#F4F0E8";
  ctx.fillRect(0, 0, config.width, config.height);
  ctx.save();
  try {
    ctx.scale(sx, sy);
    const p = progress(timeSeconds, 0.35, 0.60);
    const reveal = easeOutCubic(p);
    const enterY = lerp(32, 0, reveal);
    // Enveloppe de maintien continue; amplitude subordonnée au texte.
    const hold = easeInOut(progress(timeSeconds, 1.2, 0.5));
    const supportY = 2 * hold * Math.sin((timeSeconds - 1.2) * Math.PI / 2);
    ctx.fillStyle = "#D86A3C";
    ctx.fillRect(160, 620 + supportY, 300, 4);
    ctx.font = '80px "Georgia"';
    ctx.textAlign = "left";
    ctx.textBaseline = "alphabetic";
    const text = "Moins de friction.";
    const metrics = ctx.measureText(text);
    const ascent = metrics.actualBoundingBoxAscent;
    const descent = metrics.actualBoundingBoxDescent;
    ctx.save();
    try {
      ctx.beginPath();
      ctx.rect(156, 510 - ascent - 4, metrics.width + 8,
        (ascent + descent + 8) * reveal);
      ctx.clip();
      ctx.globalAlpha = clamp01(p);
      ctx.fillStyle = "#22201D";
      ctx.fillText(text, 160, 510 + enterY);
    } finally {
      ctx.restore();
    }
  } finally {
    ctx.restore();
  }
}
```

Ici, `reset()` réinitialise notamment transformation, styles, pile et clip avant de redessiner; cette API ne remplace pas la gestion équilibrée des sous-groupes. Vérifier sa disponibilité dans le Chrome livré. [Documentation officielle Canvas reset](https://developer.mozilla.org/en-US/docs/Web/API/CanvasRenderingContext2D/reset).

`easeOutBack` est une courbe avec dépassement, pas une simulation de ressort. Pour un ressort analytique, traiter explicitement les régimes sous-amorti, critique et sur-amorti; ne pas copier une formule divisant par zéro au régime critique. Ne pas appeler « spring » une progression linéaire saturée. Borne l'alpha et les dimensions même si une position ou une échelle utilise un overshoot.

## 4. Ressources immuables, animation sans historique

Les poses, le bruit, les valeurs de compteur et les rotations se calculent depuis le temps donné. Aucun `Date.now()`, `Math.random()`, accumulation de vitesse ou dépendance à la frame précédente. Pour un grain animé, utiliser une graine stable liée aux coordonnées et à un indice temporel explicite; régler amplitude et cadence pour éviter scintillement et bruit de compression.

Un cache de ressource immuable ou de métriques est possible s'il ne change pas le résultat selon l'ordre des frames. Son initialisation peut être asynchrone; attendre la même promesse avant de dessiner. Les états temporels, eux, sont calculés à nouveau pour chaque frame.

Vérification utile : appeler une frame de maintien directement, puis après des frames rendues dans un ordre différent. Le résultat doit être identique à ressources et configuration identiques. Vérifier aussi l'image juste avant et juste après chaque frontière de phase.

## 5. Polices et mesure

Le runtime ne charge pas de fichier de police automatiquement. Choisir une famille installée et constatée, ou embarquer une ressource de police autonome et initialiser son `FontFace` explicitement avant les mesures. Ne pas documenter un champ `fonts` inventé, ni compter sur le chargement d'une URL externe pendant le rendu. Si le brief exige une police non disponible, résoudre cette ressource avant la production.

`document.fonts.load()` permet d'attendre le chargement des faces correspondant à une déclaration; cette attente ne prouve pas à elle seule qu'une police absente a été fournie. Vérifier la face utilisée et son rendu. [Documentation FontFaceSet.load](https://developer.mozilla.org/en-US/docs/Web/API/FontFaceSet/load).

Définir `font`, alignement et baseline avant `measureText`. Les métriques donnent largeur, ascendance et descendance utiles pour les masques et les bulles. Pour un soulignement ou un curseur, mesurer le préfixe exact avec le même tracking et la même police que le dessin. Ne pas mélanger une mesure DOM à une police Canvas différente. [Documentation measureText](https://developer.mozilla.org/en-US/docs/Web/API/CanvasRenderingContext2D/measureText).

Pour du texte multi-ligne, mesurer les mots et composer les lignes avant l'animation. Garder ces lignes stables pendant les reveals. Tester les accents, apostrophes, ponctuations et nombres du texte final, plutôt qu'une phrase de démonstration plus courte.

## 6. Calques, clips et géométrie

Dessiner dans un ordre explicite : fond, supports, objets, textes, accent utile. Chaque groupe isole son alpha, sa transformation, son ombre et son clip avec `save()`/`restore()`, de préférence protégés par `try/finally`.

Un clip dépend d'un chemin, pas seulement d'un `fillRect`; créer le chemin avec `beginPath` puis `rect`, `roundRect` ou `Path2D`, appliquer `clip`, dessiner et restaurer. [Documentation clip](https://developer.mozilla.org/en-US/docs/Web/API/CanvasRenderingContext2D/clip).

Une transformation de contenant interpole ses propriétés géométriques. Dessiner le contenant une fois, clipper son contenu dans sa forme courante et régler séparément le timing des anciens et nouveaux contenus. Tenir les éléments d'interface dans le même repère que leur contenant.

Les traits d'un pixel demandent une vérification à l'échelle réellement rendue. Une position correcte à la résolution finale peut tomber entre pixels à la preview. Ne pas arrondir les trajectoires à chaque frame pour corriger cela : l'arrondi peut introduire des marches visibles. Séparer la géométrie mobile de l'alignement des traits statiques.

## 7. Images, vidéo et crop

Les assets sont des objets fournis par le runtime, pas des URL réseau à ouvrir depuis la composition :

- Image : `{ id, type, image }`; dessiner `image` avec `drawImage`.
- Vidéo : `{ id, type, element, durationSeconds, seek }`; attendre `seek(tempsSource)` avant de dessiner `element`.

Relier le temps source au temps de scène et à son in-point. Un `seek` du lecteur HTML n'est pas une preuve de décodage exact à la frame près; contrôler les images rendues et la synchronisation avant de qualifier une comparaison précise.

Pour un cover, calculer `scale = max(targetWidth / sourceWidth, targetHeight / sourceHeight)`, puis le rectangle visible dans l'image source. Placer ce rectangle autour du point focal déclaré et le borner aux dimensions source. Le crop centré est une hypothèse; il peut couper le sujet. Pour une caméra animée, garder cible, crop et annotations dans le même repère.

## 8. Exécution et limites des contrôles

Pour examiner le contrat courant sans rendu :

```powershell
pnpm run agent:scripts -- show video.canvas-webcodecs-manifest-render
```

Le guide vidéo est propriétaire des commandes de préparation et de lancement. `quality=preview` produit un vrai rendu avec bail et contrôles; ce n'est pas un précontrôle en lecture seule. Ne pas lancer le script directement pour contourner le gestionnaire, ni recopier une autorisation fictive depuis un exemple de documentation.

Le contrôle H.264, cadence, frames, AAC et décodage vérifie le fichier. La qualité du mouvement se vérifie avec [Critique visuelle](critique-visuelle.md). L'exemple de code de cette page reste un fragment pédagogique tant qu'il n'a pas été composé, rendu et examiné pour un brief réel.
