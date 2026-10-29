# Messages du Studio — 29 octobre 2026

La [capture utilisateur](user-capture-error-state-1919x1027.png) montre l’échec du rendu en haut à gauche du Studio. La seconde [capture annotée](user-capture-target-icon-1919x1027.png) indique l’icône **Contexte actif** de la barre de titre. L’implémentation place maintenant les statuts de rendu dans **MESSAGES DU STUDIO** au début de cette fiche, laisse le contexte du projet dessous et retire les messages inline du rendu.

![Proposition de la section Messages du Studio](proposal-message-center.png)

La [spécification](implementation-spec.md) établit le mapping avec le code, les états, les textes exacts et les limites de preuve. Le rendu de la maquette est déterministe et reproductible avec `render-message-center.ps1`; il reprend le contenu réel de la capture et ne constitue pas une capture post-build.

**Comparaison code–capture :** le message encadré correspond à `CompositionRenderStatus` dans le Studio de montage; l’icône indiquée est `Icon::Context`, qui ouvre déjà le popover réutilisé. `desktop status` confirme le même projet, écran et viewport. L’image ne porte pas de hash du build et `agent-control snapshot` a expiré; la comparaison visuelle repose donc sur les captures fournies et le code courant.

**Revue de la maquette :** les textes de l’erreur et du projet sont conservés; les annotations rouges ne sont pas reprises comme éléments de l’interface. Le `!` rouge est un repère d’erreur sur l’icône existante, et la fiche affiche le statut sans ajouter d’action de fermeture ou de reprise. Les boutons, menus, timeline et inspecteur restent présents dans la proposition.

**Implémentation source :** `src/app/studio_message_center.rs` rend la progression, les erreurs et les résultats dans le popover **Contexte actif**; `native_titlebar.rs` ajoute la pastille et `!` d’erreur; le statut inline dans Montage vidéo et le doublon de progression dans Texte & audio sont retirés. Les erreurs de sauvegarde/chargement de composition et leurs actions Réessayer restent dans leur panneau.

L’audit associe le statut à son projet d’origine : une ancienne erreur et sa pastille ne remontent pas sous un autre projet. Si le moteur de l’ancien projet termine encore, la section l’indique explicitement sans présenter son erreur comme celle du projet actif. Une tentative de démarrage rejetée pendant un rendu actif ne remplace pas l’état en cours.

La fenêtre ouverte n’a pas fourni de nouvelle capture; le placement du popover et la pastille dans le build modifié ne sont donc pas vérifiés visuellement. La maquette reste une proposition de disposition, distincte d’une capture post-build.
