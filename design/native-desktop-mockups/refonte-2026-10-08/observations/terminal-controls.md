# Commandes du panneau Terminal — 8 octobre 2026

## Écran et état

- **Écran :** panneau Terminal transversal de Track Content Desktop, limité au bandeau des commandes.
- **État :** onglet `Terminal 1` actif; session PowerShell en cours (`ConPTY actif`). Le corps du terminal est synthétique et sert seulement à donner le contexte visuel.
- **Référence :** capture fournie avec la demande du 8 octobre 2026 (480 × 740 px). Elle montre les actions `Effacer`, `Arrêter`, `Masquer` et les boutons de position `En bas` / `À droite`.
- **Maquette :** [`../native/terminal-controls.svg`](../native/terminal-controls.svg), viewport 480 × 740.

## Proposition à implémenter

1. Retirer `En bas` et `À droite` du bandeau du terminal. Le choix de position reste accessible dans Paramètres, sous `Position du terminal`.
2. Garder le titre et le statut PowerShell visibles.
3. Remplacer les boutons textuels par des boutons icônes, avec l’infobulle suivante au survol :

| Icône | État | Infobulle et action |
|---|---|---|
| Effacer | Toujours disponible | `Effacer le terminal` — vide l’affichage courant sans arrêter la session. |
| Démarrer | Session arrêtée, non en cours d’arrêt | `Démarrer ou redémarrer la session PowerShell` — lance explicitement la session. |
| Arrêter | Session active, non en cours d’arrêt | `Arrêter la session PowerShell` — arrête cette session. |
| Masquer | Panneau affiché | `Masquer le panneau sans arrêter la session` — masque le panneau sans terminer PowerShell. |

4. Ne pas afficher simultanément `Démarrer` et `Arrêter`. Pendant un arrêt en cours, ne montrer aucun des deux.
5. Garder les onglets de session, leur bouton `+`, leur fermeture et la barre de statut en place.

## Propriété du code et points de revue

- [`src/terminal.rs`](../../../../native/track-content-desktop/src/terminal.rs) possède le bandeau et les transitions d’état de session.
- [`src/shell_icons.rs`](../../../../native/track-content-desktop/src/shell_icons.rs) possède les pictogrammes partagés.
- Vérifier le rendu avec une capture du terminal natif dans le même état. La capture utilisateur est la preuve de l’ancien rendu; la maquette est une proposition, pas une preuve du rendu après changement.
