# Informations du projet — dossier `00000001`

## Identité et liaison

- Identifiant local du dossier : `00000001`
- Titre exact du projet : `0911`
- Identifiant Studio (`projectId`) : `projet-9c0ae5ab-eac6-471d-81e9-21118276d66e`
- Identifiant CapCut (`draftId`) : `37142454-396E-4d38-960E-1AC0D24A69F8`
- Titre CapCut vérifié : `0911`
- État de la liaison : Studio ↔ CapCut vérifiée; attribution du dossier faite selon la convention de migration
- Dernier contrôle : 2026-09-24

## Production

- Type de contenu : À renseigner
- Sujet confirmé : assemblage vertical de 104,6 s sur six médias de banque CapCut (parapente, magnolias, table de Noël, ville la nuit, timelapse de circulation à Auckland, coucher de soleil à Tainan), portés par 32 segments de texte sur huit pistes, plus effets, filtres et une piste audio; aucun média local ou informationnel (inventaire CapCut lu le 27 septembre 2026)
- Public / destination : À renseigner
- Format : Vidéo verticale 9:16 (valeur du projet Studio local)
- Contraintes confirmées : À renseigner

## Notes de vérification

Attribution initiale de migration : premier dossier numérique associé au projet Studio non archivé le plus ancien (`0911`, créé le 20 septembre 2026). Les fichiers initiaux étaient vides; cet ordre est une convention de démarrage, pas une preuve d’un ancien lien. Garder désormais cette association par les identifiants persistants, sans renumérotation.

Décision de classification du 27 septembre 2026 : ce dossier reste **non classé**, volontairement. Aucun des six types canoniques ne couvre un montage dont le porteur est le texte (32 segments) sur des visuels de banque sans lien thématique entre eux : ce n'est ni un tutoriel, ni une démonstration, ni une transformation, ni un récit documentaire d'un sujet réel, ni un comparatif, ni une réaction. Le type exact est un type personnalisé (« Cartes animées · texte immersif », catégorie 14 de `project/TYPOLOGIE_CONTENU_VIDEO.md`), et les types personnalisés vivent dans le `localStorage` du navigateur : un agent ne peut pas les déclarer. Une fois ce libellé ajouté dans Studio (Bibliothèque · Types), la commande `pnpm run project:type-reconcile -- apply --folder 00000001 --type "Cartes animées · texte immersif"` aligne Studio et ce dossier. Forcer un type canonique par commodité aurait créé une fausse autorité, ce que le registre interdit.
