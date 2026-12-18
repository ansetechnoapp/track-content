# Post-mortem & évolution des Skills

1. Lire `active-planner receipts <project-id>` et repérer tout `autoCheck` ayant échoué au moins 1 fois.
2. Passer en revue les commentaires humains résolus et ouverts.
3. Classer chaque leçon durable :
   - Ponctuel (projet) → `active-planner project-skills upsert`
   - Récurrent (niche/chaîne) → `active-planner project-skills promote`
   - Amélioration outil Studio → `editing-studio skills edit`
   - Limite moteur → `benchmark gaps upsert` (*Capability Lab*)
