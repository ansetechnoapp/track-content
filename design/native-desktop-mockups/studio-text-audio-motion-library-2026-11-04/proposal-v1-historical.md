# Texte & audio — bibliothèque de mises en scène typographiques

**Statut : proposition pré-code.** Cette fiche transforme la demande d’une bibliothèque de modèles de motion design, partagée entre l’agent et l’interface, en un premier parcours visible. Aucun code d’interface ni catalogue exécutable n’a été modifié.

## Livrables

- [Proposition large, 1920 × 1028](mockup/proposal-wide-1920x1028.png)
- [Proposition compacte, 980 × 780](mockup/proposal-compact-980x780.png)
- [Générateur déterministe](render_mockups.py)

## Capture de référence et limites

La commande **node native/track-content-desktop/agent-control.mjs status** a indiqué **running: false**; aucune fenêtre Desktop live n’était disponible. Les images source sont donc des captures diagnostiques synthétiques du 4 novembre :

- [Texte & audio large](../studio-timeline-height-fill-2026-11-04/postbuild-audit-final-text-audio-wide/editing-studio-text-audio.png)
- [Texte & audio compact](../studio-timeline-height-fill-2026-11-04/postbuild-audit-final-text-audio-compact/editing-studio-text-audio.png)

Les deux manifestes déclarent le binaire **gui-diagnostics** SHA-256 **dbbcbdd5a44b150d7aef92b0adbff97b92eb482f2fd2d01b27ee40dd824fa0fa**, une composition de fixture de cinq secondes et l’absence de décision humaine. La capture montre le shell courant, le panneau script, l’aperçu partagé, l’Inspecteur et la partition. Elle ne montre pas une session réelle du projet Mirinda ni les pixels de son média. Les valeurs 1920 × 1028 et 980 × 780 sont les dimensions des captures; le DPI et **pixels_per_point** ne sont pas consignés.

La proposition conserve ces sources comme fond. Le cadre central est remplacé par **une image témoin statique, explicitement synthétique**; elle n’est ni un rendu vidéo ni une preuve de mouvement. Les textes « Un détail change tout. » et 2,5–4 s proviennent de la fixture. Les commandes et l’onglet **Mises en scène** sont des éléments proposés, pas des contrôles déjà présents.

## Faits observés dans le code

- Le fichier [editing_studio_text_audio_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_text_audio_ui.rs) dessine **SCRIPT SOURCE** et **Bibliothèque** à gauche. **Bibliothèque** bascule le tiroir de bibliothèque du projet; elle ne sert pas à parcourir des animations.
- Le tiroir de projet est une surface distincte. La bibliothèque créative ne doit pas y être rangée avec les compositions et rendus.
- Le catalogue intégré fournit des directions, packs descriptifs et démos; les capacités Texte & audio le sérialisent pour l’agent.
- **CreativeDirection.pack_id** mémorise un pack associé. Cette association ne matérialise pas, seule, des clips, traitements ou animations.
- Les clips texte, traitements, animations et **MotionElement** fournissent déjà des éléments typés dans lesquels une future application de modèle peut se développer.
- La rangée A/B/C est un parcours distinct de comparaison de propositions et reste conditionnelle à un lot actif.

Sources : [editing_studio_editor_ui.rs](../../../native/track-content-desktop/src/app/editing_studio_editor_ui.rs), [creative_system.rs](../../../native/track-content-desktop/src/editing_studio/creative_system.rs), [text_audio.rs](../../../native/track-content-desktop/src/editing_studio/text_audio.rs), [capacités agent](../../../native/track-content-desktop/src/agent_cli/editing_studio/text_audio.rs).

## Tâche visée

Depuis une composition active, l’agent ou l’utilisateur choisit un passage, compare des formes de mise en scène, en prévisualise une sur ce passage, puis l’applique comme éléments graphiques modifiables. Le texte source et les minutages existants restent la matière de départ. Le modèle n’ajoute pas automatiquement de narration, de transcription ou de sous-titres.

Le résultat visuel reste central dans **Texte & audio** : texte cinétique, carte ou cadre, liste révélée, annotation et profondeur typographique. La voix ou le son peuvent fournir un repère rythmique, sans devenir le but principal de la section.

## Décision de composition

### Disposition large

Ajouter **Mises en scène** comme sous-vue du panneau gauche, à côté de **SCRIPT SOURCE**. Conserver **Bibliothèque** pour son tiroir actuel. Garder le lecteur partagé au centre, l’Inspecteur à droite et la partition en bas.

Le panneau présente le passage cible, cinq cartes avec un pictogramme de composition, puis le détail du modèle sélectionné. Les cartes v1 proposées sont :

1. **Mot cinétique 2D** — mot dominant et emphase;
2. **Carte encadrée** — cadre, titre et accent;
3. **Liste séquencée** — lignes révélées progressivement;
4. **Annotation liée au plan** — relier un libellé au sujet visible;
5. **Titre en profondeur** — profondeur typographique, sous réserve des capacités du moteur choisi.

La sélection d’une carte ne modifie pas la composition. **Prévisualiser** demande un rendu temporaire sur la cible et le montre dans le lecteur partagé. **Appliquer au passage** écrit les éléments typés dans la composition courante. L’Inspecteur peut alors modifier ces éléments existants; la partition reste la source du temps et de la sélection.

### Disposition compacte

Conserver les sélecteurs actuels **Script / Aperçu / Inspecteur**. Quand **Script** est ouvert, **Mises en scène** devient une sous-vue accessible au même endroit que **SCRIPT SOURCE** et **Bibliothèque**. La liste et le détail se placent côte à côte. **Prévisualiser** ouvre l’onglet **Aperçu** tout en gardant le modèle et le passage sélectionnés. La partition reste visible dessous.

## Contrat d’interaction proposé

| Action | Effet attendu | État et garantie |
|---|---|---|
| Ouvrir **Mises en scène** | Affiche le catalogue et la cible courante | Ne change pas la composition |
| Sélectionner une carte | Affiche son intention, sa chorégraphie et ses paramètres | Pas de mutation ni de rendu caché |
| **Prévisualiser** | Rend temporairement le modèle sur le passage et utilise le lecteur partagé | N’écrit aucune révision; indique attente, réussite ou erreur réelle |
| **Appliquer au passage** | Développe le modèle en éléments de texte et de motion éditables | Une opération atomique, soumise à la révision attendue, annulable |
| Retoucher le résultat | Ouvre les éléments créés dans les contrôles existants de Texte & mouvement | Les données développées restent visibles et modifiables |

Sans passage cible, l’interface doit demander d’en sélectionner un et désactiver les deux actions d’exécution. Si la composition change pendant une prévisualisation, le résultat périmé ne doit pas pouvoir être appliqué.

## Catalogue partagé agent / interface

Créer des modèles de mise en scène explicites au lieu de réinterpréter **CreativePack**, qui reste une description d’éléments. Un enregistrement de modèle devrait déclarer :

- identifiant et version stables;
- nom, famille visuelle, intention et situations conseillées;
- structure visuelle et chorégraphie (entrée, révélation, emphase, maintien, sortie);
- entrées à fournir (texte, lignes, cible et durée) et paramètres modifiables;
- capacités de moteur requises, coût d’aperçu et limites;
- résultat typé attendu : clips, traitements, animations ou éléments motion;
- aperçu de démonstration clairement distingué d’un rendu de production.

Résolveur commun envisagé : **identifiant du modèle + version + passage cible + paramètres → opérations Texte & audio typées**. La surface agent et le navigateur UI appellent le même résolveur. L’agent reçoit les identifiants, paramètres et capacités dans le catalogue; il ne recopie pas des recettes sous forme de prompt par modèle. Les opérations produites gardent le contrôle de révision et l’enregistrement atomique déjà utilisés par le Studio.

Le Skill motion design reste la méthode de décision et de revue : examiner le contexte, choisir un modèle justifié, l’adapter, puis juger le rendu. Un seul Skill référence le catalogue; les modèles sont des données et comportements applicables, pas des Skills séparés.

## Revue de la proposition

- La capture conserve le shell et les panneaux existants; aucun deuxième lecteur ni aucune timeline clonée n’est dessiné.
- Le tiroir **Bibliothèque** reste séparé des modèles de motion design.
- La sélection visuelle utilise le cyan existant; les boutons **Prévisualiser** et **Appliquer au passage** ont des rôles distincts.
- La première revue indépendante a jugé trop petits plusieurs libellés des cartes et a relevé des noms différents pour le modèle sélectionné. Le générateur a été corrigé : les cartes utilisent des titres de 11 px, les descriptions sont raccourcies et passent à 10 px, **5 modèles** est uniforme et l’action s’appelle **Prévisualiser** dans les deux vues.
- Les dimensions compactes de la liste et du détail tiennent dans l’état affiché; les interactions, clavier, DPI et comportement des volets en redimensionnement restent non validés par une image.
- Le cadre central et les pictogrammes illustrent la structure d’une seule image. Le rythme réel, la lisibilité en lecture et la compatibilité moteur doivent être jugés sur un rendu animé; la mention 3D ne doit jamais contourner les capacités du moteur.

## Suite logique et validation restante

Avant le code UI, la fiche appelle une tranche de données et de comportement : définir les cinq modèles typés, fournir le résolveur partagé CLI/UI, corriger les descriptions de capacité de rendu motion contradictoires, puis raccorder l’aperçu temporaire et l’application atomique. La validation visuelle devra capturer les deux dispositions après build. Elle devra aussi vérifier au moins un véritable aperçu animé sur une vidéo, les états sans passage et périmé, et la modification/annulation du résultat.

Cette fiche et ses PNG sont des maquettes de conception. Aucun build, test automatisé, clic réel ou rendu motion n’a été effectué pour cette proposition.
