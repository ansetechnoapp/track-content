# Lots d’images dans le chat Agent Flow

Retour d’usage fourni par l’utilisateur le 26 octobre 2026 : un prompt clair et structuré permet de demander jusqu’à **24 images dans une seule demande au chat Agent**. L’aide officielle confirme les demandes de variations multiples et donne un exemple de 20; le plafond exact de 24 n’a pas encore été éprouvé par ce dépôt. Le contrôle final porte sur les fichiers réellement obtenus.

Préparer un manifeste JSON avec `schema_version:1`, `job_id`, `desktop_project_id` exact (ou `qualification`), `flow_project_url`, `aspect_ratio`, `global_direction`, `reference_instructions` facultatif et `images:[{id,prompt}]`. Chaque image possède une instruction complète; ne pas laisser de ligne de remplissage ou d’ellipse. Le nombre d’entrées est le nombre demandé, entre 1 et 24; les identifiants sont uniques ou calculés `IMG-01` à `IMG-24`.

```powershell
node native/track-content-desktop/agent-control.mjs flow-batch-plan <lot.json>
```

Cette commande prépare un prompt Agent numéroté et ses identifiants attendus, sans ouvrir Flow ni soumettre de génération. Elle impose des fichiers séparés et précise que les identifiants ne doivent pas être dessinés dans les images. Relire le plan puis le saisir dans **Agent**, avec les références réellement attachées et la confirmation de génération activée.

Pour une séquence, placer l’identité des personnages, vêtements, accessoires, décor, palette et style dans `global_direction`; varier explicitement pose, cadrage et action dans chaque image. Pour des variantes, nommer la seule dimension qui change et les invariants conservés. Indiquer le rôle de chaque référence. Éviter une demande vague de « 24 belles images ».

Après exécution, relever le nombre de médias et rapprocher chaque sortie d’un identifiant. Distinguer fichiers séparés et collage, variantes d’une même image et scènes différentes, résultats terminés et tâches en cours. Reprendre uniquement les identifiants manquants après examen de la galerie. Le réglage x1–x4 du mode standard n’est pas le compteur global d’une demande Agent : vérifier son plan pour éviter de multiplier les sorties.

La génération d’image standard observée annonce 0 crédit. Un solde de crédits vidéo nul ne suffit donc pas à bloquer ce parcours d’image. Relire le coût et les limites réels du mode demandé, notamment les quotas de requêtes Agent, sans acheter de crédits.
