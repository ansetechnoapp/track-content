# Sélection Flow, import vérifié et galerie des médias — 10 octobre 2026

## Contexte

Le parcours Flow affichait encore « Connexion Google », exigeait une étape de sélection séparée avant import, et n’exposait pas de galerie consultable dans le contexte projet. L’état de sélection provenait de booléens/messages distincts et l’import signalait surtout un nombre et un identifiant de projet. La transition du navigateur manuel vers le contrôleur pouvait également perdre l’intention de reprise au cours de la fermeture CEF.

Le projet réellement concerné est « La discipline bat la motivation », identifiant `projet-0e75c0b0-fc58-4341-a72b-9cc23c87f952`. L’audit en lecture seule avait trouvé deux WEBP Flow déjà rattachés à ce projet, avec reçus et empreintes valides. Le stockage de production est conservé.

## Causes et corrections

- « Connexion Google » dupliquait la page d’authentification intégrée. Le bouton permanent et les consignes qui y renvoyaient ont été retirés. La première activation du sélecteur peut désormais effectuer la transition vers le contrôleur CEF tout en gardant l’URL et l’intention; une page `accounts.google.com` suspend le contrôle et invite l’utilisateur à revenir dans Flow.
- L’ancienne combinaison de booléens laissait le bouton et le compteur diverger. Le contrôleur utilise maintenant des phases explicites, bloque les commandes en attente, rattache les réponses au projet et à la page actifs, et efface les choix à un changement de page ou de projet. Le sélecteur ne cherche plus une image dans les descendants d’un conteneur voisin.
- L’import direct depuis une sélection active met en pause le sélecteur et conserve les choix. Les rapports sont durables, rattachés au projet par contrôle de révision, relus depuis une connexion SQLite neuve, puis vérifient présence, taille, SHA-256 et référence exacte. Les opérations interrompues gardent un reçu et peuvent être vérifiées ou reprises avec le même identifiant.
- L’audit final a repéré une reprise affichée avant qu’un reçu existe si CEF échouait avant d’obtenir son contexte de page. L’événement de reprise est maintenant émis après l’obtention du contexte, et une erreur efface l’action de reprise si le reçu durable est absent. Les tests couvrent reçu présent et reçu absent.
- Une galerie projet lit les tables existantes, regroupe les références locales identiques, distingue les sources externes, et expose Aperçu, Ouvrir, Afficher le dossier, Copier le chemin et l’opération. La première capture a révélé un débordement et des identifiants egui répétés; ces problèmes ont été corrigés avant la capture finale.

## Validation

- `cargo fmt --all -- --check` et `git diff --check` réussissent.
- `cargo test --bin track-content-desktop --features gui-diagnostics` : **293 réussis, 0 échoué, 1 ignoré**.
- Capture CEF du vrai dock natif sur une page loopback et un profil isolé : les boutons apparaissent après « Aller », le mode Google n’est pas présent, et les contrôles passent sur une rangée séparée à faible largeur. Rapport `work/gui-diagnostics/flow-controls-final-20261010/report.json` : `success=true`, `moves=240`, `misplaced_frames=0`, `painted=true`. Captures `initial.png`, `released.png` et `stress.png` dans le même dossier.
- La capture post-build `work/gui-diagnostics/project-media-proof-20261010/project-media-gallery-final-12.png` affiche les deux véritables sources WEBP du projet, leurs tailles (300 850 et 298 856 octets), leurs dimensions (1376 × 768), leur provenance Flow, l’état de vérification, leurs actions et le bon identifiant projet. La capture finale a aussi corrigé le repli de l’en-tête qui tronquait les boutons. Cette recette utilise une sauvegarde SQLite dans `%TEMP%` et des copies binaires dont les SHA-256 correspondent aux sources; la base de production n’est pas ouverte en écriture.
- La carte de reprise est masquée pendant les phases de téléchargement et de vérification pour éviter une seconde commande en file. Après une erreur avec reçu conservé, « Libérer le projet » laisse dossier et reçu en place, tout en permettant de sortir d’une révision qui ne peut plus être rattachée. La galerie n’exécute qu’un worker à la fois et remplace la requête en attente par le dernier projet demandé.
- La carte de reprise est masquée pendant les phases de téléchargement et de vérification pour éviter une seconde commande en file. Après une erreur avec reçu conservé, « Libérer le projet » laisse dossier et reçu en place, tout en permettant de sortir d’une révision qui ne peut plus être rattachée.
- Les maquettes antérieures au code UI sont sous `design/native-desktop-mockups/project-media-import-2026-10-10/`.
- Build de production `track-content-desktop` **0.1.0** (`cargo build --release --bin track-content-desktop`) : `native/track-content-desktop/target/release/track-content-desktop.exe`, 30 068 736 octets, SHA-256 `DE5FA71B8291A76E10D6292172970818B740389509AED8D1484D2A58C837A501`.
- Le [rapport de preuve](../../work/gui-diagnostics/project-media-proof-20261010/final-evidence.json) conserve les empreintes des médias, de la capture galerie, du rapport CEF et du binaire Release.

## Limites de la preuve

Le test CEF a exercé la vue native et ses redimensionnements avec une page locale, sans compte Google. Il ne constitue pas une nouvelle session Flow connectée et n’a pas déclenché un nouveau téléchargement/import du service. Les deux médias affichés dans la galerie sont les fichiers déjà enregistrés, copiés avec leurs empreintes identiques dans le profil de diagnostic. L’ouverture du dossier et du média par action dans l’application ainsi que la persistance après redémarrage restent à confirmer séparément.

Une relance récente du diagnostic CEF a confirmé que Chromium avait chargé la page loopback dans son historique et que le contrôleur était prêt, mais le pixel de viewport capturé par GDI est resté blanc; le scénario s’est arrêté avant les 240 mouvements. Ce résultat d’échec est conservé dans `work/gui-diagnostics/flow-controls-foreground-fixed-20261010/report.json`. Le rapport de dock réussi référencé plus haut demeure la seule preuve de redimensionnement continu.

## Prévention

Conserver les gardes de révision et de projet, vérifier le rapport relu avant tout message de succès, garder les artefacts existants immuables, et rejouer le parcours CEF isolé ainsi que les tests natifs après chaque changement du navigateur, de l’ingestion ou de la galerie.
