# Adaptateur natif Variations visuelles — 30 septembre 2026

## Faits observés

- Le service web `tools/capcut-visual-variation-service.mjs` disposait déjà de l’inspection CapCut, de quatre recettes FFmpeg, de rendus MP4 image-only et du miroir horizontal sur copie vérifiée.
- Le service écrivait son état dans `work/` par défaut et l’interface `/tools` contenait la sélection des médias ainsi que la configuration du watcher.
- Le prototype natif n’exposait auparavant le module que comme inventaire; aucun des quatre parcours n’était proposé depuis sa GUI ou sa CLI fermée.
- `native/track-content-desktop` dispose d’une base SQLite par utilisateur sous `%LOCALAPPDATA%\TrackContent\Desktop` et d’un pont de scripts contrôlé par registre.

## Cause confirmée

- Le moteur hérité dépendait du stockage et du cycle de vie du service web; le runner natif devait rediriger ses sorties vers Desktop et vérifier la base/lien local sans utiliser les données d’entrée comme identité suffisante.
- L’exécution d’un miroir renvoie une nouvelle copie CapCut. Remplacer automatiquement la liaison Studio aurait contourné la décision humaine et les gardes d’unicité et de titre exact.
- Le module n’avait pas de contrat d’artefact utilisable par le centre de résultats natif pour les reçus d’inspection et de précontrôle.

## Résolution

- Créé `tools/capcut-visual-variation-native-runner.mjs` avec actions fermées `inspect`, `preflight`, `mirror` et `render`. Il vérifie `projectId`, le `draftId` lié et les titres identiques via une ouverture SQLite en lecture seule.
- Redirigé l’état et les sorties du service vers le dossier Desktop lorsque le runner natif l’appelle; les reçus d’inspection, de précontrôle et de résultat portent chemin, taille et empreinte des artefacts.
- Le précontrôle examine la sélection explicite des vidéos, disponibilité des sources, FFmpeg/filtres/encodeur, espace Desktop, budget scheduler, verrou de rendu et état fermé de CapCut pour la copie miroir.
- Ajouté quatre scripts au registre fermé; ils sont annoncés dans le catalogue commun GUI/CLI et soumis au même scheduler, aux mêmes ressources et confirmations Desktop.
- Créé l’écran egui de Variations visuelles avec contexte projet/brouillon, inspection, sélection manuelle des vidéos, quatre recettes, précontrôle et causes de blocage, rapports copiables, artefacts ouvrables et progression/annulation via le pont existant.
- Les exécutions inscrivent opérations et artefacts dans SQLite après vérification du chemin Desktop et de SHA-256. Les échecs de résultat ou d’enregistrement apparaissent dans l’écran et dans l’historique.
- La copie miroir reste indépendante jusqu’au clic explicite de liaison. L’update du `draftId` et l’opération qui journalise la décision humaine sont atomiques; titre exact, ancien `draftId` attendu et unicité du nouveau brouillon sont revérifiés.
- Mis à jour le catalogue, le README et la matrice de parité. Le statut reste partiel : watcher continu, comparaison/aperçu intégré, tests sur copies CapCut et installateur manquent.

## Prévention

- Ne pas sélectionner automatiquement les vidéos réutilisées : le module Desktop demande une sélection explicite avant précontrôle ou traitement.
- Ne pas modifier la liaison lors d’un rendu miroir; seule l’action GUI de liaison validée peut la remplacer, et sa décision est inscrite avec la mutation SQLite.
- Vérifier les sorties dans le dossier Desktop avec la taille et l’empreinte annoncées avant d’ajouter les artefacts au projet.
- Conserver l’état du portage « partiel » jusqu’à ce que watcher, comparaison, aperçu intégré, copies de brouillons et installateur soient validés.

## Validation réalisée

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --quiet` : 38/38 tests Rust réussis, dont le test de transaction de liaison CapCut et de décision humaine.
- `node --test tests/capcut-visual-variation-native-runner.test.mjs tests/visual-variation-contract.test.mjs` : 9/9 tests réussis. Les contrôles du runner utilisent une base temporaire et ne modifient aucun projet CapCut.
- `pnpm run scripts:doctor` : registre valide, 41 scripts agents, 5 raccourcis et 53 commandes pnpm.
- `node --check tools/capcut-visual-variation-native-runner.mjs` : réussi.
- `git diff --check` : réussi; Git affiche seulement ses avis existants de normalisation LF/CRLF.
- `cargo fmt` indisponible car `rustfmt` n’est pas installé dans le toolchain stable.
- Aucun rendu FFmpeg réel ni aucune écriture CapCut réelle n’ont été lancés; le test sur copies de brouillons reste à faire.

## Limites

Le watcher ne reste pas actif après fermeture de l’application et la GUI n’intègre pas encore de comparateur ni de lecteur vidéo. Le portage des 18 modules, la migration finale de `/tools`, le paquet autonome Windows, l’essai sur un compte sans dépôt et le flux complet de production ne sont pas terminés. L’ancien `/tools` reste disponible.

## Mise à jour du 1 octobre 2026 — miroir natif append-only

### Faits observés

- Le parcours natif précédent réutilisait la copie du service web et demandait de relier une copie. Cela ne satisfaisait pas la règle actuelle du produit Desktop : garder le brouillon CapCut lié et ajouter la sortie sur une nouvelle piste sans changer les pistes existantes.
- Un miroir visuel peut être représenté par une piste vidéo de premier plan qui réutilise les matériaux sélectionnés et leurs segments visibles, avec l’état horizontal demandé. Cette piste recouvre l’image source aux mêmes positions sans réécrire les segments originaux.

### Résolution appliquée

- Le runner natif appelle maintenant `applyHorizontalMirror` avec `targetMode: "append-current"`, transmet une autorisation qui relit le lien SQLite exact avant et après l’écriture, et renvoie le même `draftId` et titre dans le reçu.
- Le service crée une piste `Track Content · Variation miroir · <signature>` avec les occurrences visibles sélectionnées. Le nom déterministe permet de reconnaître une sortie déjà appliquée. Une demande inverse produit une nouvelle piste corrective au-dessus, au lieu de modifier ou retirer une piste déjà existante.
- Les pistes natives de variation sont exclues de l’inventaire de sources afin de ne pas les réutiliser comme média d’entrée lors d’une opération suivante.
- Les timelines valides sont sauvegardées dans une transaction Desktop SHA-256, copiées de façon cohérente vers les miroirs, puis contrôlées pour l’identité du draft, la préservation exacte des pistes antérieures et le contenu de la nouvelle piste. Une erreur restaure les fichiers; le prochain run récupère toute transaction interrompue.
- Le précontrôle réserve la taille de la sauvegarde sur Desktop et la taille des écritures temporaires sur le volume CapCut. La GUI native et son catalogue n’offrent plus de liaison de copie pour cette action. Le parcours web historique n’a pas été modifié dans cette tranche.

### Prévention à conserver

- Garder l’append natif explicitement séparé du mode copie du service historique. Ne pas changer automatiquement le lien Studio/CapCut.
- Vérifier le bail `capcut-write`, CapCut fermé, l’identité unique projet/draft/titre, les pistes originales et les miroirs avant d’accepter un reçu.
- Le miroir correctif est une piste additionnelle. Ne jamais supprimer, déplacer ou réécrire une piste antérieure, y compris une piste Track Content générée précédemment.
- Les tests de cette tranche utilisent un profil CapCut temporaire; ne pas exécuter l’écriture sur un draft utilisateur comme test.

### Validation réalisée

- `pnpm exec node --test tests/capcut-visual-variation-native-runner.test.mjs tests/capcut-visual-variation-append-integration.test.mjs`: 5/5 réussis. Le test synthétique vérifie la création, l’idempotence, l’ajout d’une piste corrective, les miroirs identiques, l’état exact du lien SQLite et l’empreinte des artefacts.
- `node --check` réussit sur le runner natif et le service. Aucune vidéo utilisateur n’a été modifiée.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --jobs 4`: 102 tests réussis, 1 ignoré après le retrait de l’ancien écran de liaison de copie. L’installateur actuel ne contient pas cette version.
