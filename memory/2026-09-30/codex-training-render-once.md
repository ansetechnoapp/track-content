# Rendu unique de la formation Codex — 30 septembre 2026

## Contexte

Comparaison de trois profils locaux de production vidéo pour distinguer le temps passé dans Remotion/Chromium de celui passé dans les traitements FFmpeg. Les productions existantes sont restées intactes; les sorties des mesures ont été créées sous `work/`.

## Faits mesurés

- Formation `00000004`, rendu Remotion 540 × 960, 30 i/s : bundle 7,36 s et composition complète de 60 s en 118,91 s (environ 1,98 fois la durée de la vidéo).
- Le rendu d’une seule scène de 8 s via une plage Remotion a pris 24,04 s, après 11,65 s de bundle.
- Huit plages Remotion consécutives (7 × 8 s et 1 × 4 s) ont pris 148,12 s de rendu et 157,85 s au total, bundle et préparation inclus. Cela recalculait les images que la composition complète avait déjà rendues.
- Une coupe MP4 par copie de flux (`-c copy`) n’a pas respecté les bornes d’images demandées : les GOP et les points-clés ont produit des segments de durées inexactes. Ce raccourci est rejeté.
- Un rendu complet suivi de huit découpes avec décodage/réencodage en 540p a produit 240 images par scène de 8 s et 120 pour la scène de 4 s. SSIM contre les huit rendus Remotion isolés : 0,999641 à 1,000000.
- Les huit clips 1080 × 1920 ont ensuite été obtenus en découpant le rendu complet aux limites de scènes et en appliquant le même réglage `h264_mf` que le script choisit avec le FFmpeg installé. FFprobe confirme 30/1, 240 images/8 s ou 120 images/4 s, audio AAC et durées exactes. SSIM contre les clips de production actuels : 0,998171 à 0,999998.
- Dans le profil `00000006`, une scène overlay de 16 s en ProRes 4444 alpha (1920 × 1080) a demandé 40,65 s de bundle et 134,25 s de rendu, pour 137,3 Mio. Ce coût de scène ne se transpose pas au profil formation H.264.
- Pour le profil `00000005`, le compte rendu [`overlay-preview-window-and-duration.md`](./overlay-preview-window-and-duration.md) mesure le compositeur en une passe à 19,05 s de médiane contre 32,34 s pour le chemin segmenté sur le même aperçu borné à 15 s.

## Cause et résolution

`tools/render-codex-training.mjs` produisait d’abord l’aperçu complet en 540p, puis relançait Remotion pour chacune des huit scènes avant de convertir ces rendus en 1080p. Le script extrait maintenant les plages temporelles du rendu complet avec FFmpeg et les convertit directement en clips 1080p. Il conserve le rendu complet, la conversion de l’aperçu, les paramètres de codec, les contrôles `ffprobe` de chaque clip et l’écriture du manifeste.

L’alias `scripts:resources` exécutait le diagnostic directement malgré l’entrée `scripts.resource-status` déjà présente au registre. La commande suit maintenant `agent-script-manager quick resources`; le raccourci et le guide `scripts/README.md` sont alignés.

## Prévention

- Ne pas couper des scènes sur copie de flux seule quand les frontières ne coïncident pas avec des images-clés; décoder et réencoder pour garantir le compte d’images et le démarrage à zéro.
- Comparer les clips aux plages de référence avec dimensions, cadence, nombre d’images, durée audio/vidéo et SSIM.
- Ne pas attribuer à Rust ou à un encodeur matériel le coût évité ici : le gain vient des huit recalculs Remotion supprimés. Le rendu complet et FFmpeg restent le travail dominant.
- Les chemins de sortie du générateur sont fixés aux livrables de `00000004`. Ne pas exécuter le générateur complet comme validation sans une option de sortie isolée, car il remplace ses sorties existantes.

## Validation réalisée

- `node --check tools/render-codex-training.mjs` et lecture des fichiers JSON modifiés : réussis.
- `pnpm run scripts:doctor` : 29 scripts agent, 5 alias, 45 commandes `pnpm`, contrats cohérents.
- `pnpm run scripts:resources` : terminé en lecture seule, mémoire disponible 15 262 Mio, plafond de 4 threads, aucune réservation active.
- Aucun rendu complet exécuté par le générateur modifié, aucune suite de tests exécutée et aucune écriture CapCut effectuée. Les mesures Remotion et FFmpeg ont été réalisées avec sorties séparées sous `work/`.

## Limites

Les temps du rendu complet et des huit plages varient avec la charge de la machine; ils proviennent d’un passage chacun. Le bénéfice attendu sur le coût total du générateur correspond principalement aux 148 s mesurées de recalcul Remotion évitées; le temps exact de bout en bout n’a pas été confirmé par une exécution complète isolée du script de production.
