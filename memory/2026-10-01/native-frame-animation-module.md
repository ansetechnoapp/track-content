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

## Limites restantes

- Aucun rendu réel ni insertion sur copie de brouillon CapCut n’a été exécuté pour ce portage.
- `cargo fmt --check` reste indisponible parce que le composant `rustfmt` n’est pas installé dans le toolchain local; les tests Rust compilent toutefois avec succès.
- La reprise de session dans l’interface après fermeture complète de l’application doit encore être vérifiée sur une installation.
- L’installateur utilisateur, l’exécution sans dépôt et la vérification de tous les réglages contre la source `/tools` restent à valider. Le module est donc partiel, pas certifié en parité complète.
