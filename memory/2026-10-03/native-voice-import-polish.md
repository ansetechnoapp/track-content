# Nettoyage autonome d’un enregistrement importé — Track Content Desktop — 3 octobre 2026

## Contexte

Le module Voix natif devait permettre le nettoyage d’une prise importée sans préparer d’abord une demande Edge TTS. Le travail s’est limité au parcours Voix, à son catalogue natif, au script existant et à ses tests. Aucun autre module n’a été modifié.

## Symptôme observé

- L’écran Voix n’affichait ses actions allowlistées qu’après la création d’une demande TTS; `audio.voice-polish`, pourtant déjà enregistré, était donc inaccessible pour un simple enregistrement.
- Le script vérifiait d’abord que la sortie audio n’existait pas, puis supprimait cette destination juste avant le renommage même quand `--force` était absent. Un fichier créé entre le contrôle et cette suppression pouvait être perdu.
- Un `reportPath` existant était remplacé par `writeFile` sans contrôle.
- La constante `MAX_AUDIO_BYTES` borne le fichier produit dans `validateOutput`; elle ne définit pas une limite de taille d’entrée. Une première lecture du nom de la constante a conduit à proposer à tort cette limite pour l’import; l’interface et le catalogue ont été corrigés pour ne pas l’affirmer.

## Cause confirmée

Le chemin GUI importé n’était pas indépendant du formulaire TTS. Dans le moteur, l’absence de `--force` n’était contrôlée qu’avant le rendu audio; la publication finale utilisait néanmoins une suppression inconditionnelle. Le rapport JSON n’avait aucun contrat de non-remplacement.

## Résolution

- Le module natif fournit un sélecteur de fichier audio, un choix de dossier et des chemins proposés uniques (`-nettoyee.wav` et `-rapport.json`, suffixés en cas de collision). La source reste intacte.
- Le panneau sélectionne directement l’action allowlistée `audio.voice-polish`, avec le profil enregistré, sans demande TTS. Les paramètres de chemin restent liés au sélecteur; la GUI conserve le précontrôle, la confirmation Desktop et les statuts du gestionnaire.
- Après un run, le panneau présente le WAV et le rapport effectivement déclarés dans les entrées de l’opération, avec copie du chemin et ouverture dans l’application associée.
- Sans `--force`, le moteur publie chaque fichier temporaire par lien dur atomique dans le même dossier. Une destination apparue après le précontrôle provoque donc une erreur `EEXIST`; elle n’est pas supprimée. Le rapport est précontrôlé puis publié de la même façon. Si une collision tardive du rapport survient après la publication du WAV, le run signale l’erreur et laisse le WAV valide accessible; il ne supprime jamais un chemin qui pourrait avoir changé de propriétaire entre-temps.
- La comparaison des chemins tient compte de la casse Windows pour que deux écritures ne ciblent pas la source avec des lettres différentes. L’API interne suit maintenant elle aussi le défaut CLI `force: false`.
- Trois tests déterministes ont été ajoutés : collision de rapport avant traitement, collision de destination après précontrôle et alias de chemins Windows ne différant que par la casse. Ils vérifient la conservation du fichier concurrent et de la source.
- Le catalogue natif et `docs/tool-parity.md` signalent ce nouveau parcours tout en gardant le module en statut partiel.

## Prévention

- Ne jamais traiter un précontrôle `exists == false` comme une réservation de destination. La publication sans remplacement doit être atomique et échouer si un autre fichier apparaît.
- Rejeter aussi une destination qui ne diffère de la source que par la casse sur Windows; le test de chemin doit suivre les règles du système cible.
- Ne pas effacer une destination publiée pendant le nettoyage d’une erreur ultérieure sans comparer de façon fiable son identité; préférer conserver et afficher un artefact valide.
- Traiter le rapport et l’audio comme deux sorties distinctes à protéger; vérifier qu’elles ne désignent ni la source ni l’une l’autre.
- Ne pas déduire une limite d’import depuis une garde portant sur la taille du fichier rendu. Suivre le contrôle concret et son emplacement.
- Garder cette action allowlistée, sous plan puis confirmation Desktop, et ne pas exposer `--force` dans l’interface.

## Validation

- Revue statique du chemin GUI, de l’entrée de registre, de la publication audio et de l’écriture du rapport.
- `tests/voice-polish.test.mjs` passe 5/5 sous `tools/resource-scheduler.mjs` avec un bail `light` de 512 Mio et 1 thread. Le test de traitement produit un WAV synthétique de 0,8 s avec FFmpeg; aucun réseau ni CapCut n’est utilisé.
- Aucun build Cargo ni rendu vidéo n’a été exécuté pour cette validation ciblée.

## Limites / risques

- Le rendu visuel de l’écran, l’écoute d’un vrai fichier audio, le paquet courant, la validation sur une entrée utilisateur et l’action séparée de génération des quatre profils en lot restent à réaliser.
- La limite existante de 200 Mio concerne la sortie audio produite; cette interface n’ajoute pas de limite d’entrée qui n’était pas présente dans le contrat du script.
