# v5.10 — Convertir les légendes CapCut

Cette reprise audite la garde sans projet puis l’état actif avec une fixture liée, sans rapport ni opération. Les captures correspondantes sont accompagnées de leurs empreintes dans le [manifeste de diagnostic](../observations/build-current/module-reuse-current-v510-manifest.json). Le détail de la revue code–capture–maquette est dans [implementation-notes.md](implementation-notes.md).

![Console de conversion — contexte actif synthétique sans opération](native/caption-conversion-active.png)

![Garde de conversion sans projet](native/caption-conversion-needs-project.png)

La proposition transforme les deux commandes en parcours explicite : précontrôle en lecture seule, conversion avec confirmation Desktop, puis rapport consultable. Aucun texte de légende, nombre de segments, résultat ou état CapCut n’est simulé. Aucun code Rust ou React n’a été modifié.
