# HyperFrames et historique de migration

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Moteur de composition vidéo actif

- HyperFrames est le moteur de composition vidéo du dépôt. Ne pas réintroduire de dépendance, runner, bootstrap ou nouvelle composition Remotion.
- Les composants HyperFrames restent en TypeScript sans JSX. Séparer strictement props et logique de données, markup HTML, styles Tailwind/CSS et animation CSS/GSAP; les helpers de timing sont purs, déterministes et seekable.
- Préserver le comportement visible, les médias, la cadence, les transitions et la durée lors d’une évolution. Rechercher une primitive HyperFrames adaptée avant de réécrire un effet visuel nommé; consigner les écarts observés.
- Les anciennes sources Remotion ont été converties puis supprimées. Si une demande explicite porte un jour sur une source historique, appliquer le workflow `remotion-to-hyperframes`, vérifier le contrat HyperFrames et comparer les rendus de référence avant de retirer cette source.
- Les anciens MP4/MOV et manifestes de production conservent leur provenance réelle. Ne pas les renommer ni prétendre qu’ils ont été rendus par HyperFrames sans nouveau rendu vérifié.
- Conserver l’état vérifiable et les limites de parité dans `memory/index.md` et le compte rendu daté; respecter le scheduler partagé pour tout rendu.
