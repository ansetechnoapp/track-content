# Faits datés retirés d’`AGENTS.md` §4 — image-vers-vidéo et capacités machine

Date de l’extraction : 2026-10-07. Ces observations ne sont **plus** des consignes : elles étaient écrites dans `AGENTS.md` §4 et y créaient une instruction inexécutable. La règle qui les remplace est `AGENTS.md` §4 « Chemins de média réellement exécutoires par un agent ». Extraction effectuée dans le cadre du pass « une règle, un seul fichier propriétaire » (voir [`./agents-rules-single-owner.md`](./agents-rules-single-owner.md)).

## Constat sur l’offre image-vers-vidéo gratuite (vérifié le 20 août 2026)

- **Pika** — <https://pika.art/> : crédits mensuels gratuits, sortie limitée à 480p selon l’offre affichée.
- **Adobe Firefly** — <https://firefly.adobe.com/> : générations gratuites quotidiennes limitées, image utilisable comme première image ; disponibilité variable selon pays et compte.
- **Runway** — <https://app.runwayml.com/> : 125 crédits gratuits uniques, watermark sur le forfait gratuit, modèles variables.
- **Luma Dream Machine** — <https://dream-machine.lumalabs.ai/> : crédits gratuits limités, résolution brouillon, watermark, usage non commercial.

Ces limites changent : ce sont des faits à revérifier, pas un acquis. Aucun achat, aucune carte bancaire (§2 « Budget »).

## Leçons d’essai (2026-08-20 et projet `porte_qui_nexistait_pas`)

- **Adobe Firefly** ne s’est pas montré fiable à prioriser : import des images, lancement du rendu et export instables, limites gratuites peu pratiques.
- Sur `assets/porte_qui_nexistait_pas/BRIEF_TIKTOK.md` : l’onglet Pika était connecté et acceptait l’image en 9:16/480p, mais le job a fini sur `Retry` sans produire de MP4. Firefly a, lui, terminé un rendu d’environ 5 s (porte + boucle), **mais le bouton de téléchargement du navigateur n’a pas exposé le fichier** ; récupération manuelle depuis l’onglet.
- Un clip Google Flow a bien produit `porte_flow_360p_9x16_6s.mp4` (9:16, 6 s, 360p, Omni 1.1 Flash) : résolution en dessous du 1080p visé.
- Point commun de ces trois essais : ils ont tous été faits **dans un onglet navigateur connecté**. C’est exactement ce qu’`AGENTS.md` §2 interdit depuis, et ce que §11 n’expose pas aux agents (seuls `media.search` / `media.download` de Pexels et Pixabay sortent sur Sites). D’où le retrait de la consigne : le projet a gardé la connaissance des services, perdu le chemin pour y aller seul.

## Vidéo de référence analysée le 20 août 2026

- Durée environ 61 secondes ; 576 × 1024, ratio 9:16, 30 fps ; sujet : visite subjective d’une cabane dans un arbre.
- Les textes visibles sont incrustés dans les pixels de la copie MP4 ; aucune piste de sous-titres séparée détectée.

## Prototype local et l’effet « diaporama »

- Un prototype assemblé par FFmpeg à partir d’images originales fonctionne comme animatic.
- Les images fixes avec zooms et transitions produisent encore un effet de diaporama : le mouvement de caméra crédible ne vient pas de l’assemblage seul.

## Capacité de la machine (autorité : `OUTILS_VIDEO_OPEN_SOURCE.md` §1-§2)

- HP ProBook 640 G5, Intel Core i5-8365U (4 cœurs / 8 threads), environ 32 Go de RAM, Intel UHD Graphics 620 sans carte dédiée.
- Adapté au montage vertical simple en 1080p ; inadapté à la génération locale régulière de vidéo IA.

## Preuve d’un écart code / consigne resté ouvert

- `app/domain/luxury-house-maquette.ts` (lignes 190-191) encode encore l’ancienne convention de densité — « 12 plans de 5 secondes … 9 images cohérentes … » — alors qu’`AGENTS.md` §3 « Densité d’images » impose 12 prompts par clip de 8 s et déclare cette convention remplaçante. La même donnée porte « Tester d’abord Pika », conseil devenu hors de portée d’un agent.
- `project/espace-editorial/01_IDEES/…Micro-habitat…` (ligne 53) recommande aussi de tester Pika en priorité.
- `project/espace-editorial/PROJECT/0001/…` (fiches historiques) garde le découpage « 5 secondes / 9 images » : espace historique, à ne pas retraiter sans décision.
- Ces trois sites sont de la donnée ou des notes, pas des consignes : la correction relève d’une décision sur le code de production, pas d’un édit de `AGENTS.md`.
