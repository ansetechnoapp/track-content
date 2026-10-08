# v5.17 — Atelier des dossiers

Cette reprise transforme « Dossiers et prompts » en espace documentaire natif : une bibliothèque locale reste visible à gauche, le document occupe le centre et les opérations d’import/création disposent de leur propre vue. La WebView `/tools` métier React n’est pas concernée.

## États proposés

![État sans projet et registre local vide](native/dossiers-projectless-empty-registry.png)

![Lecteur de dossier avec document synthétique sélectionné](native/dossiers-library-reader-synthetic.png)

![Import et création locale avant aperçu](native/dossiers-import-create-synthetic.png)

![Conflit de sauvegarde de users.md](native/dossiers-users-notes-conflict.png)

La vue de lecture conserve la source canonique en place et rend les quatre documents de base ainsi que les prompts et scènes accessibles par onglets. Seul `users.md` est éditable. La vue Import/Création sépare l’aperçu en lecture seule de l’écriture locale confirmée. La variante de conflit conserve le brouillon et expose la version enregistrée en lecture seule.

Le [relevé code–capture–proposition](implementation-notes.md) explique ce qui a été observé et ce qui reste une proposition. Le [manifeste](../observations/build-current/module-dossiers-current-v517-manifest.json) relie les captures du build actuel et les maquettes par leurs empreintes.

Les deux captures du build montrent des états de fixture isolée; les quatre PNG de cette version sont des maquettes, pas des captures exécutables. Tous les noms, identifiants et contenus de dossier visibles dans les maquettes sont synthétiques. Aucun import, création, audit de parité ni enregistrement de notes n’a été déclenché.
