# Paramètres v5.22 — préférences vérifiées

## Portée

Cette tranche ne redessine pas les pages métier React de `/tools`. Elle traite l’écran natif Paramètres et la coque Desktop visible autour de lui.

## Maquette

![Paramètres natifs réorganisés en deux zones, capture projectless synthétique](native/settings-current-state-redesigned.png)

La page garde les commandes actuelles et redistribue l’espace : préférences d’apparence et de disposition à gauche; projet actif, dossier local et version à droite. Le panneau permanent des modules est replié dans l’état représenté; l’image [Bibliothèque déployée](../v5-focus-workspace/native/module-library-open.png) couvre l’autre état de la coque. La capture conserve thème Automatique, détection Windows claire, densité Standard, inspecteur caché, panneau droit visible, terminal caché et dock en bas.

- [Capture correspondante du build courant](../observations/build-current/settings-current-v522-final.png)
- [Manifeste et empreintes](../observations/build-current/settings-current-v522-manifest.json)
- [Notes code–capture–maquette](implementation-notes.md)

## Comparaison

Le build courant empile cinq groupes de contrôles dans une bande étroite à gauche et laisse une grande surface inutilisée. La maquette répartit les mêmes groupes dans deux zones équilibrées, garde visibles les actions réellement disponibles et masque uniquement le catalogue déjà replié dans cet état. Les choix présents dans le code restent : Clair/Sombre/Automatique; Standard/Compact; quatre cases de disposition; En bas/À droite; Réinitialiser; projet actif et commandes de copie conditionnelles; dossier local avec Copie/Ouvrir; version et information de désinstallation.

Cette maquette est comparée au code et à une capture fraîche du même build `gui-diagnostics`, viewport 1600 × 1000, avec profil temporaire isolé. Aucun projet, plan, run, opération ou média réel n’a été consulté ou modifié.


## Rendu après implémentation

Le build `gui-diagnostics` conserve les valeurs capturées dans [la capture post-implémentation](../observations/build-current/settings-current-v522-final.png). Le formulaire natif présente les réglages et le contexte local en deux colonnes à 1600 × 1000, avec repli en colonne unique sous 920 points; la hiérarchie du titre et des sections a été renforcée. Les actions n’ont pas été déclenchées. La page métier React `/tools` n’a pas été modifiée. Le [manifeste](../observations/build-current/settings-current-v522-manifest.json) conserve les empreintes initiales et post-implémentation.
