# Moteur de rendu vidéo officiel et historique de migration

### Cible Canvas courante et usage web — 22 novembre 2026

Le moteur Canvas/WebCodecs utilise exclusivement la surface CEF native `CanvasRenderer` en mode windowless `cef_osr`; aucun rendu ne dépend de la page `/tools` intégrée. Outils web reste une application web autonome : démarrer manuellement `pnpm dev` et l’utiliser dans le navigateur. Les anciens passages qui décrivent un rendu Canvas dans Outils web ou un mode `tools_iframe` sont historiques; la compatibilité iframe est retirée.

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Moteur unique du Studio : `NativeUnified`

- **Décision de l’utilisateur du 24 décembre 2026 : `NativeUnified` remplace le duo historique PixiJS 8 + HyperFrames CLI.** Cette décision annule celle du 13 novembre 2026 (deux cibles de même rang, choisies par composition). Il n’y a plus de choix de moteur, ni dans l’interface ni par la CLI. Ne réintroduire ni PixiJS, ni un runtime HyperFrames externe, ni un troisième Chromium livré avec l’application.
- Les anciennes valeurs `pixi_webcodecs`, `pixi` et `hyperframes` de `render_engine` restent lisibles : elles se chargent toutes comme `native_unified`. Aucune migration de projet n’est nécessaire.
- Code : `native/track-content-desktop/src/editing_studio/native_export/`. Plan et contrats : [MASTER-PLAN](../../native/track-content-desktop/docs/native-export-unified/MASTER-PLAN.md).

### Comment une vidéo est rendue

1. La composition est découpée en segments, chacun dans la classe la moins coûteuse qui convient :
   - **A** : FFmpeg seul (plan vidéo, recadrage, vitesse, étalonnage par LUT 3D);
   - **B** : FFmpeg dessine le plan, la page de scène ne peint que les calques transparents;
   - **C** : la page de scène peint l’image complète (transitions, caméra 2.5D, effets WebGL 2).
2. La **page de scène** (`resources/motion-runtimes/tc-osr-stage.html` + `tc-scene-engine.js`) utilise le même code que l’aperçu : `frontend/desktop-ui/src/lib/scene-engine/`. Elle est peinte par le composant CEF hors écran, ou par Edge isolé en repli. `tc-scene-engine.js` est généré par `pnpm build`, versionné, et ne se modifie jamais à la main.
3. FFmpeg encode en H.264 avec le premier encodeur qui fonctionne : `h264_qsv`, `h264_mf`, `libx264`, puis `libopenh264`. Les segments partagent exactement les mêmes réglages et sont réunis sans réencodage.
4. L’audio est mixé une seule fois, puis normalisé en deux passes à **−14 LUFS / −1 dBTP**, AAC 48 kHz stéréo.
5. Chaque segment est gardé dans `<composition>/.cache/spans/` sous une clé SHA-256. Après une petite modification, seuls les segments touchés sont recalculés.

### Règles

- Un nouvel effet visuel s’écrit **une seule fois**, dans `scene-engine`; l’aperçu et l’export le reçoivent ensemble. Ne jamais écrire une seconde version pour l’export.
- Le temps vient toujours du numéro d’image. Pas de `Date.now()`, `Math.random()`, `sleep` ou animation autonome dans une scène.
- Les vidéos longues ne passent jamais par une balise `<video>` à l’export : FFmpeg décode, la page reçoit au besoin des images déjà extraites.
- Une vérification de parité compare des **images réelles**, jamais le texte du code source. Le contrôle bloquant est `tests/native-export-parity-e2e.mjs` : SSIM ≥ 0,995 sur dix instants, sonie −14 ± 0,5 LUFS, décodage complet.
- Une perte de WebGL 2 ou une image illisible arrête l’export avec une erreur claire. Aucun rendu dégradé en silence.

## Scènes animées : LiveScene (HTML/CSS/SVG + GSAP)

Les conventions créatives HTML/GSAP restent en vigueur; seul le programme de rendu externe disparaît.

- Une nouvelle scène animée est une **LiveScene** (`motion_craft.rs`, composant `custom_html`), avec GSAP 3.14.2 servi localement.
- Une seule timeline GSAP en pause, pilotée par le temps de la scène. Chaque élément modifiable porte `data-tc-id`, `data-tc-label`, `data-tc-start` et `data-tc-duration`.
- Les retouches humaines (`sceneOverrides`) s’appliquent par-dessus la scène et survivent à une régénération par un agent.
- Pas de ressource distante : polices, images et scripts sont locaux.
- Les techniques d’animation des skills `.agents/skills/hyperframes*` restent une source d’inspiration valable. Leurs commandes `hyperframes render` ne servent plus à produire une vidéo du Studio.

## Outils qui utilisent encore l’ancien moteur HyperFrames

Les templates Motion, le Texte dynamique, les séquences Motion et la vectorisation appellent encore HyperFrames 0.8.41 quand il est présent dans le runtime local. Ce moteur n’est **plus préparé ni empaqueté** : sur une installation neuve, leur précontrôle signale qu’il est absent. Les scripts `hyperframes.preflight` et `hyperframes.render` sont supprimés. Migrer ces outils vers LiveScene est un travail séparé, à décider avec l’utilisateur.

`video.pixi-storyboard-render` et les runners Canvas/WebCodecs restent des outils historiques isolés pour reprendre d’anciens projets; ils ne font pas partie du Studio.

## Objectif utilisateur du 24 octobre 2026 : remplacer l’outil Motion web

- À terme, l’utilisateur veut pouvoir retirer **le seul outil Motion web** (`/tools?tool=motion`) au profit du module Motion natif. Ce cap n’inclut ni la suppression de la route `/tools`, ni celle des autres outils web, que [02 — Budget et automatisation](./02-budget-automatisation.md) maintient comme surface de maintenance et d’intégration.
- Le retrait n’est pas autorisé par la seule présence d’un écran natif ou par la parité du catalogue. Avant la bascule, le module natif doit être démontrablement supérieur sur les dimensions utiles aux tâches Motion et couvrir les parcours, réglages, médias, montages, données et sorties que les utilisateurs utilisent dans Motion web. Les critères précis devront être établis par inventaire des tâches et preuves sur le build installé; aucune supériorité générale n’est établie par cette décision.
- La suppression de l’interface web ne vaut pas suppression du moteur partagé, des catalogues, compositions, médias ou artefacts nécessaires au rendu et à la reprise. Garder leurs sources et sorties historiques jusqu’à validation de leur migration indépendante, selon le contrat ci-dessous. Les nouvelles scènes HTML/GSAP sont des LiveScene.
- Le code natif actuellement déclaré partiel reste le point de départ à auditer : `native/track-content-desktop/src/tool_catalog.rs` conserve des écarts Motion à valider, dont le rendu animé spécialisé des séquences, le parcours média complet, le raccord CapCut et les essais sur copie/installation. Une modification de source ou une capture ancienne ne ferme pas ces écarts.

## Historique et provenance

- Les anciens MP4/MOV, manifestes et reçus gardent leur provenance réelle (HyperFrames, PixiJS, Canvas 2D, Remotion). Ne pas les renommer ni prétendre qu’ils viennent de `NativeUnified` sans nouveau rendu vérifié.
- L’état daté des anciens moteurs reste dans les notes de `memory/2026-10-*` à `memory/2026-11-*` et dans l’historique Git.
- Remotion reste interdit dans le code exécutable. Toute découverte encore exploitable est évaluée pour une migration vers LiveScene; retirer le code seulement après validation visuelle et sonore. Les skills, médias, commits et notes historiques ne sont pas nettoyés.
- Tout rendu lourd lancé par un script Node passe par `tools/resource-scheduler.mjs` et réserve `heavy-render`. L’export natif du Studio est supervisé directement par Desktop (progression, annulation, reçu lié à la révision).
