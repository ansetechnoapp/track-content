# Accueil et onglets multiples du panneau commun — 11 octobre 2026

> Mise à jour du 14 octobre 2026 : la décision utilisateur la plus récente remplace **Accueil seul au démarrage** par **Navigateur** comme onglet initial. Les états et captures ci-dessous restent l’historique du comportement antérieur; voir [la mise à jour actuelle](../work-panel-browser-default-2026-10-14/README.md).

## Maquette avant code

- [Démarrage : seul Accueil est ouvert](proposed-startup-home.png)
- [Après ouverture explicite de Navigateur](proposed-browser-open.png)
- [Capture utilisateur de référence](baseline-user.png)
- [Accueil du build avant cette modification, profil sans projet](baseline-home-build.png)
- [Ancienne exploration, conservée comme archive](proposed-open-tabs.png)

La première exploration ouvrait Terminal, Journal, Ports et Sortie au démarrage. Elle est remplacée par les deux états corrigés ci-dessus. La capture Navigateur est une maquette composée depuis la capture utilisateur; la flèche rouge en a été retirée. Les maquettes montrent la disposition, pas le comportement réel du build.

## Comportement implémenté

- Au premier lancement, **Accueil** est le seul onglet du panneau. Afficher, masquer, déplacer ou agrandir le panneau ne crée pas d’autres onglets.
- **Navigateur** est le raccourci placé juste après Accueil et reste le premier choix de la liste, même si les compteurs d’utilisation augmentent. Il reste fermé tant que l’utilisateur ne le choisit pas.
- `+` ouvre **Navigateur**, **Terminal**, **Journal**, **Ports** et **Sortie**, puis les vues conditionnelles Aperçu vidéo et Média lorsqu’elles sont disponibles. Une vue ouverte est focalisée plutôt que dupliquée.
- La barre affiche uniquement les vues ouvertes. Une seule vue est active; les autres restent dans la barre et conservent leur activité jusqu’au `×`. Accueil reste épinglé. À largeur réduite, la liste défile horizontalement tandis que `+`, agrandir et masquer restent accessibles.
- Ouvrir la vue **Terminal** ne lance pas PowerShell. **Nouveau terminal** est l’action explicite qui crée une session. Fermer l’onglet Terminal ne ferme pas les sessions déjà lancées.
- Le Navigateur reste chargé mais masqué quand une autre vue du panneau est sélectionnée. Les sessions Terminal, les vues utilitaires et la lecture vidéo continuent d’être mises à jour en arrière-plan jusqu’à leur fermeture ou leur arrêt explicite.
- **Accueil** donne accès aux vues, à **Opérations et résultats**, à l’activité existante et au résumé réel du projet, des scripts actifs et des éléments à reprendre. Les états vides restent honnêtes; les compteurs d’utilisation sont locaux, enregistrés dans les préférences existantes et incrémentés uniquement lors d’un choix explicite. L’ordre initial après Navigateur est Journal, Sortie, Ports, Terminal.

Les vues en arrière-plan du panneau partagent l’hôte WebView existant avec les espaces Sites et Outils web. Une transition vers ces espaces peut suspendre la WebView et la reconstruire à l’adresse conservée. La sélection d’un autre onglet du panneau, le masquage du panneau et le déplacement entre docks gardent la vue Navigateur ouverte.

## Captures du build vérifiées

Les captures sont des snapshots natifs `gui-diagnostics`, thème sombre, profil temporaire sans projet actif ni média. Aucun contenu d’activité n’a été inventé. Les états « plusieurs onglets » simulent l’ouverture explicite de Navigateur, Journal, Ports, Sortie et Terminal.

| État | Bas · 980 × 680 | Droite · 980 × 680 | Bas · 1280 × 820 | Droite · 1280 × 820 |
|---|---|---|---|---|
| Accueil seul | [PNG](post-build-captures-final/work-panel-home-bottom-980x680/work-panel-home-bottom.png) · [manifeste](post-build-captures-final/work-panel-home-bottom-980x680/snapshots.json) | [PNG](post-build-captures-final/work-panel-home-right-980x680/work-panel-home-right.png) · [manifeste](post-build-captures-final/work-panel-home-right-980x680/snapshots.json) | [PNG](post-build-captures-final/work-panel-home-bottom-1280x820/work-panel-home-bottom.png) · [manifeste](post-build-captures-final/work-panel-home-bottom-1280x820/snapshots.json) | [PNG](post-build-captures-final/work-panel-home-right-1280x820/work-panel-home-right.png) · [manifeste](post-build-captures-final/work-panel-home-right-1280x820/snapshots.json) |
| Vues ouvertes, Navigateur actif | [PNG](post-build-captures-final/work-panel-tabs-bottom-980x680/work-panel-tabs-bottom.png) · [manifeste](post-build-captures-final/work-panel-tabs-bottom-980x680/snapshots.json) | [PNG](post-build-captures-final/work-panel-tabs-right-980x680/work-panel-tabs-right.png) · [manifeste](post-build-captures-final/work-panel-tabs-right-980x680/snapshots.json) | [PNG](post-build-captures-final/work-panel-tabs-bottom-1280x820/work-panel-tabs-bottom.png) · [manifeste](post-build-captures-final/work-panel-tabs-bottom-1280x820/snapshots.json) | [PNG](post-build-captures-final/work-panel-tabs-right-1280x820/work-panel-tabs-right.png) · [manifeste](post-build-captures-final/work-panel-tabs-right-1280x820/snapshots.json) |

Les captures à 980 points confirment que la liste se réduit et défile sans déplacer `+`, agrandir ou masquer. Les captures à 1280 points montrent davantage d’onglets à la fois. Le panneau conserve la même barre en bas et à droite. Le harnais neutralise les clics; l’ouverture du menu en direct et le démarrage d’un shell ne sont pas revendiqués comme essais manuels.

Deux captures supplémentaires utilisent le panneau droit à sa largeur minimale de **330 points** : [Accueil et ses cartes sur une seule colonne](post-build-captures-final/work-panel-home-compact-right-980x680/work-panel-home-compact-right.png) et [Navigateur actif avec plusieurs onglets ouverts](post-build-captures-final/work-panel-tabs-compact-right-980x680/work-panel-tabs-compact-right.png). Elles vérifient que le corps défile et que les commandes fixes restent visibles.

Le premier essai de capture est conservé dans `post-build-captures/` à titre d’audit, mais ses scénarios « plusieurs onglets » n’avaient pas appliqué leur état fixture et montraient Accueil. **Utiliser uniquement les captures validées dans `post-build-captures-final/`.**

## Audit de code et de non-régression

- Tests de l’état du panneau : Accueil seul sans session active, options Terminal/Journal/Ports/Sortie présentes dans `+`, vues conditionnelles gardées selon leur disponibilité, plusieurs vues conservées en arrière-plan, fermeture avec retour à l’onglet précédent, maintien de l’état en masquant/réaffichant le panneau et classement après lecture des préférences.
- Test de disposition egui de 180 à 840 points : l’onglet actif reste distinct des commandes fixes; `+`, agrandir et fermer ne se chevauchent pas et restent dans le panneau. Il a détecté puis corrigé un débordement du contrôle d’agrandissement à largeur réduite.
- Les compteurs conservent les indices déjà utilisés dans les préférences; aucun schéma ni API publique n’a changé. Les vues internes ne sont pas ouvertes par la construction du panneau et aucun shell n’est lancé par Accueil.
- L’audit a aussi corrigé le contrat d’une capture de diagnostic : l’emplacement navigateur peut être absent, donc `None` est maintenant représenté par `null` au lieu d’être inséré comme une valeur JSON obligatoire. Le rendu de fermeture relit également l’onglet actif après le `×`, sans afficher un instant le contenu déjà fermé.
- Suite native complète avec `gui-diagnostics` : **309 réussis, 0 échec, 1 ignoré**. Build `gui-diagnostics` et `rustfmt --check` ciblé réussis. Le cas ignoré est le test D1 opt-in.
