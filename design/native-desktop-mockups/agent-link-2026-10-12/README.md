# Conversation locale avec les agents — 12 octobre 2026

**Archive historique :** ce document décrit l’ancienne UI de conversation Agents, retirée le 28 octobre 2026. Le backend d’événements et de corrections existe encore; les actions de partage locales actuelles sont documentées dans [`agent-context-share-2026-10-28`](../agent-context-share-2026-10-28/README.md).

Périmètre : nouvel onglet **Agents** du panneau partagé, en bas ou à droite. La demande utilisateur autorise cette nouvelle fonction; aucune refonte des autres destinations.

La capture `baseline-v2/work-panel-home-right.png` vient du binaire debug reconstruit avec `gui-diagnostics`, 1280×820, profil isolé sans projet. Comparaison code/capture : menus et rail appartiennent à `shell_ui.rs`; onglet Accueil, cartes Navigateur/Journal/Sortie/Ports/Terminal et activité vide appartiennent à `work_panel_ui.rs`. Les vues média et vidéo sont absentes car aucun résultat n’est ouvert. Les données et le profil de capture sont synthétiques.

Les deux images `proposal-*.png` sont des propositions déterministes, créées avant les changements du rendu Rust. Le shell reproduit les éléments utiles de la capture; les deux messages sont explicitement synthétiques. Les cartes de l’accueil ne sont pas transformées en fonctions nouvelles. Seul **Agents** s’ajoute au menu `+` et aux cartes de vues. Le shell, les autres onglets, les destinations et les tailles persistées conservent leurs responsabilités.

Spécification : titre « Conversation avec les agents », indication de disponibilité du canal (ne prouve pas qu’un agent écoute), historique défilant, auteur visible, texte sélectionnable et bouton **Copier**, liens ouvrables dans Sites. Champ **Votre demande**, bouton **Envoyer**, indication « Un agent en écoute reçoit votre demande ». Le contexte projet est joint explicitement au message utilisateur. Un message de l’agent peut révéler l’onglet; le drapeau `reveal:false` conserve le travail au premier plan. Les erreurs de journal sont visibles et le texte non envoyé est conservé.

Revue pré-code : les nouveaux contrôles correspondent à la demande, pas à des fonctions annoncées comme préexistantes. Aucun moteur de modèle, nombre d’agents connectés, projet, résultat média ou succès de recherche n’est inventé. Les variantes de dock suivent le panneau actuel. Les pixels de propositions ne qualifient pas les échanges live; ces derniers seront testés séparément.

Revue post-code le 13 octobre : [droite](../../../work/agent-runtime-2026-10-13/final-right/conversation.png) et [bas](../../../work/agent-runtime-2026-10-13/final-bottom/conversation.png), provenant du build vérifié `135c4584…`. Labels et actions concordent; les marges ont été ajustées et les contrôles restent visibles. L’auteur des saisies synthétiques est `smoke-agent`, conformément à leur provenance. La variante basse montre le dernier message dans l’historique défilant. [Rapport et limites](../../../memory/2026-10-13/desktop-agent-live-control.md).
