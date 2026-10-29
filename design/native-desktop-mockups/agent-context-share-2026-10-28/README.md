# Partage d’un instant ou d’une sélection — 28 octobre 2026

## Besoin et proposition

Le chat intégré avec les agents locaux disparaît du panneau. Dans le Studio, l’utilisateur choisit le contexte à partager puis le colle lui-même dans le chat Codex, Claude Code, Hermes, OpenClaw ou un autre agent. Aucun message n’est transmis automatiquement.

La maquette montre la vue **Montage vidéo · Timeline**, avec un clip vidéo sélectionné et l’inspecteur existant ouvert. **Partager cet instant** est dans l’en-tête de l’aperçu. **Partager cette sélection** reste fixe en haut de l’inspecteur; en compact, un raccourci apparaît aussi près de l’aperçu, à côté de l’action d’instant, pour ne pas imposer un défilement avant le partage. Sans clip ou cibles de timeline, le bouton de sélection est désactivé. Le succès affiche **Contexte copié — colle-le dans ton agent** et **Ouvrir le dossier**; l’échec garde le montage intact et permet de recommencer.

Les maquettes [large](mockups/timeline-share-actions-wide.png) et [compacte](mockups/timeline-share-actions-compact.png) sont les propositions avant implémentation; elles montrent le bouton d’instant sous le timecode. La capture du build a révélé que cette rangée se trouvait hors de la hauteur visible du panneau. L’implémentation le place maintenant dans l’en-tête de l’aperçu et fixe le bouton de sélection au-dessus des réglages défilants.

## Baseline courante et comparaison

Capture native de baseline, fenêtre de **1600 × 1000 points**, fixture de composition synthétique, exécutable SHA-256 `29a85d7abccbcc7aa20a2e4e7c6f304ecef25814a22c79f1ecf63e0501909d3b` : [Timeline avant modification](current-build-review/wide-composition/editing-studio-timeline.png). Son SHA-256 est `fed5f4165c0530d90f63f06b56fda4a4686fb628e21ef56e10db146a1744b5b6`.

La capture confirme le shell natif, les onglets du Studio, l’aperçu de composition, le timecode et la timeline multi-pistes. Elle sert de baseline avant le partage et n’ouvre pas l’inspecteur. Les pixels du lecteur enfant WebView2 ne prouvent pas le rendu du média dans cette capture synthétique.

## Spécification exacte

- **Partager cet instant** : dans l’en-tête de l’aperçu du montage; dans le lecteur de revue, dans la rangée qui contient le champ timecode. Le manifeste identifie le projet, la surface, la date UTC, le timecode et les identifiants disponibles. Une image PNG n’est jointe que lorsqu’une image exacte issue d’une version identifiée peut être extraite et vérifiée.
- **Partager cette sélection** : en haut de l’inspecteur, au-dessus des réglages défilants. Cible les plages/clips marqués pour partage; en l’absence de cibles marquées, reprend le clip sélectionné. L’instantané comprend l’état mémoire, la révision, l’indicateur de modifications non enregistrées, les bornes de montage/source, la piste, les paramètres du clip, ses keyframes, son média et les chemins absolus disponibles.
- Chaque action crée un dossier distinct dans le stockage local **Desktop** contenant `manifest.json`, `summary.md` et `frame.png` quand une image exacte est disponible. L’écriture est finalisée avant toute copie presse-papiers. Les erreurs d’écriture ou d’extraction n’affichent pas le succès et ne remplacent pas le presse-papiers.
- Le texte copié est court : projet et cible, chemin absolu du résumé et du manifeste, puis chemin de l’image si elle existe. Le partage n’envoie rien à un agent et ne modifie pas la composition.
- **Disposition compacte** : l’action de l’instant et le raccourci de sélection sont visibles dans l’en-tête de l’aperçu. Le bouton fixe de sélection reste aussi en haut de l’inspecteur, qui est empilé sous les panneaux de montage. La barre de cibles compacte expose les flèches ‹/› et le retrait individuel des cibles visibles.

## Audit correctif et preuves post-audit

L’audit a corrigé deux défauts de l’export. Pour une capture Pixi, le PTS et sa base de temps décrivent maintenant le timestamp exact en microsecondes; un curseur à 250 ms ne sera plus annoncé comme un PTS de 233 ms à 30 i/s. Le PNG est décodé en entier et ses dimensions sont bornées avant publication; un fichier tronqué après son en-tête ne peut plus produire de partage réussi. En compact, le raccourci **Partager cette sélection** est visible près de **Partager cet instant**, tout en conservant le bouton dans l’inspecteur.

Le build diagnostique final, après l’audit de la sélection de timeline, a réussi. SHA-256 du binaire : `6e213fe6d24b67f14b35449a70daea2d5124f6a7fa0bf53426689e06810f193`. La suite complète finale a réussi : **594 tests passent, 0 échec, 3 sont ignorés**.

Captures du framebuffer de l’application native compilée, avec fixtures synthétiques en lecture seule. Les manifestes de capture confirment que la révision de fixture est restée inchangée.

- [Timeline large, 1600 × 1000](audit-corrected-wide/editing-studio-timeline.png) — SHA-256 `cacbe118b96855b968584c4166a0cb6dc62edbe334f353a8e44eae5a147d4197`. L’action de sélection reste au-dessus des propriétés dans l’inspecteur.
- [Timeline compacte, 980 × 780](audit-corrected-compact/editing-studio-timeline.png) — SHA-256 `d3c6df21348a979d5ae45e4f04006d8135712f14804469742f15480d150cb58f`. Les deux actions sont visibles ensemble près de l’aperçu, avec les cibles A/B/C dans la bande de sélection.
- [Revue vidéo, 1600 × 1000](audit-corrected-review/editing-studio-video.png) — SHA-256 `74c78606e9cd3c5c844c5477d24cb7469f55d0954f4dafda4aad09bc43b293f2`. Le bouton est visible dans la rangée du timecode, mais désactivé : la fixture affiche **Indexation des images… / Réessayer** et ne fournit pas de point de frame exact. L’emplacement est vérifié; le partage d’une frame de revue active reste à valider dans une session prête.

Les tests couvrent le timecode exact, le PTS/timebase, les modifications non enregistrées, le clip avec réglages, le média indisponible, le PNG tronqué, l’échec d’extraction ou de stockage, et l’absence de projet ou de sélection. La copie presse-papiers après clic réel, l’ouverture du dossier et le package de production n’ont pas été pilotés dans une session interactive. Les pixels du lecteur enfant WebView2 ne sont pas validés par les captures synthétiques.

## Preuve live sur le projet Mirinda — 29 octobre 2026

- Le binaire final `6e213fe6d24b67f14b35449a70daea2d5124f6a7fa0bf53426689e06810f193` a été lancé sans argument de diagnostic. Le statut Desktop confirme le projet `projet-777d310e-93ff-4e7c-b546-838c5ce79553`, la composition `cf1e439b-6c9c-4f64-81d3-66bff70a1419`, la session `f25aa15b-650f-4383-8011-7e61ca127372` et le PID `32080`.
- Les PNG ont été demandés depuis cette fenêtre par `agent-control.mjs snapshot`, reçus avec `scope=egui_framebuffer` en `1280 × 820`, puis vérifiés octet pour octet dans le dossier. Ils montrent la vraie timeline du projet Mirinda.
- Les gestes live ont créé A `10 033 333 → 19 600 000 µs`, B `36 833 333 → 47 966 667 µs` à 30 i/s, puis C comme clip vidéo entier `ae9a69c1-e4cb-448c-b441-e6a0e3ea06bd`. `timeline_share_selection.snapshot` expose ces trois cibles.
- Le montage est resté propre : révision `61`, `edit_revision=0`, `dirty=false`, `selected_clip_id=null`. L’action de partage n’a pas été déclenchée; aucun bundle n’a été écrit et le presse-papiers n’a pas changé.

Voir les PNG et leurs empreintes SHA-256 dans le [dossier de preuve live](live-proof/README.md). La preuve couvre le framebuffer natif egui; le contenu enfant CEF/WebView2 est exclu.
