# v5.9 — Animation des captures CapCut

Cette reprise couvre deux états du module natif : le garde-fou sans projet et le studio avec un projet diagnostique lié, mais sans média ni résultat. Les captures du build actuel, leurs empreintes et leurs limites figurent dans le [manifeste v5.9](../observations/build-current/module-frame-animation-current-v59-manifest.json). La correspondance code–capture–maquette est dans [implementation-notes.md](implementation-notes.md).

![Animation des captures — studio actif, données synthétiques sans média](native/frame-animation-active.png)

![Animation des captures — contexte projet requis](native/frame-animation-needs-project.png)

Le studio remplace la longue pile de formulaires par trois espaces : source et cadence, templates et réglages, destination et contrôle. Les cinq commandes natives occupent une bande de workflow dédiée. Les deux images restent des propositions : aucun code Rust de l’interface n’a été modifié.
