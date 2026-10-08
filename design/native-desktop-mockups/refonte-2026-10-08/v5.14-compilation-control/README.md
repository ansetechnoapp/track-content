# v5.14 — Console de contrôle Compilation rapide

Cette reprise remplace l’ancienne image Compilation v5, qui n’était pas fidèle au code courant. Elle montre deux états distincts : la garde sans projet, puis une liaison de diagnostic synthétique prête à inspecter mais sans rapport chargé.

![Compilation rapide avec liaison synthétique et rapport vide](native/compilation-active-linked-empty-report.png)

![Compilation rapide sans projet actif](native/compilation-needs-project.png)

Les captures comparées viennent du même exécutable `gui-diagnostics` que les maquettes. Les sources, gardes, libellés et écarts corrigés sont documentés dans les [notes code–capture–maquette](implementation-notes.md) et les [empreintes](../observations/build-current/module-compilation-current-v514-manifest.json).

`gui-fixture` / `GUI-FIXTURE-DRAFT` est une fixture synthétique sans média. Aucun inventaire, précontrôle, ajout au brouillon, plan, run ou résultat n’a été créé. Le panneau de rapport vide est une proposition explicite, pas un résultat capturé. Les pages métier React `/tools` restent exclues.
