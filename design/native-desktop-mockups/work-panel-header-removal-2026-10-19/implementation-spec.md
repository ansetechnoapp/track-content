# Spécification visuelle — retrait de l’en-tête local — 19 octobre 2026

## Écran et preuve de départ

- Écran : **Studio de montage**, panneau partagé ancré à droite.
- État live observé : onglet **Terminal** actif; panneaux **Navigateur** et **Terminal** ouverts; deux sessions Terminal visibles, dont une active.
- Fenêtre : 1920 × 1028 pixels, 1 pixel par point.
- Capture : snapshot natif du 19 octobre 2026, scope framebuffer egui, SHA-256 `21ceedbc9cdbde4a3dc941068d191b2e9acda1420c233b5a50781f72a8091d9d`.
- Limite : l’identité de build du processus live n’est pas exposée. La capture montre le rendu à l’instant observé, sans prouver qu’il s’agit du binaire correspondant exactement au code source consulté.

## Comparaison avec le code et la capture

Le dock droit affiche une rangée locale avec les vues **Navigateur** et **Terminal**, un « + », l’agrandissement et la croix de masquage. `app/work_panel_ui.rs::work_panel_contents` ajoute aussi une petite croix sur chaque onglet. Le panneau Terminal a plus bas sa propre barre avec **Effacer** et **Démarrer/Arrêter**; sa colonne **SESSIONS** possède un autre « + » pour créer une session PowerShell et des croix séparées pour fermer chaque session.

La barre principale contient déjà un « + » global et les commandes de position du dock. Le menu global présente les six vues standard dans cet ordre : **Agents**, **Navigateur intégré**, **Terminal**, **Journal**, **Ports**, **Sortie**, puis **Nouveau terminal** et **Ouvrir une image ou une vidéo…**. Il permet de sélectionner une vue ouverte ou d’en ouvrir une, mais pas de la fermer individuellement.

Avant cette modification, `app/shell_ui.rs::work_panel_focus_button` fournissait **Agrandir/restaurer** dans la rangée locale; `terminal.rs::Session::show_contents` dessinait les commandes de la barre Terminal. La croix locale masquait le panneau tout en conservant les vues ouvertes. L’implémentation retire cette rangée et dessine maintenant le bouton de focus dans `Session::show_contents`.

## Proposition visuelle corrigée

1. Retirer toute la rangée supérieure locale du dock : onglets **Navigateur / Terminal**, petit « + », icône **Agrandir/restaurer** et croix **×**.
2. Ne pas déplacer la croix de masquage vers la barre principale : elle disparaît. La barre principale et ses commandes de position restent telles quelles.
3. Déplacer **Agrandir/restaurer [ ]** dans la barre du Terminal, immédiatement à côté de **Démarrer/Arrêter**. Dans la maquette, l’ordre de gauche à droite est **Effacer**, **Agrandir/restaurer**, **Démarrer/Arrêter**.
4. Garder le « + » global de la barre principale comme entrée pour choisir les vues et ouvrir un terminal ou un média. Garder le « + » de la colonne **SESSIONS**, qui crée une session Terminal.
5. Garder le dock à droite et commencer son contenu directement sous la barre principale. Les sessions et le contenu Terminal restent visibles; seul le chemin courant du terminal est masqué dans l’image.
6. Conserver les commandes de position **panneau droit / panneau inférieur**, le sélecteur **Studio de montage**, le navigateur global et le contexte actif à leurs positions actuelles.

## Correspondance des contrôles

| Contrôle visuel | Source ou comportement actuel |
|---|---|
| « + » global | `app/shell_ui.rs::top_toolbar`; ouvre ou sélectionne une vue avec `choose_right_panel_tab` |
| **Agrandir/restaurer [ ]** | Dessiné dans `terminal.rs::Session::show_contents`, à côté de Démarrer/Arrêter; son clic déclenche `toggle_right_panel_focus` |
| **Effacer** | commande existante dans `terminal.rs::Session::show_contents` |
| **Démarrer/Arrêter** | commande existante selon l’état de la session dans `terminal.rs::Session::show_contents` |
| « + » de **SESSIONS** | crée une session terminal indépendante; reste dans la colonne des sessions |
| Croix **×** de masquage du dock | supprimée à la demande; aucun nouveau bouton de masquage n’est montré |
| Petites croix des vues | disparaissent avec la rangée locale; le menu global n’a pas d’action de fermeture |
| Droite / inférieur | commandes de position dans `top_toolbar`; restent en place |
| **Nouveau terminal** | entrée conservée dans le menu du « + » global |
| **Ouvrir une image ou une vidéo…** | entrée conservée dans le menu du « + » global |

## Conséquence fonctionnelle à retenir

La suppression de la rangée enlève aussi la fermeture individuelle des vues, représentée par les petites croix sur **Navigateur** et **Terminal**. Le menu global actuel sait sélectionner ou ouvrir ces vues, pas les fermer. La fermeture des sessions PowerShell reste, elle, distincte et visible dans la colonne **SESSIONS**. Il faudra déterminer si la fermeture individuelle des vues reste nécessaire.

L’icône d’agrandissement déplacée n’est visible dans la proposition que lorsque **Terminal** est la vue active, puisque sa nouvelle position est dans la barre Terminal.

## Critères de revue visuelle

- La rangée **Navigateur / Terminal / + / [ ] / ×** n’apparaît plus au-dessus du contenu du dock.
- La barre principale ne reçoit aucune nouvelle icône; ses contrôles existants restent à la même position.
- **Agrandir/restaurer [ ]** apparaît dans la barre Terminal près de **Démarrer/Arrêter**.
- La croix de masquage locale a disparu; le contenu du dock commence juste sous la barre principale.
- Le menu global « + » conserve les six vues standard et les deux actions de terminal et média existantes.
- Le « + » des sessions Terminal et leurs boutons de fermeture restent distincts et visibles.
- La zone Studio reste une silhouette neutre et le chemin local du terminal est masqué.

## Revue du rendu

La maquette part de la capture live anonymisée. Elle retire la rangée locale, remonte le contenu du dock de 47 pixels, déplace **Agrandir/restaurer** entre **Effacer** et **Démarrer/Arrêter**, et garde la barre principale intacte. Le second état montre le menu global « + » ouvert à sa position d’origine. La zone Studio est une silhouette neutre et le chemin courant du terminal est masqué. Le code reprend cette disposition; la capture reste une maquette pré-build.

### Revue après implémentation — 19 octobre 2026

![Capture native post-implémentation du Terminal dans le Studio](post-audit/editing-studio-terminal-final-1920x1028.png)

La capture native de diagnostic est en 1920 × 1028, sur **Studio de montage** avec Terminal actif et profil synthétique isolé. Le dock droit fait 500 points et emploie la variante compacte : le contenu du Terminal est correct mais la liste latérale des sessions affichée dans la maquette large n’apparaît pas. Le capture confirme que la rangée des vues n’est plus en haut, que le « + » global reste présent et que **Agrandir/restaurer [ ]** se place entre **Effacer** et **Démarrer/Arrêter**.

Le « × » près de **Terminal 1** reste un contrôle de fermeture de session, distinct du « × » de masquage du panneau qui a été supprimé. Le « + Nouveau terminal » reste également disponible pour les sessions PowerShell.

`cargo check` standard et avec `gui-diagnostics`, `cargo build --features gui-diagnostics`, `rustfmt --check` et `git diff --check` réussissent. Le diagnostic natif Terminal/dock droit a traversé 240 mouvements de redimensionnement sans frame mal placée. Il valide la géométrie du dock; il ne vérifie pas les pixels du Terminal. La capture de diagnostic ne reproduit pas un projet utilisateur et la suite `cargo test` n’a pas été lancée.

Le PNG final s’est écrit et s’ouvre, mais le processus de snapshot a ensuite renvoyé le code 2 avec `Aucune capture framebuffer native reçue dans le délai.` Cette sortie anormale concerne le cycle de fermeture/délai du harnais; la capture reste exploitable pour la revue visuelle.

Le blocage de compilation `PlayerEvent` décrit dans le compte rendu pré-implémentation est périmé sur le checkout actuel : le contrôle passe sans correction de ce match dans cet audit. L’ancien blocage lié au profil du diagnostic a été corrigé en plaçant son profil neuf sous `work/`, comme l’exige son validateur.
