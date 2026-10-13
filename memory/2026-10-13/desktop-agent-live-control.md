# Pilotage de Desktop ouvert et conversation — 12–13 octobre 2026

## Demande et état initial

L’utilisateur demande qu’un agent externe puisse utiliser le logiciel ouvert, débloquer les parcours, manipuler le navigateur et transmettre des retours en direct. Les commandes métier et CDP existaient, mais sans canal général de conversation ni commandes explicites sur la fenêtre. L’audit canonique initial a confirmé neuf projets synchronisés; aucune identité ou production n’a été modifiée par cette intervention.

## Livraison

- Contrat JSON natif `desktop` et helper Node `agent-control.mjs`, commun à tout client local. État GUI vérifié par heartbeat, identifiant de session renouvelé à chaque ouverture, commandes sérialisées et reçus horodatés.
- Journal durable dans des tables dédiées de la base Desktop : messages utilisateur/agent, état, résultats. Le panneau **Agents** reprend les cent derniers messages et expose saisie, copie et liens. Les commandes passées par l’agent dans le champ utilisateur sont marquées `origin:agent_input`; elles ne deviennent pas une approbation humaine.
- Navigation, sélection explicite du projet, panneau, actualisation, navigateur et mode CDP; entrées natives (clic, glisser, texte, clavier, défilement), captures egui et captures CDP séparées. `sites open` atteint maintenant la fenêtre depuis un autre écran.
- Annulation des commandes encore en file, refus des commandes expirées et des contextes changés, reprise idempotente, finalisation sans dupliquer les événements, absence de rejeu d’une action commencée.
- Documentation commune liée depuis l’index natif, les consignes bureau et `CLAUDE.md`, avec recettes B-roll, motion design, templates et audio.

La frontière reste modulaire : `agent_runtime/contract.rs` possède les DTO, `store.rs` la persistance; `app/agent_runtime_state.rs` les commandes, `agent_runtime_input.rs` les entrées/captures, `agent_runtime_ui.rs` le rendu; `agent-control/core.mjs` et `cdp.mjs` les adaptateurs externes. Les hooks de la façade restent courts. Le découpage des zones anciennes n’est pas déclaré terminé.

## Incidents et prévention

1. Le premier binaire ne contenait pas les diagnostics de capture. Reconstruction avec la feature existante, puis baseline réelle en profil isolé avant les maquettes.
2. Les compilations ont attendu le verrou partagé d’autres constructions. Une estimation de 6144 Mio ne passait pas l’admission mémoire; la suite a ensuite tourné avec 3072 Mio et un worker, en conservant 8192 Mio de réserve. Ce sont des budgets d’admission, pas des pics mémoire mesurés.
3. Le build standard a échoué au remplacement de `target/debug/track-content-desktop.exe` : image ouverte par PID 8116. Ce processus n’a pas été arrêté par cette intervention. `Build-AgentUpdate.mjs` construit désormais une cible du même `src/main.rs`, publie un binaire versionné après SHA-256 et conserve le verrou jusqu’à publication. `--activate` publie atomiquement au chemin debug si Windows le permet. Après fermeture de l’ancienne fenêtre, l’activation a réussi. La nouvelle fonction Rust exige une relance pour charger le code.
4. Le premier essai CDP a découvert la cible et l’URL, mais l’évaluation du formulaire n’a pas renvoyé la valeur attendue. Le détail de l’exception n’avait pas été conservé dans cet essai; une course de chargement était l’hypothèse. Le helper remonte maintenant les exceptions JavaScript et le harnais vérifie l’existence du champ avant mutation. Les rejouements ont réussi; conserver le rapport initial sans le présenter comme un succès.
5. La revue a relevé le risque d’une touche restant enfoncée si sa pression déclenche une navigation. La destination est vérifiée avant le premier événement; les événements de relâchement restent délivrés. Deux tests de frontière couvrent ce cas et le refus avant toute entrée.

## Validation de code, puis revue visuelle

Revue de code effectuée séquentiellement : persistance/transactions, sessions périmées, réservations, annulation, contexte projet, erreurs secondaires, attribution des saisies, séquencement clavier et séparation des autorités. Les tests complets passent : **334 réussis, 0 échec, 1 import D1 opt-in ignoré**. Le log est [conservé](../../work/agent-runtime-2026-10-12/test.log). Le code du registre et les projets existants conservent leurs contrats.

Essais avec vrai shell eframe et CEF, profiles isolés : **14/14 à droite et 14/14 en bas**. Ils vérifient session réelle, navigation, conflit de projet sans publication, clic/saisie/Envoyer, événement durable attribué à l’agent, capture avec SHA-256, cible CDP vérifiée, document prêt, DOM/formulaire réellement modifié, capture navigateur, fermeture normale et disparition de la session vivante. Les entrées sont injectées dans egui; ce n’est pas un essai de souris ou clavier physiques Windows.

- [Rapport droite](../../work/agent-runtime-2026-10-13/final-right/report.json), [conversation](../../work/agent-runtime-2026-10-13/final-right/conversation.png), [page CEF](../../work/agent-runtime-2026-10-13/final-right/browser.png).
- [Rapport bas](../../work/agent-runtime-2026-10-13/final-bottom/report.json), [conversation](../../work/agent-runtime-2026-10-13/final-bottom/conversation.png).
- [Essai initial en échec](../../work/agent-runtime-2026-10-13/live-right/report.json) et [rejeu avant finition](../../work/agent-runtime-2026-10-13/live-right-v2/report.json).
- [Baseline, maquettes et spécification pré-code](../../design/native-desktop-mockups/agent-link-2026-10-12/README.md).

Comparaison visuelle : contrôles et libellés de la conversation présents, onglet sélectionné et autres vues conservées, champ/bouton visibles dans les deux docks, historique défilant sans chevauchement. Les marges latérales ont été corrigées après la première capture. Les fixtures indiquent explicitement leurs messages synthétiques; la saisie par l’agent porte son nom. La capture CDP affiche le champ modifié et « Contrôle réussi ». Le shell extérieur peut différer des maquettes approximatives; cette intervention ne qualifie pas sa refonte générale.

Build final vérifié : SHA-256 `135c4584eb7ad932d4e054a8ae82241ac4af4064095e9a0b24f299a143fa2989`, 63 131 648 octets, cible debug avec diagnostics. Publication versionnée et activation debug réussies. Deux cibles partagent intentionnellement `main.rs`; Cargo le signale par un avertissement. Syntaxe Node, schémas JSON, liens locaux et diff check ont été contrôlés.

Contrôle final dans le profil réel : le nouveau logiciel a été lancé au chemin debug (PID 4112). Le helper a publié le message de disponibilité et ouvert Agents; reçu `609465c5-6c4c-43ee-9515-8edbff41f6e8`, statut `completed/applied`, session vivante. Intervalle vérifié `requested_at_ms=1791848575144` → `completed_at_ms=1791848575346` : **202 ms de file et traitement**, hors démarrage du CLI et temps du modèle. L’audit final confirme encore neuf projets synchronisés. La fenêtre reste ouverte pour l’utilisateur; aucun contenu de production n’a été modifié par ce message.

Les comptes Codex et Claude Code n’ont pas été testés séparément : le client testé est le helper neutre. Authentification Google, téléchargement B-roll, montage complet, écoute audio, comportement minimisé et paquet de distribution ne sont pas qualifiés par ces fixtures locales. Les moteurs absents ou protégés gardent leur état; le canal ne contourne pas leurs reçus. Aucun achat, génération coûteuse ou donnée de production n’a été engagé.
