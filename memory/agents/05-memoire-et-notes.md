# Mémoire opérationnelle et notes

Consignes permanentes extraites de la racine et classées par thème. Voir [l’index des consignes](./INDEX.md) pour les frontières de responsabilité.

## Mémoire opérationnelle

### Organisation

- La mémoire opérationnelle datée se trouve dans `memory/YYYY-MM-DD/`; les consignes permanentes transversales issues de ce fichier sont classées dans `memory/agents/`.
- Le seul fichier autorisé directement à la racine de ce dossier est `memory/index.md`; les règles sont rangées dans le sous-dossier `memory/agents/`.
- `memory/index.md` est le point d’entrée des faits et comptes rendus opérationnels; `memory/agents/INDEX.md` est le point d’entrée des consignes permanentes classées par sujet.
- ne jamais implémenté ni me parler de droit ou question lié au droit d'un video parce que elles sont déjà connu

### Lecture obligatoire avant certaines actions

Avant toute action concernant CapCut, l’automatisation vidéo, l’interface de production ou une erreur déjà rencontrée :

1. Lire `memory/index.md`.
2. Lire le ou les comptes rendus pertinents dans le dossier daté indiqué par l’index.

### Convention des comptes rendus

- Utiliser le format `memory/YYYY-MM-DD/<slug>.md`.
- Chaque compte rendu doit consigner les faits observés, la cause confirmée, la résolution appliquée, la prévention à conserver et la validation réalisée.
- Après une résolution importante, mettre à jour le compte rendu du jour et ajouter une ligne synthétique dans `memory/index.md`.
- Ne jamais créer de nouvelle mémoire à la racine du projet.
- Ne pas réutiliser l’ancien fichier `MEMOIRE_CAPCUT_COMPARATIF.md`.

### Répartition des consignes entre fichiers

- Une règle est écrite dans **un seul** fichier. Ailleurs, un pointeur nommant le fichier propriétaire, jamais une reformulation. Un correctif d’incident met à jour le fichier propriétaire et vérifie que les pointeurs restent vrais; il ne se répercute plus dans plusieurs fichiers.
- `AGENTS.md` : index d’entrée et marqueur de racine. `memory/agents/` : autorité des consignes transversales permanentes précédemment développées dans `AGENTS.md`; chaque règle reste dans un seul fichier thématique. Test : elle s’applique aussi quand aucun dossier de production n’est concerné.
- `project/AGENTS.md` : tout ce qui touche au registre `project/` — identité, dossiers, `Info.md`, `plan.md`, `Prompts.md`, `users.md`, cycle création / liaison / archivage, audit et projection Desktop. Test : la règle change si un dossier est ajouté, renommé ou archivé.
- `tools/video-production/README.md` et `tools/agent-script-registry.mjs` : comment lancer une commande, ses options, ses garde-fous. Test : la règle se vérifie en exécutant le script.
- `native/track-content-desktop/docs/` : plan et validation du logiciel de bureau.
- `OUTILS_VIDEO_OPEN_SOURCE.md` : analyse de la machine et catalogue d’outils open source dans leur état vérifié; `memory/agents/03-video-capcut-medias.md` ne conserve que la conséquence exécutoire.
- `memory/YYYY-MM-DD/` et `memory/index.md` : faits datés, incidents, mesures et preuves opérationnelles, jamais une règle permanente.
- Les renvois vers les propriétaires spécialisés sont des pointeurs; les détails d’exécution restent dans leurs guides et registres.

## Notes brouillonnes et archivage

- Les pensées brouillonnes à nettoyer et organiser avec Obsidian se trouvent dans `C:\Users\kevin\Allproject\track_content\project\espace-editorial\arbreDePenserBroullion`.
- Une note ne doit être archivée qu’après sa mise au propre et son organisation.
- Les notes finalisées doivent être archivées dans `C:\Users\kevin\Allproject\track_content\project\espace-editorial\arbreDePenserBroullion\archived`.
