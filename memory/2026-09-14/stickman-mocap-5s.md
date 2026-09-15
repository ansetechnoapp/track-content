# Prototype stickman piloté par mocap — 2026-09-14

## Contexte

Après deux prototypes de 60 secondes refusés parce que leur animation paraissait presque inexistante, la nouvelle tentative a été limitée à une preuve de mouvement de 5 secondes. La surface `/studio` n’a pas été utilisée ; le résultat est présenté dans `/tools/stickman-mocap` et ne nécessite aucun service payant.

## Symptôme observé

Les V1 et V2 reposaient sur des poses dessinées à la main, interpolées par scène. Même avec plus d’amplitude en V2, le mouvement ne reproduisait pas les micro-ajustements d’un corps humain, les vrais appuis, le transfert du poids, l’inertie du bassin ni une chute physiquement continue.

## Cause confirmée

La quantité de mouvement procédural ne compensait pas l’absence de données biomécaniques : quelques poses cibles et des sinusoïdes ne suffisent pas à produire une animation humaine crédible. La V2 avait amélioré l’activité visuelle, pas la nature du mouvement.

## Résolution

- Utilisation gratuite de la CMU Graphics Lab Motion Capture Database, Subject 90, Trial 17 `BannanaPeelSlip`, annoncée comme libre pour tous usages.
- Téléchargement des fichiers officiels ASF/AMC et conservation du clip de référence AVI dans `work/stickman-mocap-5s/source`.
- Création de `tools/prepare-mocap-stickman.mjs` : lecture du squelette ASF, lecture des 605 images AMC à 120 i/s, cinématique avant, projection latérale et rééchantillonnage en 150 images à 30 i/s.
- Création de `remotion/MocapStickmanComposition.tsx` : rig vectoriel piloté par chaque articulation, contacts au sol, peau de banane, ombre, suivi de caméra et zoom arrière continu pendant la chute.
- Création de `tools/render-mocap-stickman.mjs` : rendu automatisé du MP4, sélection automatique d’un encodeur H.264 disponible, neuf poses clés 1080×1920 et manifeste JSON.
- Création de `/tools/stickman-mocap` : lecteur, téléchargement MP4/JSON, prompt détaillé copiable, neuf poses nommées avec consigne et téléchargement, source et licence affichées.

## Prévention

- Ne plus qualifier de réaliste une animation fondée uniquement sur quelques poses procédurales.
- Avant une vidéo longue, valider un extrait de 5 secondes utilisant une vraie capture de mouvement ou une animation riggée image par image.
- Pour 5 secondes, conserver au moins neuf poses de contrôle visibles dans l’interface, même si le rendu utilise davantage d’images intermédiaires.
- Le cadre doit être vérifié sur toute la trajectoire ; un suivi doux et un zoom arrière peuvent être nécessaires pendant les extensions maximales du corps.
- La chaîne FFmpeg doit détecter les encodeurs présents : sur cette installation, `libx264` est absent mais `libopenh264` produit un MP4 H.264 valide.

## Validation

- Données source : 605 images à 120 i/s ; extrait rééchantillonné de la source 121 à 605 en 150 images.
- MP4 final : H.264, 1080×1920, 30 i/s, durée exacte 5,000 s, 6 017 675 octets, décodage FFmpeg réussi.
- Neuf poses PNG 1080×1920 générées et contrôle visuel par planche-contact sur dix instants.
- `pnpm exec tsc --noEmit --pretty false` réussi.
- `node --check` réussi sur les deux scripts d’automatisation.
- `pnpm run build` réussi ; la route `/tools/stickman-mocap` est incluse dans le build.
- Contrôle navigateur : contenu non vide, aucune surcouche d’erreur, aucune erreur ou alerte console, vidéo prête (`readyState=4`, 5 s, 1080×1920) et neuf images chargées.

## Limites / risques

Le mouvement est issu d’un acteur réel, mais le dessin reste un stickman vectoriel et non un personnage 3D de film. La capture CMU contient sa propre chorégraphie et ne remplace pas une direction d’acteur personnalisée. Une minute complète ne doit être lancée qu’après acceptation explicite de ce niveau de mouvement sur le test de 5 secondes.
