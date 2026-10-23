# Audit de l’initialisation des projets et du contexte HyperFrames Studio

## Décision utilisateur

Un agent nouvellement affecté doit initialiser chaque projet selon ses faits et son brief : les documents servent de canevas adaptable, pas de production fixe. Chaque projet canonique doit aussi retrouver son propre espace de travail par défaut dans l’écran HyperFrames Studio du logiciel quand le projet actif change. Le contexte attendu est lié au `projectId` canonique.

L’espace de travail HyperFrames Studio est distinct d’une composition vidéo HyperFrames. La règle du moteur vidéo reste Canvas 2D + WebCodecs pour toute nouvelle composition.

## Résultats de l’audit du 18 octobre 2026

- `native/track-content-desktop/src/hyperframes_studio.rs` fixe l’URL à `http://localhost:3002/` et utilise un seul profil WebView2 persistant. Aucun identifiant de projet n’est transmis.
- `native/track-content-desktop/docs/interface-ui-ux-reference.md` confirme que l’écran actuel ne reçoit pas les projets ou médias de Track Content. La décision utilisateur est donc une fonctionnalité manquante, pas un comportement existant.
- `localhost:3002` ne répondait dans cette session et `agent-control status` ne trouvait aucune session Desktop. Le contrat côté serveur HyperFrames et le rendu live de l’écran n’ont pas pu être inspectés.
- `project/00000011/` ne contient que `users.md`, qui décrit une vidéo de motivation d’une minute sur la santé et le soin de soi. `Info.md` et son titre exact sont absents.
- `pnpm run project:registry-audit` détecte 11 dossiers locaux, 10 lignes d’index, 10 identités Studio/D1 et 10 identités SQLite Desktop; il signale l’absence de `00000011/Info.md`, l’absence de ce dossier dans `Index.md` et des brouillons CapCut référencés indisponibles. Résultat : `divergence`, mutations d’identité bloquées.

## Corrections documentaires appliquées

- `project/AGENTS.md` définit la prise en main adaptable pour un nouvel agent, les contrôles de l’état projet, la conservation de `users.md` et l’obligation d’associer le contexte HyperFrames au bon `projectId`.
- `tools/project-dossier-manager.mjs` génère désormais un plan et un canevas de prompts conditionnels; le plan ne présume plus une séquence de production fixe ni des prompts/médias/voix/animations requis pour chaque dossier.
- `memory/agents/07-logiciel-de-bureau.md` et `native/track-content-desktop/docs/interface-ui-ux-reference.md` consignent le comportement demandé et distinguent la décision du comportement actuellement implémenté.
- `native/track-content-desktop/docs/agent-first-cli.md` renvoie le nouvel agent au bootstrap canonique et lui interdit de déclarer l’espace HyperFrames prêt sans sélection vérifiée.
- `memory/agents/08-remotion-hyperframes.md` distingue l’espace de travail Studio par projet du moteur de composition, sans modifier la règle Canvas 2D + WebCodecs.

## Suite requise

L’intégration logicielle ne peut pas être déclarée corrigée tant qu’un contrat local pris en charge pour créer, ouvrir, isoler et restaurer un espace par `projectId` n’est pas établi. La capture native actuelle est aussi indisponible; la règle d’interface demande une capture correspondante et une maquette avant toute modification UI. Aucun code natif ni état de projet n’a été modifié pendant cet audit.

Le dossier `00000011` ne peut pas être initialisé tant que la divergence du registre n’est pas résolue par les voies canoniques et que son titre exact n’est pas confirmé. Ne pas inventer le titre, créer une identité de remplacement ou modifier les bases à la main.

## Vérifications

- `pnpm exec node --test tests/project-dossier-stub-adoption-contract.test.mjs` : 2 tests réussis, y compris le caractère adaptable des canevas et la conservation d’un `users.md` existant.
- `git diff --check` : réussi; Git n’a signalé que les avertissements de conversion LF/CRLF déjà présents dans l’arbre de travail.
