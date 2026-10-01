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
