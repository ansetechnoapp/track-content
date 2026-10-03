# Surveillance des Variations visuelles dans Desktop — 3 octobre 2026

## Contexte

- Projet : Track Content Desktop, module natif CapCut · Variations visuelles.
- Action : portage du watcher de variations visuelles après confirmation explicite Desktop, 3 octobre 2026.

## Symptôme observé

- Le service `/tools` conserve la configuration du watcher et relance une inspection toutes les cinq secondes.
- Avant cette tranche, le module Desktop proposait inspect, précontrôle, miroir append-only et rendu, mais aucun état durable de surveillance, démarrage, arrêt ou reprise au lancement de l’application.

## Cause confirmée

- Le watcher Web était attaché au cycle de vie du service JavaScript et à son registre de watchers. Le runner Desktop ne persistait aucun watcher et le point d’entrée GUI ne relançait aucun worker.
- Le runner natif disposait déjà des vérifications de liaison CapCut exacte et du service d’append transactionnel; ces éléments ne suffisaient pas à fournir une surveillance continue ni son arrêt durable.

## Résolution

- Ajout d’un état SQLite par projet pour la sélection, l’activation, les observations d’empreinte, le statut, l’approbation et le dernier résultat, ainsi qu’un bail d’identité du worker.
- Ajout au runner des actions fermées `watch-status`, `watch-start` et `watch-stop`, plus des points d’entrée internes réservés au worker et à la reprise au démarrage.
- Le worker détaché emploie le runtime Node de l’installation et le runner allowlisté, sans arguments fournis par l’agent, sans fenêtre, sans approbation héritée et sans bail transmis. Il n’acquiert `capcut-write` que pour un append candidat.
- Un append attend deux fingerprints identiques, CapCut fermé et le bail scheduler; la liaison projectId/draftId/titre et le fingerprint observé sont revérifiés avant l’append. La modification réutilise `targetMode: "append-current"`, passe par le journal de transaction et vérifie les pistes avant commit.
- L’arrêt désactive le watcher dans SQLite et est coopératif. Un append en cours reste `stopping` jusqu’à la fin ou au rollback; un cycle qui n’a pas passé la dernière garde d’activation est abandonné.
- Ajout des trois actions au registre natif, de tests Node ciblés non exécutés et de la reprise du worker lors du démarrage GUI Windows.

## Prévention

- Ne jamais démarrer la surveillance sans la confirmation Desktop récente, une sélection explicite de vidéos visibles et le lien exact du projet actif.
- Garder le worker séparé des exécutions courtes du registre. Ne lui transmettre ni lease de ressource, ni code, ni arguments provenant de l’agent.
- Toute future modification du watcher doit préserver la double observation, la revalidation d’identité et d’empreinte, le verrou `capcut-write` limité à l’append, et l’arrêt durable.

## Validation

- Contrôles effectués : inspection statique des gardes `applyHorizontalMirror` et de sa transaction d’append, des actions de registre, de l’entrée GUI de reprise et des schémas SQLite modifiés.
- Des tests ciblés couvrant les actions fermées, les deux observations et l’état d’arrêt persistant ont été ajoutés au fichier de test du runner.
- Les tests, la compilation Cargo, le build, le parcours GUI et l’essai sur copie CapCut n’ont pas été exécutés dans cette tranche; aucune réussite d’exécution n’est revendiquée.

## Limites / risques

- Le raccordement de l’interface Desktop et de ses libellés d’état est réalisé séparément; cette note ne valide pas le parcours utilisateur de bout en bout.
- Le worker et le runner modifiés ne sont pas encore inclus dans un nouveau paquet installé. La validation sur une copie CapCut et la reprise réelle après fermeture/réouverture restent à faire.
- La surveillance applique le miroir directement au brouillon lié, conformément au parcours natif append-only; elle ne crée pas la copie en attente de liaison du watcher Web.
