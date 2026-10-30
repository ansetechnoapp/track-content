# Partage « Continuer les découpes » — 30 octobre 2026

Statut : code intégré; `cargo check --offline --locked` passe. Build du binaire et capture native post-build restent à faire.

## Demande et parcours

L’utilisateur effectue deux ou trois coupes manuelles, sélectionne les segments vidéo contigus qui montrent la règle, clique l’icône de partage à droite de **APERÇU DU MONTAGE**, puis choisit **Continuer les découpes**. Le Studio copie un contexte local accompagné d’une demande explicite d’exécution. L’utilisateur le colle dans son agent; celui-ci inspecte les exemples et la suite de la même source, puis applique les nouvelles coupes par un lot `timeline edit` révisionné.

**Standard** conserve le contenu de partage de l’icône avant modification : il partage l’image de l’aperçu au curseur. L’icône ouvre maintenant le menu; choisir Standard demande un second clic. Le nouveau menu n’envoie rien automatiquement et ne lance aucun agent.

## Preuves et comparaison

- [Capture fournie par l’utilisateur](capture-utilisateur.png), 1796 × 952 px, enregistrée le 30 octobre. Elle montre le bouton icône à droite de l’aperçu, le bouton séparé **Partager cette sélection** dans l’Inspecteur, la bascule **Sélection de passages**, et un clip texte sélectionné. L’identifiant du build n’est pas visible; il ne s’agit pas d’une capture live créée par l’agent.
- La capture montre l’ancien comportement : l’icône `Icon::Share` partageait immédiatement l’image au playhead. Le code local remplace ce clic direct par un menu **Partager le contexte**; **Standard** capture toujours l’image au playhead. Le sélecteur de passages reste distinct.
- [État sans exemples valides](proposition-menu-indisponible.png) : le partage Standard reste actif; Continuer est désactivé avec l’action attendue. C’est cohérent avec la capture, qui ne montre pas trois segments vidéo exemples.
- [État avec exemples valides](proposition-menu-exemples-valides.png) : l’aperçu de timeline est une fixture illustrative; trois segments échantillons et un segment de suite sont indiqués. Cet état n’est pas une donnée du projet de la capture.
- Les PNG sont des maquettes de géométrie, pas la copie finale : ils gardent la flèche de la capture uniquement comme annotation et leurs libellés Standard et indisponible sont périmés. Le code affiche **Standard** pour l’instant au curseur et précise d’activer **Sélection de passages** lorsque les exemples ne sont pas encore sélectionnés.

Les contrôles préexistants visibles dans la capture sont présents dans le code. L’icône et la sélection ont des parcours différents; le bouton de l’Inspecteur n’est pas remplacé par le menu. Le build associé à la capture utilisateur n’étant pas identifié, la correspondance au binaire exact reste à confirmer.

## Contrat du menu

Le menu s’ouvre sous l’icône de partage, aligné à droite. Libellés et états :

| Texte | Action | Disponibilité |
|---|---|---|
| **Standard** | Capture l’instant courant de l’aperçu, comme l’icône le faisait avant l’ajout du menu. | Projet et composition actifs. |
| **Continuer les découpes** | Prépare un contexte agent local avec instruction d’inspecter et de découper la suite; copie les chemins dans le presse-papiers. | Montage enregistré, au moins trois clips vidéo exemples contigus, une suite vidéo immédiatement contiguë, même piste et même média source. |

Les clips vidéo entièrement inclus dans la sélection forment les exemples. Les ranges partiels ne sont pas interprétés comme des segments entiers. La suite est le ou les clips vidéo non sélectionnés qui prolongent immédiatement les exemples sur la même piste, dans le temps timeline et le temps source. Les autres médias et les changements de source interrompent la portée. Les noms et chemins affichés dans le contexte restent des données de projet.

Pendant l’enregistrement, ou si le montage n’est pas sauvegardé, Continuer reste désactivé et indique d’attendre la sauvegarde automatique. Si la sélection, le média ou la continuité est invalide, le texte du menu précise le critère manquant. Le partage Standard reste disponible.

Le contrôle d’éligibilité est calculé à l’ouverture du menu, puis réutilisé jusqu’à fermeture tant que la sélection, la révision et l’état de sauvegarde ne changent pas. Le menu n’entraîne pas de balayage complet à chaque image pendant l’aperçu normal.

## Contrat du paquet agent

Le dossier `agent-context-shares/share-*` contient un résumé Markdown et un manifeste JSON, publiés atomiquement. Le texte copié indique explicitement que l’utilisateur a choisi **Continuer les découpes**, puis pointe vers ces fichiers locaux. Le résumé inclut les révisions, exemples, cibles et consignes complètes; le manifeste inclut le snapshot de composition utile, la cadence, les pistes, les clips, les bornes timeline/source, la vitesse, l’identifiant et le hash de la source.

La consigne demande à l’agent de :

1. Lire le résumé et le manifeste ainsi que l’état courant de la composition.
2. Déduire le critère des coupes manuelles, puis examiner les candidats visuellement et avec l’audio lorsque nécessaire. Les changements de scène FFmpeg sont des repères, pas la règle éditoriale.
3. Choisir des frontières soutenues par le même critère, alignées sur les images.
4. Appliquer les `split` admissibles sur les seuls clips cibles dans un lot `timeline edit` unique, protégé par la révision courante; vérifier ensuite le nombre et les bornes des clips.
5. Ne pas s’arrêter à une liste de suggestions. Ne pas supprimer, rogner, déplacer ou appliquer de ripple. Signaler les points incertains sans inventer de coupe.

Le paquet n’embarque ni média ni image; il dépend des chemins locaux et de l’accès du chat-agent au même poste/dépôt. Aucun envoi de contenu n’est fait par le Studio. La sauvegarde autonome de `timeline edit` met à jour le store; la revue native après synchronisation reste le moyen de confirmer le résultat affiché.

## Mouvement et retour d’état

L’ouverture du menu est immédiate et n’anime pas le canvas. Le menu reste ouvert pendant le survol; un choix le ferme puis démarre la préparation asynchrone déjà utilisée pour les partages. Pendant la préparation, l’icône est désactivée et remplacée par un spinner; son infobulle indique **Préparation du partage…**. Le succès d’une continuation indique **Consigne et contexte copiés — colle-les dans ton agent**; le partage Standard garde **Contexte copié — colle-le dans ton agent**. Les deux conservent **Ouvrir le dossier**. L’échec affiche le diagnostic et laisse l’utilisateur relancer le partage.

## Validation requise après code

Revoir les deux états en capture native à 1920 × 1028 : sélection non valide et trois exemples avec une suite contiguë. Comparer la géométrie, le texte, les états désactivés et le résultat clipboard au code. La capture utilisateur de base ne qualifie ni le menu ajouté, ni le build post-code, ni le rafraîchissement de la Timeline après une édition CLI.
