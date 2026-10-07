# Modularité du code — tous langages

Ces règles s’appliquent à tout code du dépôt : Rust, TypeScript/JavaScript, Python, SQL, CSS et tout autre langage déjà utilisé ou ajouté avec justification.

## Organiser les changements

- Placer chaque nouvelle responsabilité dans le module, composant, service ou fichier qui en est propriétaire; ne pas grossir par défaut un fichier central (`app.rs`, `main.rs`, une page ou un composant racine).
- Regrouper le code selon une responsabilité cohérente et des dépendances explicites. Séparer l’interface, le domaine, la persistance et les adaptateurs lorsqu’ils ont des cycles de changement ou des contrats différents.
- Garder les interfaces internes étroites : exposer seulement les fonctions et types nécessaires aux appelants, limiter les dépendances entre modules et éviter les cycles.
- Éviter à la fois les fichiers monolithiques et le découpage arbitraire en fichiers minuscules. La cohésion, la compréhension et la facilité de changement déterminent le découpage; aucun seuil universel de lignes ne s’applique.
- Ne pas créer de crate, paquet, service ou abstraction uniquement pour répartir les lignes. Respecter les conventions du langage et les frontières déjà documentées par les consignes spécialisées.

## Faire évoluer les zones déjà trop concentrées

- Avant une extraction, repérer les responsabilités, appelants, propriétaires d’état, contrats et invariants concernés. Extraire progressivement, en conservant le comportement et les contrats visibles.
- Ne pas ajouter de nouvelle fonctionnalité à un module manifestement surchargé sans examiner si elle appartient à un module existant plus ciblé ou à une nouvelle frontière cohérente.
- Quand le découpage reste incomplet, poursuivre depuis le plan de réforme concerné et mettre à jour son état, ses mesures et les tâches suivantes. Ne pas déclarer une zone « modularisée » après l’extraction d’un seul sous-ensemble si le reste demeure concentré.
- Utiliser les consignes spécialisées pour les choix propres à chaque pile : [application web](./06-application-web.md), [logiciel de bureau](./07-logiciel-de-bureau.md) et les autres thèmes du dépôt.
