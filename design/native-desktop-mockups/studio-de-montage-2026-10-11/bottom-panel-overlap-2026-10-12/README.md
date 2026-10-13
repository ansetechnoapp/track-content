# Correction du chevauchement du Studio

Le [mockup](studio-work-panel-no-overlap-1275x844.png) et sa [spécification](implementation-spec.md) décrivent l’état de revue visé quand le panneau partagé Accueil reste ouvert en bas. Le rendu montre le même projet actif sans rendu et les mêmes contrôles que les captures fournies. Il s’agit d’un mockup déterministe, pas d’une capture du build.

Les images fournies sont des éléments de diagnostic visuel. La demande d’identifier et corriger le défaut vient du message de l’utilisateur.

## Vérification après build

La [capture finale](post-build-captures/studio-home-panel-1280x820-final-r4/editing-studio-home-panel.png) a été produite avec le build `gui-diagnostics` à 1280 × 820, sur une fixture synthétique sans média ni rendu. Elle montre le dock Accueil sous l’ensemble du lecteur et de la timeline, ainsi que la section « Demande groupée » dans l’état vide. Le [manifeste](post-build-captures/studio-home-panel-1280x820-final-r4/snapshots.json) confirme que la fixture est restée inchangée et qu’aucune décision humaine ni plan agent n’a été créé.

Le harnais n’inclut pas les pixels du contrôle WebView2 enfant; ce diagnostic confirme donc la disposition egui et la visibilité des commandes, pas la lecture d’une vidéo. L’application utilisateur déjà ouverte n’a pas été redémarrée; elle doit être relancée pour charger ce build.
