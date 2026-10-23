# Spécification — commandes HyperFrames Studio

## Écran et état

- Écran natif `Screen::HyperframesStudio`, rendu par `Workspace::ui` dans `src/hyperframes_studio.rs` et appelé depuis `src/app.rs`.
- Viewport de la maquette : 1920 × 1027 px. État hors ligne sur `http://localhost:3002/` avec erreur de connexion reprise de la capture utilisateur.
- Le shell Windows, le sélecteur « Espace », le projet « Une minute pour commencer », les onglets, le badge, l’adresse, la carte d’état et le message d’erreur sont conservés.

## Comparaison pré-code

La capture fournie montre le titre HyperFrames Studio, le statut « HORS LIGNE », `http://localhost:3002/`, l’action « Réessayer », la carte « HyperFrames Studio est hors ligne », l’invite à démarrer le service et l’échec de connexion. Le code courant déclare ces mêmes éléments et états; l’action à droite s’appelle « Réessayer » hors connexion et « Actualiser » lorsque le service répond. Le build source de la capture n’est pas identifié et aucune fenêtre Desktop active n’a été disponible, donc cette vérification est une comparaison statique à la capture utilisateur, pas une validation live du binaire.

La maquette reprend les éléments de la capture puis ajoute seulement les contrôles demandés. Les deux flèches sont visuellement désactivées hors ligne; « ↻ » et « Démarrer » sont actifs. La couleur verte du démarrage suit l’accent du shell natif. Le pictogramme et l’erreur représentent l’état fourni par la capture, pas une donnée de projet synthétique.

## Commandes

| Contrôle | État | Action prévue |
|---|---|---|
| `<-` | Désactivé si la WebView n’a pas d’entrée précédente ou n’est pas connectée | `WebView::can_go_back` puis `go_back` |
| `->` | Désactivé si la WebView n’a pas d’entrée suivante ou n’est pas connectée | `WebView::can_go_forward` puis `go_forward` |
| `↻` | Désactivé pendant une vérification ou un démarrage | Hors ligne : relancer la vérification HTTP; en ligne : vérifier puis recharger la page |
| `Démarrer` | Activé lorsqu’un projet actif vérifié existe et que le Studio est hors ligne | Si `production/hyperframes` manque, appeler le CLI embarqué `hyperframes init production/hyperframes --non-interactive`; lancer ensuite `hyperframes preview --background --port 3002 --no-open` depuis cet espace |

Les commandes de système et l’initialisation tournent hors du thread egui. Le code résout le `projectId` actif dans le registre canonique, initialise un espace vide via le CLI officiel sans écraser un dossier existant, puis interroge localhost et ouvre la WebView2 à la route de projet. Si le service répond déjà, le bouton ne démarre pas un second serveur. Track Content ne termine pas le processus au masquage de l’écran ni à la fermeture de l’application.

## États à préserver

- `HORS LIGNE` : flèches grisées, rafraîchir et démarrer disponibles.
- `DÉMARRAGE…` : commandes désactivées pendant le worker; les erreurs de CLI restent visibles dans la carte.
- `VÉRIFICATION…` : rafraîchir/démarrer désactivés pendant la sonde.
- `CONNECTÉ` : rafraîchir disponible; les flèches suivent l’historique réel de la WebView; démarrer désactivé.
- Échec d’initialisation/démarrage : rester hors ligne, afficher l’erreur et permettre une nouvelle tentative sans supprimer les fichiers partiels.

## Revue de l’image et limites

La maquette PNG finale a été inspectée après rendu depuis le SVG. Les titres, valeurs, commandes et états correspondent à la capture et au code, à l’exception des trois boutons de navigation/rafraîchissement et du bouton « Démarrer » explicitement ajoutés. La première capture native post-build, [1280 × 820 avant correction des flèches](references/post-build-before-ascii-fix-1280x820.png), montre l’état hors ligne avec le dock partagé visible et confirme le défaut des glyphes Unicode. Le code et la maquette ont été corrigés vers `<-` et `->`.

Le build final a compilé le code puis échoué en remplaçant `target/debug/track-content-desktop.exe`, encore chargé par une autre fenêtre Desktop. Le bundle d’update officiel attendait derrière une compilation CEF utilisant le scheduler partagé; cette fenêtre n’a pas été interrompue. La capture live post-correction reste donc indisponible. La maquette déterministe n’est pas une preuve de rendu natif; l’interaction WebView2 n’a pas été observée.
