# Compte rendu — une règle, un seul fichier propriétaire

Date : 2026-10-07. Périmètre : `AGENTS.md`, `project/AGENTS.md`, `tools/video-production/README.md`. Commit : `95133eb5`.

## Faits observés

- Sept sujets étaient écrits **deux fois** avec des formulations différentes entre `AGENTS.md` et `project/AGENTS.md` : interdiction du navigateur, cycle de création de dossier + projection Desktop, audit du registre, politique vocale, densité 12 prompts / clip de 8 s, gestionnaire de paquets, consultation depuis `/tools`.
- La politique vocale était écrite **quatre fois** : `AGENTS.md` §3, `project/AGENTS.md` § Automatisation, `tools/video-production/README.md` § Politique de moteur vocal, plus une ligne de `memory/index.md`.
- La divergence avait déjà commencé : la porte `status` = `approved` + `continue_allowed` = `true` n'existait que dans `project/AGENTS.md`; `TRACK_AGENT_SCRIPT_OWNER` n'existait que dans `project/AGENTS.md`; la reprise « démarrage + 60 s, 30 s après échec » et la pré-synchronisation de `projects list`/`projects show`/`agent context` n'existaient que dans `AGENTS.md`; l'interdiction d'écrire dans **SQLite native ou CapCut** n'existait que dans `AGENTS.md` (D1 seulement dans `project/AGENTS.md`).
- Un invariant n'existait **nulle part** : « toute écriture dans un brouillon CapCut exige CapCut fermé » était dit partiellement deux fois (conversion de légendes d'un côté, export de l'autre).
- Le terme « projet Studio » avait deux sens : §2 déclarait `/studio` en échec, alors que §7 et les `Info.md` s'appuyaient sur « projet Studio ».

## Cause confirmée

- Une convention de mise à jour héritée, pas une faute d'écriture : `memory/2026-10-05/desktop-project-registry-cache-refresh.md` et `memory/2026-10-06/shared-voice-review-native-web.md` consignent chacun « consignes **racine et `project/AGENTS.md`** mises à jour ». Répercuter un correctif dans plusieurs fichiers fabrique mécaniquement un doublon, et le premier correctif partiel crée la divergence.
- `memory/index.md` (ligne de conventions) définit bien `AGENTS.md` = règles permanentes et `memory/` = incidents, mais **jamais la frontière avec `project/AGENTS.md`**. C'est cette absence de règle de partage, et elle seule, qui explique l'état constaté.
- Sur le vocabulaire : le collision vient du code, pas des consignes. `app/server/studio-content-project.ts` (commentaire, lignes 14-16) pose que la table `studio_projects` « n'est plus écrite » et que le seul magasin réel des projets de travail est celui des outils ; `tools/project-dossier-manager.mjs` (ligne 224) inventorie via `/api/content-production/projects`, et les sept `Info.md` portent un `projectId` de forme `projet-<uuid>`. Donc « Identifiant Studio » dans les données désigne `content_production_projects`, jamais la route `/studio`.

## Résolution appliquée

1. Nouvelle section `AGENTS.md` §8 « Répartition des consignes entre fichiers » : une règle dans un seul fichier, ailleurs un pointeur ; un correctif met à jour le propriétaire et vérifie les pointeurs ; plus le test d'appartenance par fichier (`AGENTS.md` = transversal, `project/AGENTS.md` = registre, README/registre = lancement, docs natif = plan produit, `memory/` = faits datés).
2. `AGENTS.md` devient autorité unique : politique vocale (avec `continue_allowed`, `audio.kokoro-fr` et son motif d'autorisation, extrait d'audition, interdiction de réutiliser un résultat `rejected`/`interdit`), `TRACK_AGENT_SCRIPT_OWNER`, invariant « CapCut fermé » pour toute écriture en piste.
3. `project/AGENTS.md` devient autorité unique des procédures de registre : l'§ Automatisation de `AGENTS.md` ne garde qu'une puce pointeur + deux contraintes transversales ; `project/AGENTS.md` reçoit les faits migrés (D1/SQLite/CapCut en écriture directe, ancienne création autonome SQLite, résolution `desktop_data.rs`/`tools/desktop-data-root.mjs` et virtualisation `%LOCALAPPDATA%` sous Codex AppX, cadence de reprise 60 s / 30 s et pré-synchronisation).
4. Six copies supprimées et remplacées par des pointeurs dans `project/AGENTS.md` (navigateur, `owner_key`, voix, densité, paquets, CapCut fermé) et deux dans `tools/video-production/README.md` (politique moteur vocal, narration sans audition validée).
5. §7 renommé « Identité et liaison des projets de production / CapCut » avec un sous-§ « Vocabulaire exact » : projet de production = `content_production_projects`; « Identifiant Studio » = libellé historique de données à ne pas renommer; surface `/studio` = `app/features/studio/` + `/api/studio/projects` + `studio_projects`, en échec. La ligne §2 sur `/studio` gagne sa portée exacte.
6. `AGENTS.md` §10 corrigé : RTK Query ne pointe plus « Studio » mais les projets de production, avec interdiction explicite de brancher un nouveau consommateur sur `studioProjects` (`api/studio/projects`), qui lit la table morte.
7. Résiduel du pass 1 tranché : §7 garde l'invariant (unicité, titre exact), `project/AGENTS.md` ne garde que la mise en œuvre.

## Prévention à conserver

- Ne jamais « répercuter » une consigne dans un second fichier : désigner le propriétaire, écrire un pointeur.
- Le libellé `Identifiant Studio (`projectId`)` est un **format de fil**, parsé en dur par `native/track-content-desktop/src/project_registry_sync.rs` (l. 65, 126) et `src/dossiers.rs` (6 sites), plus `tests/hyperframes-native-runner.test.mjs` (l. 118). Le renommer exige un patch Rust + tests + sept `Info.md` dans le même lot ; la prose, elle, est libre.
- `AGENTS.md` sert aussi de **marqueur de racine** : `src/project_root.rs` exige `AGENTS.md` + `Index.md`, `src/terminal.rs` exige `AGENTS.md` + `package.json`, et `src/dossiers.rs` n'autorise que les noms `AGENTS.md` / `Index.md` / `memory-index.md`. Ces trois fichiers ne sont pas des candidats à un renommage ou à une scission.
- Aucun test ni script ne parse le prose de `AGENTS.md` (0 occurrence dans `tests/`) : restructurer le texte est sans risque tant que les noms de fichiers sont conservés.
- Avant de reprendre l'édition de ces fichiers, vérifier l'empreinte SHA-256 : une écriture croisée a été observée pendant la session (ajout du §12 « Migration progressive de Remotion vers HyperFrames » à 08:52:11, puis ré-enregistrement des trois fichiers à 08:56:15-16). Contenu retrouvé intact ; le commit de jalon a protégé le travail.

## Validation réalisée

- Tous les chemins et commandes cités par les consignes existent : `project/Index.md`, `project/AGENTS.md`, `tools/{agent-script-registry,agent-script-manager,project-dossier-manager,resource-scheduler,desktop-data-root,capcut-caption-conversion-service}.*`, `pnpm run project:registry-audit`, les quatre docs `native/track-content-desktop/docs/`, `src/script_bridge.rs`. Une référence morte : `MEMOIRE_CAPCUT_COMPARATIF.md` n'existe plus (`AGENTS.md` §8).
- Empreintes après édition : aucune divergence de contenu entre les copies ; les huit faits uniques sont relocalisés un par un et vérifiés par recherche (`continue_allowed` 2 sites racine, `TRACK_AGENT_SCRIPT_OWNER`, « toutes les 60 secondes » et `desktop_data.rs` désormais dans `project/AGENTS.md`).
- Aucun renommage de fichier, aucune mutation d'identité de projet, aucune écriture en base : `project:registry-audit` non relancé car aucun projet n'a été touché. Fins de ligne LF préservées. `typecheck`/`lint`/tests non relancés : seul du markdown a changé.
- Métriques honnêtes : `AGENTS.md` +644 octets, `project/AGENTS.md` −792, `tools/video-production/README.md` −209. La réduction de contexte n'est pas l'effet de ce pass. **Prédiction du 2026-10-07, depuis faux** : « la réduction viendra de la sortie de §4 (2,7 ko de faits datés) ». Mesure après le pass §4 : 14 lignes ajoutées, 33 supprimées, `AGENTS.md` **+293 octets nets** (50 413 → 50 706). Les faits datés sortent, mais la règle exécutoire qui les remplace doit énumérer ce qui est possible et ce qui ne l'est pas ; elle coûte presque ce qu'elle retire. Le vrai gain de §4 est la suppression d'un ordre inexécutable, pas l'injection de contexte. La réduction attendue ne peut donc venir que de §11 (13,4 ko de plan produit) vers les docs natif.

## Resté à faire (passes suivantes)

- Puce « Budget » `AGENTS.md` l.30 : phrase inachevée + glossaire fautif (« Larges Languages Models » → *Large Language Models* / « grand modèle de langage ») ; sa vraie place est §2 Automatisation.
- Conflit §4 vs §2 : **traité le 2026-10-07** — voir [`./agents-section-4-dated-facts.md`](./agents-section-4-dated-facts.md). `AGENTS.md` §4 devient « Références techniques et chemins exécutables » avec l'état des chemins réellement lançables par un agent ; les faits datés du 20 août 2026 sortent vers `memory/`. La règle « créer ses propres images » (planquée dans un constat daté) monte en §3 « Éditeur et ressources ».
- Règle orpheline `AGENTS.md` l.245 sur le droit des vidéos : mal placée en §8 Organisation, fautes d’accord. Attention au doublon naissant : §3 « Éditeur et ressources » porte désormais « ne pas nettoyer la vidéo d’un autre créateur » ; ce qui reste à trancher en pass 3 est l’interdiction de **faire la leçon de droit**, pas la règle d’usage des médias.
- Découpage noyau + annexes : §4 fait, il reste §11 (13,4 ko de plan produit) vers `native/track-content-desktop/docs/`, puis le balayage terminologique ; les références externes à la numérotation (`desktop-hybrid-plan.md` §2/§11, « sept familles de tests ») devront suivre dans le même lot. Vérifié pour §4 : aucun fichier du dépôt ne référençait `AGENTS.md` §4 par numéro ou par titre (les `§4` de `project/TYPOLOGIE_CONTENU_VIDEO.md` sont internes à ce fichier), donc la section était restructurable sans rien casser.
- Statut de `/v1`, `/v2`, `/v3`, `/v4` jamais déclaré dans « Périmètre de l'application » : à vérifier dans le code avant d'écrire quoi que ce soit.
