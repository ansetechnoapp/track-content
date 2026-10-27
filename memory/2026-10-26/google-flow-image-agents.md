# Google Flow pour la génération d’images par les agents

## Demande et correction

L’utilisateur demande que les images générées passent toujours par Google Flow dans Track Content et que l’agent s’arrête pour lui laisser terminer toute connexion nécessaire. La règle propriétaire est désormais dans [03 — vidéo et médias](../agents/03-video-capcut-medias.md#génération-dimages--google-flow-obligatoire). Les anciens textes qui interdisaient globalement le pilotage de Flow ont été remplacés; le statut API Sites non implémenté reste distinct du parcours CEF.

Le [skill](../../.agents/skills/google-flow-images/SKILL.md) et le [guide](../../native/track-content-desktop/docs/google-flow-images.md) définissent la préparation, le partage entre agents, l’observation, les réglages, les reprises et les preuves de récupération. Une seule personne/agent opère la page partagée.

## Faits live observés

- Le navigateur CEF de Track Content est ouvert dans le profil Personnel. Le projet initial Flow `28209a96-ccf6-4282-8781-d64855f54f6d` contient des images de forêt, tandis que le sélecteur Track Content indique Pompéi : aucune association automatique n’est déduite.
- Le premier passage piloté a produit temporairement `BROWSER_MANUAL_HANDOFF`; l’utilisateur a confirmé le compte connecté. Une observation ultérieure a établi l’accès à la page projet. Un retour manuel pendant `browser-mode controlled`/`deferred` doit être confronté à l’état du runtime avant d’attribuer une panne au compte.
- Le panneau Agent a affiché confirmation Toujours, image 16:9, x2, Nano Banana 2.1. Les détails du compte ont affiché 50 crédits avec renouvellement quotidien. Aucune offre payante n’a été sélectionnée.
- Un projet Flow de qualification distinct a été créé et renommé : `https://flow.google.com/project/3d284040-b1f7-4136-8510-614d5bd2b17a`, « Track Content — qualification images — 26 octobre 2026 ». Le logiciel a redémarré pendant le travail : sa nouvelle session et ses cibles CDP ont été redécouvertes, et ce projet a été restauré.
- Dans le parcours standard restauré, les contrôles Image sélectionné, Vidéo non sélectionné, 16:9 sélectionné, x1 sélectionné, Nano Banana 2.1 et « La génération utilisera 0 crédits » ont été observés. Les radios de mode appartiennent à un groupe sans aria-label; un couple Image/Vidéo suffit comme preuve, tandis que la galerie Images seule ne suffit pas.

Preuves : [réglages Agent](../../work/flow-image-agent-20261026/settings.png), [page restaurée](../../work/flow-image-agent-20261026/restored.png), [réglages standard](../../work/flow-image-agent-20261026/standard-settings.png), [observation structurée](../../work/flow-image-agent-20261026/settings-standard.json), [journal du travail](../../work/flow-image-agent-20261026/job.json).

## Outils et contrôles

`agent-control.mjs flow-inspect [target_id] --browser-profile Personnel` lit uniquement le DOM visible via l’endpoint CEF vérifié. Il refuse un profil non actif, un target d’un autre profil, une sélection ambiguë et les sorties hors dépôt. Il distingue démarrage navigateur et connexion humaine; ses sorties ne contiennent pas les valeurs d’éditeur, cookies, stockage ou tokens et masquent les informations de compte. Le résumé conserve les candidats nettoyés et leurs identifiants pour résoudre une ambiguïté.

La première suite de classifieur/intégration a passé 18/18 contrôles ciblés; le validateur de skill a répondu « Skill is valid! ». Ces tests synthétiques qualifient les gardes et l’extraction, pas le service Google. Les compléments live et les dernières validations sont consignés ci-dessous.

## Essai connecté et limites courantes

Un prompt de nature morte pain/bol/farine, sans référence ni personne, a été préparé pour une sortie 16:9 à coût affiché nul. Le premier clic DOM a renvoyé un accusé mais aucune tâche/image visible après attente; il n’est pas déclaré réussi. Après vérification d’une galerie vide, de l’absence de progression et du prompt inchangé, un essai par entrée souris CDP a été lancé. Son état et les résultats restent dans le journal; une absence de fichier vérifié n’est pas une réussite de génération.

L’entrée souris CDP a été suivie d’une image terminée « Loaf of bread on table », média `98b8b3f8-e594-4bbd-8d2c-19dc135b3213`. Le résultat reste présent après redémarrage du logiciel. Le survol de la carte révèle ses contrôles; son titre ouvre les métadonnées, tandis qu’un clic sur le corps ouvre l’éditeur `/edit/<asset-id>`.

Le menu « Télécharger le contenu multimédia » a proposé 1K Taille d’origine, 2K Améliorée et 4K Améliorée avec mise à niveau. L’original 1K a été téléchargé depuis le site dans `C:/Users/kevin/Downloads/Loaf_of_bread_on_table_20261026051449.jpg`, puis copié sans modification dans [result.jpg](../../work/flow-image-agent-20261026/result.jpg). Vérification ImageMagick : JPEG, 1376 × 768, 855 980 octets; SHA-256 `8f514635daf3e646ce4fbd2522af2a5959229db8918381976f8577a3c32ae77c`. La revue visuelle confirme pain rond, bol entier à gauche, farine, bois, lumière de fenêtre et absence de personne/texte; le ratio réel est proche du 16:9 demandé, sans être mathématiquement identique.

Le code natif prévoit une capture/import de téléchargements, mais cette build a utilisé le dossier Windows Téléchargements et aucun reçu d’import n’a été trouvé dans le répertoire d’artefacts du projet. Le statut final du job est donc `downloaded`, pas `imported`. Aucun média de cette qualification n’a remplacé une frame approuvée. L’audit canonique a confirmé 13 identités synchronisées avant la récupération.

## Lots et gratuité — précision utilisateur

L’utilisateur précise que les crédits sont utilisés pour la vidéo et que les images sont gratuites; le parcours image testé affichait effectivement 0 crédit. Il ajoute qu’un prompt clair dans le chat Agent peut demander jusqu’à 24 images. La référence [batch-prompts](../../.agents/skills/google-flow-images/references/batch-prompts.md) et `flow-batch-plan` intègrent cette méthode : identifiants distincts, contraintes communes, prompt complet pour chaque image, sorties séparées et rapprochement du résultat. L’aide officielle décrit les variations multiples (exemple de 20). Un lot réel de 24 n’a pas été lancé pendant cet essai; son plafond reste un retour utilisateur, pas une mesure du dépôt.

Les fonctions `flow-ui.mjs` donnent une entrée souris CDP sans répétition automatique et une saisie qui protège le brouillon. Le probe relève maintenant les cartes `flow-image-tile`, jusqu’à 32 détails pour contrôler un lot de 24, sans exporter leurs URL ou prompts.

L’import Studio, l’ajout de références, le batch réel de 24 et l’édition par masque restent des qualifications distinctes. La génération simple et le téléchargement original sont éprouvés; cela ne prouve pas tous les parcours avancés du site.

## Validation finale des outils

Les quatre suites ciblées passent 29/29 tests : extraction du DOM, sélection du profil et des cibles, entrées protégées et préparation des lots. Le validateur de skill répond « Skill is valid! ». La saisie protégée a également été exécutée dans la page Flow connectée : texte exact relu, puis brouillon vidé par clavier, sans soumission ([reçu](../../work/flow-image-agent-20261026/input-helper-check.json)). Un paragraphe contenteditable visuellement vide contient parfois un saut de ligne; le contrôle initial traite désormais ce cas sans écraser un brouillon existant.
