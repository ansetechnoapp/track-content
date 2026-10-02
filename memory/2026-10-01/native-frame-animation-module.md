# Module natif d’animation des captures CapCut

## Faits observés

- La source `/tools` est `app/components/capcut-frame-animation-studio.tsx`; son moteur existant `tools/capcut-frame-animation-service.mjs` conserve les captures, les rendus asynchrones et les reprises.
- Le module natif expose l’inspection des vidéos du brouillon lié, trois modes (une vidéo, sortie combinée, batch), densité automatique ou manuelle de 30 à 150 captures, durée de 1 à 5 secondes, audio, six presets et leurs réglages de template, ainsi que la position et le titre d’insertion.
- Le moteur fixe ses jobs sous `TRACK_CONTENT_DESKTOP_DATA_DIR/capcut-frame-animation`; en l’absence de cette variable, le parcours web garde son emplacement historique sous `work/`.
- Le runner natif vérifie la liaison unique en lecture seule, l’égalité exacte des titres Studio/CapCut, l’identité actuelle du draft CapCut, les médias explicitement choisis, FFmpeg, l’espace disque et le bail de ressources partagé. Avant insertion, il estime la taille du dossier du brouillon et des MP4 et vérifie l’espace libre sur le volume CapCut. Les artefacts JPEG, MP4 et rapports sont hachés puis placés dans le catalogue Desktop.
- La suite complète détectait que CapCut était ouvert et refusait deux tests qui écrivent uniquement dans des dossiers CapCut temporaires isolés. La garde de `capcut-comparison-service.mjs` s’appliquait globalement, sans vérifier si le dossier cible appartient à la bibliothèque réellement gérée par l’éditeur.
- L’insertion exige CapCut fermé et passe par le moteur de copie; le runner refuse le résultat si la source n’est pas intacte ou si les miroirs ne sont pas cohérents. Capture, rendu et insertion nécessitent une confirmation Desktop fraîche et liée à leurs paramètres.
- Basculer de plusieurs vidéos vers le mode simple réduisait maintenant la sélection à une source au lieu de laisser un état incompatible.

## Résolution appliquée

- Ajout de cinq actions fermées dans `tools/agent-script-registry.mjs`: inspection, préflight, capture, rendu MP4 et insertion. `package.json` expose `capcut:frame-animation` via le gestionnaire allowlisté, et les commandes réutilisent l’ordonnanceur et les confirmations Desktop.
- La garde CapCut des créations/clonages bloque maintenant les écritures dans ses racines configurées pendant que l’éditeur tourne; elle autorise les racines temporaires séparées utilisées par les tests, sans fermer l’application de l’utilisateur.
- Ajout du modèle natif des six templates et d’un écran egui qui expose les réglages, l’état, les sorties consultables, l’aperçu JPEG, les actions de copie/enregistrement et la confirmation explicite de liaison d’une copie.
- Les options de capture, les jobs et leurs rapports suivent le dossier local de l’utilisateur défini pour Desktop; les options web existantes restent inchangées.
- Le guide vidéo décrit les actions CLI et leurs paramètres. Les erreurs de décision et de résultat restent visibles à l’écran d’opération.

## Prévention à conserver

- Ne pas choisir un draft, un média ou un nouveau titre de copie par approximation; revalider le lien `projectId` / `draftId` et les titres strictement identiques avant toute opération.
- Garder le bail `heavy-render` sur les captures/rendus et le verrou `capcut-write` sur l’insertion; le parent transmet son bail aux processus enfants.
- Enregistrer les résultats sous Desktop avec empreinte; ne jamais écrire sur le brouillon source. Le changement de liaison d’une copie reste une décision enregistrée par l’utilisateur.
- Le CLI peut inspecter et précontrôler. Capture, rendu et insertion doivent recevoir l’approbation récente de la GUI Desktop.

## Validation réalisée

- 5 tests Node couvrent la liste blanche d’options, leurs bornes, la sélection des médias, l’estimation du dossier à cloner, le dossier de données par utilisateur et la lecture seule de la liaison exacte; les deux tests de création/clonage CapCut en dossier temporaire passent aussi avec CapCut ouvert.
- `cargo test --quiet`: 47 tests Rust réussis.
- `pnpm run scripts:doctor`: 46 scripts, 5 raccourcis et 54 commandes validés.
- `pnpm run typecheck` réussit. Le build et la suite `pnpm test` passent: 453/454 tests, zéro échec et un test ignoré.
- `node --check` réussit sur le runner natif, le registre et le gestionnaire; le plan CLI d’inspection a été validé sans exécuter d’action CapCut.
- Mise à jour après l’audit complet du dépôt du 1 octobre : la version courante de `cargo test --manifest-path native/track-content-desktop/Cargo.toml` observe 46/46 tests Rust. Le décompte courant est 46; les références précédentes à 47 décrivent une exécution antérieure et ne sont pas le résultat actuel.
- Le dernier audit a aussi exécuté 4 tests Node propres au runner Frame Animation et une suite ciblée de 90 tests Node réussis, 1 ignoré; typecheck, ESLint ciblé et `scripts:doctor` réussissent.

## Mise à jour du 1 octobre 2026 — insertion native append-only

### Faits observés

- La demande native et les règles projet courantes exigent l’ajout d’une nouvelle piste au brouillon CapCut exact lié, en conservant toutes les pistes déjà présentes. L’ancien parcours de copie, décrit plus haut, n’est donc pas le contrat du runner Desktop.
- L’insertion doit fonctionner sans dépendre du serveur web. Les timelines synchronisées et `draft_meta_info.json` sont les fichiers qui changent; les MP4 générés sont copiés dans un sous-dossier propre à l’opération, dans le brouillon lié.
- Le précontrôle de l’espace basé sur la copie complète surestimait les besoins de cette action append-only.

### Résolution appliquée

- Le runner natif appelle l’insertion avec `targetMode: "append-current"`, transmet la liaison exacte `projectId` / `draftId` et un nom de piste, et n’offre plus de reliaison vers une copie. Le service web conserve son mode historique par défaut.
- Un journal transactionnel sous le dossier de données Desktop sauvegarde avec SHA-256 les timelines et métadonnées. Après copie des médias et écriture, le service revérifie le titre, le draftId, l’ajout à la fin, l’identité de toutes les anciennes pistes et les miroirs; il valide la transaction seulement après le reçu natif. Une erreur déclenche une restauration. Les transactions en attente sont restaurées à la reprise; une transaction validée nettoie son journal.
- Le précontrôle estime désormais les sauvegardes des fichiers CapCut et les médias de sortie, y compris les volumes concernés.
- La fenêtre Desktop présente l’action « Ajouter au brouillon lié », le nom de piste et le résultat/audit exact.

### Prévention à conserver

- Ne jamais modifier ou remplacer une piste existante pendant cette insertion; toute nouvelle sortie doit être une piste supplémentaire du draft explicitement lié.
- Exiger CapCut fermé, bail `capcut-write`, confirmation Desktop récente et liaison exacte avant l’écriture. Garder le verrou jusqu’à la vérification des miroirs et à la validation du reçu.
- Conserver les copies de médias et sauvegardes dans la transaction; restaurer les timelines, métadonnées et sous-dossier produit lors d’un échec ou d’une reprise interrompue.
- Les tests CapCut restent limités aux fixtures synthétiques. Le paquet r8 précède les sources actuelles et ne valide pas ce changement.

### Validation réalisée

- `pnpm exec node --test tests/capcut-frame-animation-native-runner.test.mjs`: 6/6 tests réussis.
- `pnpm exec node --test tests/capcut-frame-animation-append-integration.test.mjs`: 1/1 réussite sur profil temporaire, avec vidéo synthétique, capture 30 images, rendu, ajout dans le même draft, piste originale identique, métadonnées inscrites et trois miroirs identiques. La fixture utilise l’encodeur MPEG-4 disponible; le binaire FFmpeg fourni ne contient pas `libx264`.
- Les tests génériques de transaction vérifient restauration, récupération après interruption, validation et rejet de chemins hors projet. Aucun brouillon CapCut réel n’a été modifié.
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --jobs 4`: 102 tests réussis, 1 ignoré, après les changements d’interface. L’assembleur et le smoke test du paquet restent à relancer pour les sources et la liste de fichiers actuelles; r8 est antérieur à cette insertion.

## Limites restantes

- Aucun rendu réel ni insertion sur copie de brouillon CapCut n’a été exécuté pour ce portage.
- `cargo fmt --check` reste indisponible parce que le composant `rustfmt` n’est pas installé dans le toolchain local; les tests Rust compilent toutefois avec succès.
- La reprise de session dans l’interface après fermeture complète de l’application doit encore être vérifiée sur une installation.
- L’installateur utilisateur, l’exécution sans dépôt et la vérification de tous les réglages contre la source `/tools` restent à valider. Le module est donc partiel, pas certifié en parité complète.
