# Effects · effets de texte animé — guide créatif et opérationnel

Ce catalogue sert à choisir et appliquer un **effet de texte animé** dans l’atelier **Texte & audio**. Le choix n’altère pas le montage : l’utilisateur prévisualise l’effet dans le lecteur partagé puis décide de l’appliquer. Les effets ne transforment pas automatiquement le script en sous-titres et ne remplacent pas la direction artistique.

Le fichier `text-motion-templates.json` est versionné et contient un `input_schema` JSON Schema Draft 2020-12 pour chaque modèle. Il décrit les types et prérequis afin qu’un agent puisse préparer une opération valide. Le résolveur Rust garde les validations métier finales : références de passage et de token, bornes temporelles du passage, longueur réelle des lignes et disponibilité de la piste.

## Qui fait quoi

- Le fichier JSON définit les identifiants, les entrées, les capacités, les valeurs visuelles par défaut et les sorties que l’application sait réellement créer.
- Ce guide explique quand choisir un modèle, comment préserver le sens et comment juger le mouvement.
- L’agent choisit et adapte un modèle; le Studio l’affiche, le prévisualise, puis peut écrire ses clips, traitements et animations dans la composition.
- Le résolveur n’exécute ni JavaScript généré ni code arbitraire. Il accepte les identifiants publiés et développe des opérations typées.

## Parcours d’un agent dans « Texte & audio »

1. Lire le script et les passages déjà reliés à la timeline. Repérer le message, son destinataire, le ton du plan et ce qui doit rester visible.
2. Choisir un passage existant si son texte et son minutage sont fiables. Pour un graphique indépendant, fournir le texte et un minutage explicite. Ne jamais inventer une synchronisation mot à mot.
3. Choisir un effet qui clarifie le propos. Fournir `items` uniquement lorsque le contenu est réellement une liste; ne pas découper une phrase en pseudo-puces.
4. Prévisualiser la composition temporaire dans le lecteur partagé. Regarder le début, l’accent, le temps de lecture, la sortie et la relation avec l’image.
5. Ajuster le texte, la cible ou la durée si nécessaire, puis appliquer. L’application crée des clips texte, des traitements et des animations réversibles par l’historique du Studio.
6. Relire le résultat dans la timeline et l’Inspecteur. Vérifier le rendu final avec le moteur et la chaîne d’export réellement sélectionnés avant de revendiquer une qualification d’export.

## Choisir selon la matière disponible

| Matière | Action de l’agent |
|---|---|
| Audio seul | Comprendre le message à partir de l’audio/transcription disponible. Créer ou vérifier un passage et son timing; signaler les timings estimés. Choisir un effet graphique qui sert le message. Ne pas prétendre que l’effet analyse l’audio ou crée une voix. |
| Vidéo seule | Observer le plan, les sujets et les zones à préserver. Écrire un libellé utile et choisir un timing fourni ou confirmé. Les trois modèles v1 n’analysent pas l’image et n’y ancrent pas encore une annotation. |
| Texte seul | Préserver les mots et leur sens. Choisir un temps de départ et une durée explicites; traiter une liste comme des lignes distinctes fournies par l’utilisateur ou l’agent. |
| Audio + vidéo + texte | Utiliser les passages et repères confirmés, puis composer le texte pour accompagner l’image et le rythme sans répéter inutilement les sous-titres. |

## Modèles exécutables de la version 1

### `kinetic_word_2d` — Mot cinétique 2D

Pour une accroche ou une phrase courte. Le bloc entre avec un glissement et un fondu, reste lisible, puis sort doucement. Si un `token_id` réel est fourni avec un `passage_id`, ce mot reçoit une légère pulsation. Sans token confirmé, l’animation reste sur le bloc entier.

Entrées : `passage_id` ou `text`, `token_id` facultatif, `start_us` et `duration_us` ensemble pour un texte indépendant, `track_id` facultatif. Un texte fourni avec un passage devient une reformulation graphique optionnelle. Les temps sont en microsecondes.

### `framed_card` — Carte encadrée

Pour faire ressortir une information courte. Le texte, le fond et le cadre constituent un bloc cohérent; le bloc arrive et sort en douceur. Le cadre n’est pas un élément 3D.

Entrées : `passage_id` ou `text`, `start_us` et `duration_us` ensemble pour un texte indépendant, `track_id` facultatif. Un texte fourni avec un passage devient une reformulation graphique optionnelle.

### `sequenced_list` — Liste séquencée

Pour deux à huit éléments qui forment déjà une vraie série. Chaque ligne est un clip autonome, avec son fond et son accent coloré; les entrées sont décalées et les lignes restent visibles. L’ordre et le libellé fournis sont conservés.

Entrées : `items` (tableau de deux à huit chaînes), `passage_id` facultatif, `start_us` et `duration_us` ensemble quand aucun passage n’est choisi, `track_id` facultatif. Avec un passage, les clips lui sont liés. Le résolveur ne découpe pas automatiquement une phrase en lignes.

## Contrat d’application agent

Une opération de modification s’écrit dans le lot typé `TextAudioEdit` :

```json
{
  "action": "apply_motion_template",
  "template_id": "framed_card",
  "instance_id": "mc-01",
  "parameters": {
    "passage_id": "passage-01"
  }
}
```

`instance_id` est un identifiant unique pour cette application; il peut être omis si l’agent ne peut pas en générer un. Les temps et durées d’un texte indépendant sont requis ensemble. Le lot d’édition existant contrôle le projet, la composition et la révision, valide toutes les opérations avant la sauvegarde, puis l’enregistre atomiquement.

Dans le Studio, **Prévisualiser** joue une copie temporaire sans modifier la composition; **Appliquer au passage** est l’écriture durable, annulable dans l’historique. Par la CLI, `apply_motion_template` est une mutation durable soumise au contrôle de révision. La commande CLI `preview` rend une composition déjà enregistrée; pour valider le modèle avant toute écriture, ouvrir ses paramètres dans l’atelier et utiliser l’aperçu temporaire.

La capacité de rendu des modèles v1 concerne les **clips texte stylés et leurs animations** dans l’aperçu Pixi du Studio. Le comportement de ces clips dans l’export HyperFrames doit être qualifié sur un rendu représentatif. Cela ne qualifie ni les MotionElements génériques ni le vrai texte 3D.

## Revue créative obligatoire

Avant d’appliquer, répondre à ces questions :

- Quelle idée le spectateur doit-il comprendre ici ?
- Pourquoi ce traitement rend-il l’idée plus claire que le texte seul ?
- Le texte garde-t-il assez de temps à l’écran pour être lu ?
- Le contraste, l’échelle et la position préservent-ils le sujet du plan ?
- Le mouvement conduit-il le regard vers l’information utile, puis le libère-t-il ?
- Une animation ou un accent peut-il être retiré sans perdre le sens ? Si oui, le retirer.

Choisir un autre modèle ou ne rien animer si le texte est déjà clair, si l’image doit dominer ou si une répétition détourne l’attention. Ces modèles sont des points de départ, pas un style universel.
