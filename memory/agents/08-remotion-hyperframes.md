# Migration Remotion vers HyperFrames

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Migration progressive de Remotion vers HyperFrames

- L’objectif est de migrer progressivement les compositions et outils vidéo Remotion du dépôt vers HyperFrames, puis de retirer uniquement les éléments Remotion correspondant à une conversion réussie. Ne pas supprimer Remotion globalement tant qu’une composition, un runner ou un autre consommateur reste actif.
- Pour chaque composition Remotion `.tsx`, produire un composant/générateur HyperFrames `.ts` sans JSX. Séparer strictement les props et la logique de données, le template HTML, les styles Tailwind et l’animation CSS/GSAP. Les helpers de timing doivent être purs, déterministes et convertir les frames Remotion en secondes avant le rendu; toute composition GSAP doit rester seekable.
- Préserver le comportement visible, les médias, la cadence, les transitions et la durée du composant source. Rechercher une primitive HyperFrames adaptée avant de réécrire un effet visuel nommé; consigner les écarts dans des notes de traduction.
- Avant traduction, lire le workflow `remotion-to-hyperframes`, lancer son contrôle de source et arrêter la traduction si un blocage de déterminisme s’applique. Migrer les compositions indépendamment afin qu’un blocage ne retarde pas les autres.
- Une conversion n’est réussie qu’après contrôles HyperFrames réussis et comparaison du rendu HyperFrames au rendu Remotion de référence avec les mêmes dimensions, fps, médias et format d’image; inspecter une bande d’images quand la comparaison échoue. Respecter le scheduler partagé pour les rendus.
- Après réussite, retirer seulement la composition Remotion et ses références devenues inutiles (imports, enregistrement, runner ou entrée de registre propres à cette composition). Ne retirer une dépendance Remotion partagée que lorsque l’inventaire prouve qu’aucun autre consommateur ne l’utilise.
- Conserver un état de migration vérifiable dans `memory/index.md`; distinguer clairement les ports commencés, validés, bloqués et les éléments effectivement supprimés.
