# Boucle de création et de relance Chromium — 25 octobre 2026

## Incident et preuves initiales

L’utilisateur signale de nombreuses fenêtres Chromium à l’ouverture ou à l’utilisation du navigateur et demande une reproduction bornée, une explication et une correction. Le travail sur le suivi de production piloté par l’agent est mis en attente pendant cette réparation.

La fenêtre de vérification lancée dans cette conversation (Desktop PID 37372, bundle `6f7501ca0c3fa7983458b2d417c6d28f5a19344c6b38d4a2db15af1f15679b54`) a été fermée normalement par `CloseMainWindow`, après vérification de son chemin exact. Le contrôle suivant ne trouvait plus de processus Desktop/CEF de Track Content. Les navigateurs et WebViews des autres logiciels n’ont pas été arrêtés.

Le profil `hyperframes-studio-cef-profile` possède 609 dossiers de tentative. Le dernier journal contient 180 avertissements `Creating a chrome browser without a client` dans un même runtime. Les dernières tentatives sont espacées d’environ quatre à six secondes. Ces nombres ne désignent pas des fenêtres simultanées; ils établissent des relances successives et des créations internes répétées. Les extraits originaux et le relevé horodaté sont conservés dans [les preuves](../../work/chromium-window-loop-20261025/profile-evidence/observations.json).

## Causes dans le code

- `start_for_surface` utilise `hide_chrome=true` pour Outils web et HyperFrames Studio. Le runtime omettait alors le client CEF par défaut et le garde-fenêtre Win32. Les fenêtres créées par un chemin interne Chromium, distinct de la création explicite, pouvaient échapper aux callbacks d’attribution et au masquage avant affichage.
- Après la fin d’un processus CEF local, `poll_exit` appelait `finish_close` sans conserver la distinction entre fermeture voulue et sortie inattendue. HyperFrames restait connecté à son serveur et voyait une vue absente; son cycle de préparation en ouvrait une nouvelle. La répétition ne dépendait pas d’un nouveau clic.
- La fermeture d’un démarrage annulé et la reprise explicite d’Outils web demandent des chemins distincts de cette relance automatique. La revue de code a fait ajouter leur traitement et un test d’annulation.

Source CEF correspondant au runtime inspecté : [ChromeBrowserDelegate du commit 14c5a08](https://github.com/chromiumembedded/cef/blob/14c5a08/libcef/browser/chrome/chrome_browser_delegate.cc). Le message « without a client » concerne l’absence de client CEF; il ne prouve pas à lui seul la visibilité d’une fenêtre native.

## Corrections

Le client par défaut et le garde pré-affichage s’appliquent désormais aussi aux surfaces sans barre Chromium. Les navigateurs non demandés sont refusés par leurs callbacks. Une rafale de plus de huit créations non sollicitées en cinq secondes arrête ce runtime avec une erreur explicite.

Le shell conserve un verrou d’échec après une sortie inattendue ou un démarrage échoué. Le cycle de préparation ne peut pas le libérer. Une fermeture explicite pour changer de contexte, ou les commandes existantes de reprise, permettent une nouvelle tentative. Les fermetures demandées attendent le signal de fin du processus; le contexte suivant ne démarre pas sur un processus encore en fermeture.

Le correctif conserve les profils, les onglets enregistrés et les cookies. Il ne supprime pas Chromium ni les fonctions du navigateur.

## Validation

- Runtime reconstruit; ses 17 tests unitaires passent, dont le coupe-circuit borné et l’expiration de son historique.
- Desktop : les quatre tests ciblés du cycle local passent, dont 100 polls après une sortie inattendue, la fermeture demandée et l’annulation au démarrage. Compilation diagnostique réussie : bundle `3754313c699c33c733578607c01641d1066c0fb8e3b2586c4a9e590d606e32d5`, exécutable SHA-256 `90c3c239dd8c13567c3e245d94e31bc839852e1926228fe87a03864333dc28cd`.
- Une relecture indépendante a relevé puis vérifié les corrections d’annulation et de reprise explicite; elle n’a pas lancé les tests.

Comparaison finale dans la vraie fenêtre Windows, avec un profil synthétique distinct et le même projet canonique existant `00000009` :

| Observation | Ancien bundle `6f7501ca…` | Correctif `3754313c…` |
|---|---:|---:|
| Nouvelle tentative HyperFrames après panne | 1 | 0 |
| Nouvelle fenêtre Chromium autonome | 1 | 0 |
| Observations WinEvent de cette fenêtre | 94 | 0 |
| Avertissement « without a client » | 1 | 0 |
| Processus nécessitant un nettoyage forcé après fermeture Desktop | 8 | 0 |

L’ancien bundle a bien reproduit une relance et une ouverture autonome. L’essai a été volontairement borné; il ne prétend pas avoir reproduit des milliers de fenêtres. Son [rapport baseline v9](../../work/chromium-window-loop-20261025/baseline-v9/report.json) enregistre les cinq défauts attendus. Le Desktop est sorti avec le code 0 mais huit descendants du fixture restaient présents et ont été arrêtés après vérification de leurs identités.

Le correctif passe **18/18 contrôles** dans le [rapport fixed v4](../../work/chromium-window-loop-20261025/fixed-v4/report.json). La page HyperFrames réelle a été identifiée par son target CDP et son helper. Le trajet Navigateur → HyperFrames → Accueil conserve le processus, puis un arrêt contrôlé de chacun des deux helpers locaux confirme l’absence de nouvelle tentative pendant quinze secondes. La fermeture normale sort avec le code 0, les descendants disparaissent et aucun arrêt forcé n’est nécessaire. Sur 423 observations Chrome appartenant au fixture, aucun HWND autonome ni erreur de callback n’est relevé. Les 29 processus descendants au maximum comprennent les helpers, renderers et processus de contrôle; ce ne sont pas 29 fenêtres.

Le harnais conserve les racines CapCut réelles en lecture, initialise une SQLite vide dans son propre dossier pour empêcher l’import du profil utilisateur et exécute l’audit normal du registre. Il ne modifie ni les sources du projet ni les profils Chromium usuels. Les événements globaux des autres logiciels sont exclus de la qualification par les identités du fixture et leur ascendance. Le workflow de sauvegarde authentifié d’Outils web reste distinct : le test provoque aussi la panne de son helper avant de fermer, sans fabriquer d’acquittement de sauvegarde.

Les essais préliminaires ont exposé des défauts du harnais : noms d’état des surfaces, comparaison de chemins Win32 étendus, précision microseconde de CIM, masquage d’une erreur initiale par le nettoyage et verrouillage transitoire des fichiers de commande. Le probe réessaie maintenant les accès verrouillés et ne rejoue pas une commande dont le résultat existe. Aucun essai préliminaire échoué n’est compté comme une validation réussie.

## Activation et limites

Le raccourci du menu Démarrer référence le bundle testé `3754313c…`, après contrôle de son SHA-256. La tentative combinée de reconstruction/activation a refusé de réécrire un `debug.log` différent dans le bundle immuable; aucun fichier du runtime testé n’a été remplacé. L’activation a ensuite utilisé le script existant `Activate-DesktopShortcut.ps1` sur ce binaire déjà publié et vérifié. Le runtime embarqué et le runtime reconstruit ont la même DLL SHA-256 `65fc249312e44a5e5ccba41fdb8f40b73bf89ede5390f4318d4e8446985508b5`.

Les fenêtres de test sont fermées. Le prochain lancement par le raccourci utilise le correctif. Les sessions de connexion réelles, la sauvegarde web authentifiée et les profils usuels n’ont pas été utilisés pour l’injection de panne. Le travail de simplification de « Nouvelle production » reste séparé de cette réparation prioritaire.
