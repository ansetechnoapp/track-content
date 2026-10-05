# Projets natifs : profil partagé et création canonique

## Causes confirmées

La capture utilisateur montre zéro projet tandis que les audits depuis Codex en comptent sept. `fs.realpathSync.native` confirme que l’ancien `%LOCALAPPDATA%/TrackContent/Desktop/track-content.db` est redirigé vers `Packages/OpenAI.Codex_2p2nqsd0c76g0/LocalCache/Local/...` depuis Codex. Le logiciel lancé normalement consulte un autre profil. Le diagnostic précédent sur le seul rafraîchissement du cache et la promesse d’affichage étaient donc insuffisants.

La création Studio était aussi refusée inconditionnellement en attendant un coordinateur non livré. Les routes web de registre tentaient `child_process.execFile` dans le worker Cloudflare, qui retourne « method is not implemented ». L’atelier natif ne lançait pas ses dépendances de projet.

## Résolution

- Rust et Node partagent `%USERPROFILE%/.track-content/TrackContent/Desktop`, hors redirection AppX. Un profil explicite doit être absolu et finir par `TrackContent/Desktop`. Le backup SQLite initial est publié atomiquement; l’ancienne base est conservée. Les adaptateurs natifs utilisent le même résolveur et transmettent le profil aux enfants.
- L’écran et les lectures CLI parcourent directement `project/`. Les observations du cache sont reprises seulement pour une identité exacte. Une panne laisse la liste lisible avec `synchronization.verified=false` et des liens « non vérifiés ».
- `projects preview-create <titre>`, `projects create <titre> --confirm`, le formulaire natif et `/tools` utilisent `project-dossier-manager.mjs`. Le journal est conservé, les paires existantes sont reprises et Desktop est vérifié avant succès.
- Le catalogue `agent capabilities dossiers`, l’aide CLI et les réponses aux anciennes commandes indiquent désormais cette voie disponible. L’ancienne description « création suspendue » a été retirée pour éviter qu’un agent ignore le coordinateur livré.
- La création D1 exige un reçu signé lié au journal `capcut-ready`, à l’identité exacte et à une expiration. Le service Node des dossiers (8790) vérifie le reçu et lance Bun; les routes worker utilisent HTTP. Une création directe sans reçu reste refusée.
- Les services sont attachés ou lancés par le superviseur existant; les processus inconnus restent intacts. Le démarrage est sérialisé et journalisé. Les délais CLI couvrent démarrage et audits. Le watcher Vite ignore désormais sorties Cargo, runtimes, modèles, productions et venv InaSpeech (37 427 entrées observées); aucun gain chiffré n’est encore confirmé.
- `00000003` porte maintenant le titre CapCut exact « Maison dans la forêt ». L’outil enregistré `project.capcut-title-reconcile` sauvegarde et corrige deux JSON de métadonnées. Les timelines déjà nommées correctement restent inchangées. `Info.md` et l’index généré sont actualisés.

## Vérifications

- Depuis Codex, chemin partagé et chemin physique sont identiques : 7 identités, 6 actives, 1 archivée.
- Les audits du registre et des dossiers réussissent sans écart. L’archive `00000004` conserve son brouillon absent et l’exception documentée.
- Compilation Rust sous scheduler et contrôle TypeScript effectués; avertissements Rust sur anciens parcours non utilisés.
- Capture framebuffer depuis un profil de diagnostic vide : 6 actifs et 1 archivé avant disponibilité des services; `work/desktop-project-validation/projects-native.png`.
- Prévisualisation d’un titre neuf : prochain dossier `00000008`, aucune création. Rejeu du titre existant par gestionnaire et API web : `already-complete`, 7 projets et aucun brouillon supplémentaire.
- Contrat HTTP de reçu testé avec un journal synthétique temporaire : reçu valide accepté, titre différent et reçu expiré refusés; fixture retirée.
- Démarrage autonome exercé après arrêt de la seule chaîne lancée durant cette intervention. Le premier démarrage froid a dépassé l’ancien délai CLI; la liste canonique est restée accessible et marquée non vérifiée.
- Le raccourci du menu Démarrer pointait vers le binaire installé du 2 octobre. Son écriture depuis Codex était elle aussi redirigée en AppX. Le helper fermé `Use-SourceDesktopShortcut.ps1`, lancé par le service Windows WMI sans élévation, a confirmé son contexte non empaqueté et la cible source corrigée; le doublon AppX a ensuite été retiré après contrôle. Sauvegardes et preuve SHA-256 sont dans `work/desktop-project-validation/start-menu-physical-*.json`. Le raccourci Windows réel et le binaire source sont maintenant concordants; la fenêtre corrigée a été ouverte.
- Vérification finale hors AppX : le même binaire, lancé par Windows en contexte non empaqueté, retourne les dossiers `00000001` à `00000007`, `total=7`, `active=6`, `archived=1`, `synchronization.verified=true` et le même profil partagé. Preuve : `work/desktop-project-validation/projects-unpackaged-verified.json`. L’audit final du registre est synchronisé; le typecheck et les contrôles de diff réussissent.

## Prévention et limites

Vérifier le chemin physique de la base utilisée par le binaire utilisateur. Un audit CLI dans un profil ne prouve pas l’affichage dans un autre. Respecter le journal, le reçu et les verrous du gestionnaire.

La projection n’importe pas les révisions et historiques métier dans SQLite. Les commandes qui les exigent gardent `native_business_available=false`; l’import métier demeure explicite. Archivage et changement de liaison gardent leurs contrôles séparés. Aucune huitième production n’a été créée pour tester : les contrôles portent sur prévisualisation, autorisation et reprise idempotente, ainsi que l’affichage réel des projets existants.
