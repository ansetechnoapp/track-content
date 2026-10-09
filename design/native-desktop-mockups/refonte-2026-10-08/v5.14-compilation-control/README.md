# v5.14 — Console de contrôle Compilation rapide

Cette reprise remplace l’ancienne image Compilation v5, qui n’était pas fidèle au code courant. Elle montre deux états distincts : la garde sans projet, puis une liaison de diagnostic synthétique prête à inspecter mais sans rapport chargé.

Ces deux états ont maintenant une composition native dédiée dans `compilation_ui.rs` : garde de liaison en deux zones sans projet, puis ruban projet et espaces d’inspection/inventaire quand le brouillon est lié. Le [manifeste de comparaison post-build v5.25](../observations/build-current/module-compilation-current-v525-manifest.json) garde les captures avant/après. Le parcours avec rapport chargé reste à reprendre séparément.

![Compilation rapide avec liaison synthétique et rapport vide](native/compilation-active-linked-empty-report.png)

![Compilation rapide sans projet actif](native/compilation-needs-project.png)

Les maquettes et captures de départ sont distinctes du nouveau rendu; sources, gardes, libellés et écarts sont documentés dans les [notes code–capture–maquette](implementation-notes.md), le [manifeste v5.14](../observations/build-current/module-compilation-current-v514-manifest.json) et le [manifeste post-implémentation v5.25](../observations/build-current/module-compilation-current-v525-manifest.json).

`gui-fixture` / `GUI-FIXTURE-DRAFT` est une fixture synthétique sans média. Aucun inventaire, précontrôle, ajout au brouillon, plan, run ou résultat n’a été créé. Les captures v5.25 vérifient le rendu des gardes projectless et du rapport vide, pas l’inspection ni le montage après réception d’un rapport. `cargo check` et le build `gui-diagnostics` passent; aucun test automatisé ni action de production n’a été lancé. Les pages métier React `/tools` restent exclues.
