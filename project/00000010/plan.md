# Plan de production — dossier `00000010`

## Classification et profil de production

- **Statut** : Confirmée le 2026-10-15 par l'utilisateur pour la durée (~2 min 30 – 3 min), le format (16:9, 1920 × 1080, 30 i/s), le canal (YouTube) et la stratégie visuelle (100 % motion design vectoriel original, sans B-roll). Le type Studio reste volontairement **non classé** : « Explication / décryptage » n'est pas une valeur canonique prise en charge (`TYPOLOGIE_CONTENU_VIDEO.md` §7.2), et la règle interdit d'inventer une valeur ou d'écrire D1 à la main.
- **Type éditorial principal** : vidéo explainer avec illustrations et animations synchronisées au discours. Valeur canonique à confirmer via `tools/project-content-type-reconcile.mjs` ; le champ Studio « Type de contenu » est volontairement laissé non classé à l'initialisation (l'autorité du type est Studio, `Info.md` n'en porte qu'une copie).
- **Approche de production** : dériver d'une référence — analyser `videoplayback.mp4` (Étape 1), puis créer une vidéo entièrement inédite sur un autre sujet (Étape 2).
- **Forme narrative** : voix off unique, ton conversationnel, structure « question de curiosité » (paradoxe → question centrale → feuille de route en trois questions → preuves → morale reformulée → CTA d'abonnement).
- **Approche visuelle / montage** : motion design vectoriel continu sur un fond unique (quasi absence de cuts), étiquettes « papier déchiré », encarts de données, schémas anatomiques en coupe, cartes, sous-titres bas d'écran.
- **Profil de production choisi** : hybride — illustrations vectorielles originales animées (moteur canonique Canvas 2D + WebCodecs, voir la section « Moteur de rendu ») + données et schémas faits main + narration (Edge TTS, voix par défaut Vivienne) + montage/finition dans CapCut. Ce n'est pas une génération image‑vers‑vidéo IA ; la règle de densité d'images ne s'applique qu'aux éventuels clips image‑vers‑vidéo.
- **Faits / indices** : mesures ffprobe + détection de scène + transcription de la référence (section Analyse) ; choix du sujet validé par l'utilisateur.
- **Ressources présentes** : vidéo de référence `videoplayback.mp4` ; conventions du registre et du motion design.
- **Ressources manquantes** : illustrations et schémas originaux animés, voix validée. **Devenues présentes** : faits sourcés dans [`production/sources-v1.md`](./production/sources-v1.md) (consultation 2026-10-15) et script dans [`production/narration-v1.txt`](./production/narration-v1.txt).
- **Décisions qui bloquent** : plus aucune sur la direction ; restent les trois portiques humains — validation du texte, validation de l'audio, approbation de la planche avant encodage.

## Moteur de rendu — correction consignée (2026-10-15)

- `Info.md` portait « HyperFrames Canvas/WebCodecs », qui fusionne deux moteurs distincts. L'autorité [`memory/agents/08-remotion-hyperframes.md`](../../memory/agents/08-remotion-hyperframes.md) interdit toute **nouvelle** composition HyperFrames et impose **Canvas 2D + WebCodecs H.264** ; `tools/video-production/README.md` L3 le confirme.
- Chemin retenu pour ce projet : `video.canvas-webcodecs-manifest-render` (`tools/canvas-webcodecs-render.mjs`) avec un manifeste `track-content-canvas-webcodecs-manifest` v1 sous `production/canvas-webcodecs/`, et une composition exportant `renderFrame(ctx, frameIndex, timeSeconds, assets, config)`.
- Parité déjà prouvée : `project/00000009` a rendu un master Canvas/WebCodecs réel avec narration (60 s, 1080 × 1920, 30 i/s, `8c267d0b-…-final.mp4`). La note de 08 du 9 octobre 2026 (« test Canvas synthétique, pas encore de composition réelle avec audio ») est donc obsolète sur ce point.
- Précontrôle d'exécution vérifié le 2026-10-15 : CapCut fermé (correct pour les écritures) ; **aucun `track-content-desktop.exe` en exécution**, donc pas de WebView2 active — le rendu est impossible tant que le logiciel n'est pas ouvert. **Levée le même jour** : le logiciel a été lancé et ses services vérifiés (section « Environnement de travail »).

## Vidéo de référence — analyse (Étape 1)

> Objectif : comprendre **comment elle est faite**, pas résumer son sujet. Aucun élément de la référence (image, extrait audio, texte) ne sera réutilisé.

**Mesures vérifiées (ffprobe)** : 640 × 360, 16:9, 30 i/s, 1305,96 s (21 min 46 s), H.264 + AAC 44,1 kHz stéréo, ~364 kbps. C'est un ripage YouTube basse résolution : la qualité de la **source observée**, pas le master visé.

**Montage (mesuré)**
- Quasi‑absence de coupe franche : détection de scène = **0** coupure au seuil 0,30, **2** au seuil 0,12, **12** au seuil 0,08 sur 21:46. → **motion design continu** : un seul fond (dégradé bleu océan + particules) sur lequel les éléments **glissent / apparaissent en fondu** ; les transitions sont de l'animation d'éléments et des fondus, pas des cuts.
- Habillage texte : **étiquettes « papier déchiré »** crème (annotation principale, sans‑serif gras arrondi), **bannières rouge/orange** pour questions et emphase, **pastilles de données**, **cartes géographiques** en papier déchiré, **balance de comparaison**, **schémas anatomiques en coupe** avec lignes de rappel, **sous-titres centrés en bas**.
- Palette : bleu profond, crème, rouge‑orange, accents jaune/rose/teal pour les données.

**Fabrication (via transcription whisper)**
- **Voix off française unique**, ton conversationnel à la première personne, apartés d'humour.
- **Structure** : accroche paradoxe → question centrale explicite → « trois questions » numérotées → promesse/teaser → sections de preuve riches en données et schémas → morale reformulée → **CTA d'abonnement**.
- **À confirmer** : présence et volume d'un éventuel tapis musical sous la narration (audio très dense en parole).

## Nouvelle vidéo dans ce style (Étape 2)

- **Sujet retenu (validé par l'utilisateur)** : l'**anguille électrique** — comment elle produit jusqu'à ~860 volts et pourquoi elle ne se tue pas.
- **Garde‑fous** : (1) sujet **différent** de la référence (prédation marine orque/cachalot) ; (2) contenu **entièrement inédit** — aucun média, aucun texte repris de la référence.
- **Transposition fidèle du style** : même moteur narratif (paradoxe → trois questions → preuve → morale → CTA) et même langage visuel (fond unique continu, étiquettes papier déchiré, encarts de données, schéma anatomique en coupe, carte, balance de comparaison), mais sur un thème « bioélectricité / eau douce » (dégradé et carte Amazon/Orinoco propres, schéma des électroplaqes empilées en pile, encarts volts/courant/fréquence).
- **Format retenu** : 16:9, 1920 × 1080, 30 i/s (confirmé). **Durée cible** : ~2 min 30 – 3 min (confirmée) ; la référence de 21 min 46 s n'est qu'un rip YouTube basse résolution, pas une intention de production.
- **Correction de fait relevée pendant la recherche** : le chiffre de 860 V du brief est réel mais **mal attribué** — il a été mesuré sur *Electrophorus voltai* (espèce décrite en 2019, un individu de 1 219 mm, rivière Tapajós, n = 1), alors qu'*Electrophorus electricus* a été mesurée à 480 V. Cette erreur devient l'**idée reçue que le film casse**, ce qui renforce la promesse au lieu de la corriger à la marge (source : de Santana et al. 2019, *Nature Communications* 10:4008).

## Ressources et sources

- **Sources réunies et vérifiées** (consultées le 2026-10-15) : [`production/sources-v1.md`](./production/sources-v1.md). Elles portent sur la tension par espèce (860 V / 480 V / 151–572 V), la durée des impulsions, les nombres d'électroplaqes et leur f.é.m., la fréquence des salves, la chasse, le courant mesuré, et la part non résolue de l'auto-protection. Chaque chiffre de la narration y est rattaché à sa source, avec ses limites (n = 1, estimations d'ingénieur distinguées des mesures).
- **Visuels** : illustrations vectorielles originales (anguille, coupe des électroplaqes, carte, comparaison avec une pile), dessinées et animées en code dans la composition Canvas du projet.
- **Audio** : narration Edge TTS (voix par défaut Vivienne, sans autorisation préalable) ; musique/ambiances libres de droits si retenues.

## Voix — auditions du 2026-10-15

- Manifeste [`production/voice-audition-manifest.json`](./production/voice-audition-manifest.json) ; extraits `production/voice-audition/ouverture.txt` et `chiffres.txt` ; batch `20261015160719948-07c6eb34` ; 3 voix × 2 extraits = 6 lecteurs publiés `pending` dans « À écouter et valider » (`/tools` et Desktop Voix), avec `audition-report.json` à côté des MP3.
- **Durées mesurées, non estimées** — ouverture 15,00 / 13,80 / 16,20 s et passage chiffré 18,26 / 16,44 / 19,78 s (Rémy / Vivienne / Henri), soit 2,916 / **3,208** / 2,696 mots·s⁻¹. Projection sur les 541 mots du script : 3:06 / **2:49** / 3:21. Vivienne (voix par défaut du dépôt) est la seule des trois dans la bande 2:30–3:00 retenue.
- L'estimateur initial (3,10 mots·s⁻¹ mesuré sur `00000009`) annonçait ~2:59 contre **2:49 mesuré** sur la même voix : l'écart vient du profil `natural` (rate +2) et de la ponctuation, pas de la méthode.
- Comptage de référence : `countTtsWords` du dépôt = **541 mots** (un comptage PowerShell donnait 554 ; les deux tokenisent différemment, seul le premier fait foi).

## Pannes rencontrées et corrections — 2026-10-15

1. **Edge TTS en 403 sur tous les handshakes** (`WSServerHandshakeError: 403` vers `speech.platform.bing.com`, `Sec-MS-GEC-Version=1-143.0.3650.75`), reproductible sur deux runs : le paquet `edge-tts` du `.venv-tts` partagé était en **7.2.8** pendant que Microsoft fait tourner son jeton. Corrigé par `pip install edge-tts==7.3.1` dans ce venv (aucune autre dépendance touchée ; retour arrière `pip install edge-tts==7.2.8`). Le service 8789 lance un python par requête : aucun redémarrage nécessaire.
2. **« Le propriétaire du gestionnaire de scripts ne correspond pas à la session Desktop »** : le manager sonde `/api/desktop/session` avec un **délai de 2,5 s** et retombe silencieusement sur l'owner `terminal` en cas de dépassement. Latence mesurée sur ce poste : **1,3 à 3,0 s**. Parade appliquée : appeler le endpoint une fois juste avant le run (préchauffage) ; à reproduire pour tout script dépendant de la session.
3. `tools/LOCAL_TTS_EDGE.md`, visé par le script npm `tts:local:edge-docs`, **n'existe pas** : la doc du moteur vocal local reste à écrire ou le raccourci à corriger — hors périmètre de cette vidéo, constaté et consigné.

## Environnement de travail vérifié

- Track Content Desktop lancé depuis `native/track-content-desktop/target/debug/track-content-desktop.exe` (SHA-256 `b13d9775…`, build du 2026-10-15 activé) ; ports **3100** (session web dev : `service_id` et persistance `cloudflare-d1/local-development` prêts, `owner_key` stable sur trois appels), **8788** (centre d'artefacts) et **8789** (Edge TTS, `word-sync-v3`, `supportsAuditionPartialTiming`) confirmés en écoute.
- `audio.voice-review-status` sur le batch : statut `pending`, donc le portique 2 est bien armé côté registre.
- CapCut jamais ouvert pendant ces opérations ; aucune écriture dans un brouillon.

## Progression

| Étape | Critère de fin | État |
|---|---|---|
| 1. Dossier canonique lié (CapCut + Studio + index) | audit `10 ↔ 10`, `errors: []` ; projection Desktop `in_sync` | **Terminée — 2026-10-15** |
| 2. Analyse de la référence (Étape 1) | mesures + montage + structure consignés ci‑dessus | **Terminée — 2026-10-15** |
| 3. Sujet et titre validés | « Le poisson qui produit de la foudre » approuvé par l'utilisateur | **Terminée — 2026-10-15** |
| 4. Confirmer durée, format d'export, canal, type canonique | décisions consignées ici | **Terminée — 2026-10-15** ; type laissé non classé par règle (§7.2), et non par oubli |
| 5. Script complet (structure curiosité‑gap) + sources vérifiées | [`production/narration-v1.txt`](./production/narration-v1.txt) + [`production/sources-v1.md`](./production/sources-v1.md) | **Terminée — texte validé par l'utilisateur le 2026-10-15 (portique 1)** |
| 6. Voix : auditions puis narration complète | batch `20261015160719948-07c6eb34`, 6 lecteurs `pending` dans « À écouter et valider » | **Auditions générées — voix à valider par l'utilisateur (portique 2)**, puis narration à générer et à valider |
| 7. Storyboard + composition Canvas/WebCodecs 16:9 | `Prompts/Scenes/` + `production/canvas-webcodecs/` | **À faire** |
| 8. Rendu, trois passes de finition, master | preview validé puis rendu final approuvé | **À faire** |
| 9. Montage, son et finition dans le CapCut lié | piste propre, pistes existantes préservées, export validé | **À faire** |

Dernière mise à jour (2026-10-15) : texte validé par l'utilisateur (portique 1) ; Desktop lancé et services vérifiés ; six auditions publiées `pending` sur le batch `20261015160719948-07c6eb34` ; taux de parole mesurés voix par voix ; moteur Edge TTS remonté en 7.3.1 après un 403 reproductible. Prochaine porte : le choix de la voix par l'utilisateur.
