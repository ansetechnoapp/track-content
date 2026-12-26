# Consignes des agents : tri, hooks actifs et contrôle automatique — 26 décembre 2026

Demande de l’utilisateur : appliquer les sept recommandations issues de l’analyse d’`AGENTS.md`.

## Faits observés

- `CLAUDE.md` pointait vers `AGENTS.md` par un lien Markdown. Claude Code n’importe un fichier qu’avec `@AGENTS.md`.
- Les deux hooks de `.agents/hooks/` ne lisaient que le format d’Antigravity. Dans Claude Code, ils répondaient `{}` et ne bloquaient rien.
- Le fichier 07 était passé de 18 Ko le 8 octobre à 113 Ko. Environ 59 % du texte décrivait l’interface `egui`, supprimée le 8 décembre.
- La règle 05 demandait de lire `memory/index.md` en entier : 272 Ko.
- 34 fichiers `AGENTS.md` et `CLAUDE.md` de `project/*/production/hyperframes/` étaient un modèle générique qui demandait `npm run render` et `npx hyperframes`, interdits ici.
- Les 15 skills du dépôt étaient invisibles dans Claude Code, alors que 13 skills HyperFrames globaux y étaient actifs.
- Règles devenues fausses : `bun` autorisé (retiré le 25 décembre), voix Gemini « sur demande » (moteur n° 1 selon 03), beats de 2 à 6 s (3 à 6 s selon 13), espace HyperFrames Studio à préparer (écran retiré le 21 décembre, commit `c3c00438`), Terminal intégré décrit comme interactif (il lance `cmd /C`).
- L’ancre `07…#L222` d’une fiche du Studio visait déjà la mauvaise règle le jour de son écriture, le 24 décembre.

## Cause

Les décisions datées s’ajoutaient aux fichiers de règles sans remplacer l’ancien texte, et rien ne contrôlait les liens, la taille ou les chemins cités.

## Résolution

1. `CLAUDE.md` importe `AGENTS.md`. `GEMINI.md` n’a pas changé.
2. `.agents/hooks/lib/hook-io.mjs` lit les deux formats. `.claude/settings.json` branche les hooks dans Claude Code. Une réécriture n’approuve jamais la commande à la place de l’utilisateur.
3. `AGENTS.md` commence par six interdits, puis un tableau par tâche. L’orchestration devient conditionnelle : seulement si la tâche se divise en parties indépendantes.
4. Le fichier 07 garde les règles en vigueur (18 Ko). L’ancien texte est conservé mot pour mot dans [l’archive](./regles-logiciel-de-bureau-historique.md).
5. La règle 05 demande une recherche par mots-clés dans `memory/index.md`. Six guides sont alignés.
6. Les 34 modèles renvoient à la racine. `project/00000002/production/hyperframes/AGENTS.md`, qui contient des décisions approuvées, n’a pas été touché. Les skills du dépôt sont visibles dans Claude Code par `.claude/skills/` et les 13 globaux y sont désactivés pour ce projet.
7. `pnpm run scripts:doctor` contrôle les consignes avec `scripts/agent-docs-audit.mjs`.

| Lecture imposée (octets mesurés, fins de ligne LF) | Avant | Après |
|---|---:|---:|
| Tâche simple | 34,0 Ko | 27,3 Ko |
| Code du logiciel de bureau | 149,2 Ko | 47,5 Ko |
| Vidéo, hors rapports trouvés par la recherche | 398,8 Ko | 121,8 Ko |

## Prévention

- Remplacer une règle périmée au lieu d’ajouter une section datée.
- Lier une section (`#titre`), jamais un numéro de ligne.
- Après un changement de skill, lancer `node scripts/sync-claude-skills.mjs`.
- En mode auto de Claude Code, une commande réécrite par le hook CPU peut faire refuser les appels lancés en même temps. Les relancer seuls suffit.

## Validation

- Hooks : 7 tests passent. En direct dans Claude Code, `npm install` a été refusé et `cargo test --jobs 2` a reçu seulement `test`.
- Import : l’ouverture d’un fichier du projet 00000001 a chargé son `CLAUDE.md`, puis `AGENTS.md`.
- Skills : les 15 du dépôt apparaissent dans la session; `hyperframes-creative` est refusé (« disabled … in skillOverrides settings »).
- Archive : identique à l’ancien fichier du commit `961d33a9` après inversion des 7 liens adaptés (112 955 octets, même empreinte SHA-256).
- Doctor : vert; il échoue bien (code 1) sur un fichier d’essai contenant un lien mort et `--jobs 2`. Trois tests couvrent l’audit et les renvois de skills.
- Rust : 54 tests ciblés passent (37 dans `tc-agent-cli`, 17 dans `tc-studio`), dont ceux qui lisent les trois fiches corrigées. Un premier lancement avait donné 5 échecs trompeurs : `TRACK_CONTENT_DESKTOP_DATA_DIR` doit finir par `TrackContent/Desktop`, sinon le profil est refusé.

## Limites

- Codex n’a pas de hooks : les interdits y dépendent de l’agent.
- Les suites complètes web et Rust n’ont pas été lancées; aucun autre test ne lit les fichiers modifiés.
- Restent périmés : plusieurs paragraphes datés de `native/track-content-desktop/docs/agent-first/live-control.md` et la copie `repomix/05_context/` du 8 décembre, qui demande encore la parité avec `egui`.
- Constaté, non corrigé : quand le profil Desktop est refusé ou illisible, le registre des commandes perd toutes les fiches du Studio sans message (`load_skill_catalogs()` ignoré dans `native/track-content-desktop/src/agent_registry/catalog_scripts.rs`).
- Les commits `77fc7e70` (07:10) et `1fdd5558` (07:19), faits pendant la tâche et hors de celle-ci, contiennent ce travail, sauf ce compte rendu, sa ligne d’index et une phrase du fichier 07.
