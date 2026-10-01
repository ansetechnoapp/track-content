# Texte dynamique natif — 30 septembre 2026

## Faits observés

- `/tools` expose le module `dynamic-text` avec six templates, un titre, un texte de 5 000 caractères au plus, une durée de 3 à 180 secondes, une couleur accent, une barre de progression, des cues synchronisés, un précontrôle de zone sûre, un export SRT/manifeste et des rendus MP4 Remotion preview/final.
- Le prototype natif recensait le module dans le catalogue mais ne proposait pas d’écran métier ni de commandes CLI pour ces actions.
- L’application Desktop utilise déjà SQLite sous `%LOCALAPPDATA%\TrackContent\Desktop`; ses résultats sont référencés par empreinte et rattachés à un `projectId`.

## Cause confirmée

Le catalogue de parité décrivait les réglages web sans les exécuter. Les domaines de cues, précontrôle et manifeste étaient TypeScript côté web, tandis que les actions d’export et l’interface egui n’étaient pas raccordées au stockage de résultats natif.

## Résolution appliquée

- Ajout d’un écran natif avec les six templates, les entrées de titre/texte/durée/couleur/progression, la prévisualisation des cues et le précontrôle des lignes.
- Persistance du brouillon dans SQLite par `projectId`, distincte entre projets.
- Ajout de la génération SRT/manifeste dans le domaine Rust et d’un enregistrement sans écrasement des deux fichiers, avec SHA-256 et une seule transaction SQLite pour l’opération et ses artefacts.
- Ajout des commandes fermées `dynamic-text validate` et `dynamic-text export`, du schéma de demande v1 et de leur découverte dans `tool dynamic-text`.
- À la rédaction initiale de ce compte rendu, le rendu MP4 Remotion et la reprise n’étaient pas raccordés.

## Prévention

- Conserver les paramètres, cues et limites de la source (`3–180 s`, 5 000 caractères, 400 cues, six identifiants de template) comme contrat partagé entre GUI et CLI.
- Garder les commandes CLI fermées et refuser les champs JSON inconnus.
- Ne déclarer le module complet qu’après tests du rendu approuvé, des fichiers, des erreurs, de la reprise et de l’installation hors dépôt.

## Validation

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 27/27 tests réussis, incluant la génération des cues, le schéma CLI fermé, l’écriture/hachage SRT-manifeste et l’atomicité SQLite multi-artefacts.
- Smoke CLI `tool dynamic-text` : les deux commandes natives sont présentes dans le catalogue.
- `git diff --check` passe; Git signale uniquement les conversions de fins de ligne de fichiers déjà modifiés.
- Aucun rendu MP4, brouillon CapCut, dossier de production, projet utilisateur ou base réelle n’a été modifié.
- `cargo fmt` n’est pas disponible dans le toolchain installé; la validation a utilisé la compilation/test Rust.

## Mise à jour — raccordement du rendu Remotion

- Le code courant expose `video.dynamic-text-preflight` et `video.dynamic-text-render`; l’écran egui fabrique une requête JSON v1 bornée par projet, puis vérifie le reçu et inscrit MP4 + opération dans SQLite.
- La matrice native et le README décrivent désormais ce raccordement comme partiel mais présent. Le précontrôle ne démarre pas le navigateur Chromium; le rendu est soumis à l’approbation Desktop et au bail partagé.
- La suite Rust courante compte 37 tests réussis et inclut l’enregistrement atomique du reçu MP4; `pnpm typecheck` et 20 contrats Node ciblés passent dans la même validation que le port Quiz vidéo.
- Aucun rendu MP4 dynamique n’a été lancé dans cette tâche; les opérations d’installation, reprise et test hors dépôt restent à faire.

## Mise à jour — accès universel aux artefacts, 30 septembre 2026

- Le centre Opérations expose maintenant pour chaque artefact local les actions « Ouvrir », « Afficher le dossier » et, pour JSON/TXT/MD/SRT/VTT/CSV, « Copier le contenu » jusqu’à 4 Mio.
- Avant toute action, le chemin est canonicalisé et doit désigner un fichier existant sous `%LOCALAPPDATA%\TrackContent\Desktop`; les références hors racine, manquantes et chemins relatifs sont refusés.
- Le catalogue Quiz vidéo expose son précontrôle allowlisté aux côtés du rendu approuvé.
- Validation après ces changements : `cargo test --manifest-path native/track-content-desktop/Cargo.toml --quiet` passe 37/37; `node --test tests/dynamic-text-render-runner.test.mjs tests/quiz-video-desktop-render-runner.test.mjs tests/native-script-bridge.test.mjs` passe 14/14.
- Aucun rendu n’a été lancé. L’installateur, la parité de tous les modules et la lecture vidéo intégrée restent à faire; le binaire complet prêt à installer n’est pas livré.
