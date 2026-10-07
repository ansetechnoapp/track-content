# Indexation thématique des consignes du dépôt

Date : 2026-10-07.

## Faits observés

- Le `AGENTS.md` racine réunissait treize sections numérotées sur la conduite, l’automatisation, la production vidéo, les projets, la mémoire, l’application web, le logiciel de bureau et la migration Remotion. Sa taille était de 50 709 octets.
- `memory/` contenait des comptes rendus datés, mais aucun espace dédié au classement des consignes permanentes.
- Plusieurs guides pointaient vers des numéros de section de `AGENTS.md`; ces renvois deviennent ambigus dès que le fichier sert d’index.

## Cause confirmée

Des règles transversales de sujets différents étaient injectées ensemble dans chaque tâche par le fichier de racine. La mémoire n’avait pas de structure thématique permettant de charger seulement la consigne utile, et les renvois par numéro liaient les documents à l’ordre des rubriques.

## Résolution appliquée

- Création de `memory/agents/` avec `INDEX.md` et huit pages de référence : conduite, budget et automatisation, vidéo/CapCut, identité des projets, mémoire et notes, application web, logiciel de bureau, Remotion/HyperFrames.
- Remplacement du corps développé de `AGENTS.md` par un index vers ces pages et vers les autorités spécialisées du dépôt. Sa taille est maintenant de 1 741 octets.
- Mise à jour des renvois actifs de `project/AGENTS.md`, des guides vidéo/scripts, de l’index du dépôt et des documents natifs concernés. Les références conservées dans les comptes rendus datés décrivent leur état historique.
- Mise à jour de `memory/index.md` pour distinguer l’index des règles permanentes des comptes rendus opérationnels.

## Prévention à conserver

Une règle transversale a un seul fichier propriétaire dans `memory/agents/`; `AGENTS.md` et les autres guides servent de pointeurs. Les procédures de `project/`, les contrats de scripts et les documents du logiciel natif restent dans leurs autorités spécialisées. Lors d’un changement, modifier le propriétaire puis actualiser ses renvois.

## Validation réalisée

- Les sections sources 0 à 12 ont toutes été réparties dans les huit pages thématiques.
- L’index racine et `memory/agents/INDEX.md` pointent vers les fichiers créés.
- Les références actives vers les numéros des anciennes sections ont été recherchées et redirigées; les mentions historiques restent dans les rapports datés.
- Aucun test applicatif n’a été lancé : cette intervention ne modifie que l’organisation documentaire.
