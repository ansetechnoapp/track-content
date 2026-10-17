# Prompts — dossier `00000010`

Projet : **Le poisson qui produit de la foudre**
Sujet : l'anguille électrique — comment elle produit jusqu'à 860 V (mesure record d'un individu d'*Electrophorus voltai*, espèce décrite en 2019) et pourquoi elle ne se tue pas.
Générateur : moteur canonique **Canvas 2D + WebCodecs H.264** (`video.canvas-webcodecs-manifest-render`) pour le motion design vectoriel ; voix Edge TTS (Vivienne par défaut) ; montage/finition dans CapCut. HyperFrames est le moteur historique : aucune nouvelle composition HyperFrames (`memory/agents/08-remotion-hyperframes.md`).

> Page d'entrée des prompts. Les prompts détaillés par scène iront dans `Prompts/Scenes/` (un fichier par scène), les documents communs dans `Prompts/`. Ce contenu est **inédit** : aucun média, texte ou extrait de `videoplayback.mp4` n'est réutilisé — on reproduit uniquement le **style** analysé dans [`plan.md`](./plan.md).

## Références et continuité (langage visuel à reproduire)

- **Fond unique continu** : dégradé bleu profond + particules ; les éléments apparaissent en glissant / en fondu, **pas de coupe franche** (mouvement d'éléments + fondus).
- **Étiquettes « papier déchiré »** crème pour l'annotation principale (sans‑serif gras arrondi, ombre portée légère).
- **Bannières rouge/orange** pour les questions et l'emphase ; **pastilles** blanches pour les données chiffrées.
- **Cartes géographiques** en papier déchiré (ici : Amazon / Orinoco) ; **balance de comparaison** (anguille vs batterie / vs proie) ; **schéma anatomique en coupe** avec lignes de rappel (électroplaqes empilées).
- **Sous-titres** centrés en bas, synchrones à la narration.
- **Palette** : bleu profond, crème, rouge‑orange, accents jaune/rose/teal pour les données.

## Structure narrative (moteur « question de curiosité »)

1. **Accroche paradoxe** — l'animal qui produit l'équivalent d'une arme, mais qui survit dans sa propre eau.
2. **Question centrale explicite** — « comment produit‑elle ~860 volts, et pourquoi ne se tue‑t‑elle pas ? »
3. **Feuille de route en trois questions** — (a) d'où vient la tension ? (b) pourquoi elle ne s'électrocute pas ? (c) à quoi ça lui sert pour chasser ?
4. **Sections de preuve** — données + schémas (nombre d'électroplaqes, volts/courant/fréquence, isolation des organes, chasse à la décharge).
5. **Morale reformulée** — la puissance n'est pas la force brute mais le **contrôle**.
6. **CTA d'abonnement**.

## Prompts image (illustrations vectorielles originales)

Chaque visuel est une illustration **dessinée en code** dans la composition Canvas, pas une image générée. La règle de densité d'images (12 images par clip image‑vers‑vidéo de 8 s, `03-video-capcut-medias.md`) ne s'applique **pas ici** : elle vise les clips image‑vers‑vidéo ; en motion design vectoriel, le nombre de visuels suit le rythme narratif.

- **Anguille électrique** — silhouette vectorielle (repos / onde / décharge), longueur 1,22 m à l'échelle de la carte.
- **Schéma en coupe** — pile d'électroplaqes tête → queue, pôles +/−, organes vitaux serrés derrière la tête ; échelle « 6 000 × 0,15 V ≈ 900 V ».
- **Carte** — bassin Amazon / Tapajós, en papier déchiré ; les trois espèces (`electricus`, `voltai`, `varii`) avec leur tension mesurée.
- **Balance de comparaison** — 860 V (un individu, n = 1) contre 480 V (*E. electricus*), 120 V (prise domestique), et le courant : ~1 A estimé contre 43 mA mesurés dans un bras humain.
- **Encarts de données** — 860 V ; 480 V ; 6 000 électroplaqes ; 0,15 V par cellule ; ~1 ms par impulsion ; 10–20 Hz (basse tension) ; jusqu'à 500 Hz (salve) ; 3–4 ms pour geler la proie ; 2 ms d'intervalle du doublet ; 20–40 ms de réaction.

## Prompts vidéo (mouvement par scène)

À préparer après le script. Mouvements sobres et continus (glissements, apparitions en fondu, trajectoires d'étiquettes, pulsation de décharge), calés sur la narration.

## Voix / narration

- Texte complet réuni dans [`production/narration-v1.txt`](./production/narration-v1.txt) ; faits sourcés dans [`production/sources-v1.md`](./production/sources-v1.md).
- Statut : **portique 1 franchi — texte validé par l'utilisateur le 2026-10-15**. Auditions générées le même jour : batch `20261015160719948-07c6eb34`, six lecteurs `pending` dans « À écouter et valider » (Rémy / Vivienne / Henri × ouverture et passage chiffré, profil `natural`).
- **Portique 2 en cours** : la voix est à choisir et valider dans l'application. La narration complète (`audio.voice-narration`, `narrationPath=project/00000010/production/narration-v1.txt` + `auditionBatchId`) ne se lance qu'avec `status = approved` et `continue_allowed = true`, puis est publiée à son tour `pending` pour validation.
- Taux de parole **mesurés** sur ces extraits : Vivienne 3,208 mots·s⁻¹ (projection **2:49** sur 541 mots), Rémy 2,916 (3:06), Henri 2,696 (3:21). Vivienne, voix par défaut du dépôt, est la seule dans la bande 2:30–3:00.
- Visuels : à écrire scene par scene une fois la voix retenue, dans `Prompts/Scenes/`.

Dernière mise à jour : 2026-10-15 (texte validé, auditions publiées, portique 2 ouvert).
