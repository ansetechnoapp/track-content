# Script global lié aux éléments de la timeline — 12 novembre 2026

## Statut et preuves

- Cette fiche corrige les deux interprétations rejetées : Script ne doit pas créer des **Passages** et ne doit pas se limiter aux clips texte en ignorant les narrations textuelles associées aux voix.
- La capture fournie par l’utilisateur montre le sélecteur à retirer, des clips texte/vidéo et des voix placées sur plusieurs pistes. Elle sert de référence de contenu et de disposition. Le binaire source de cette capture n’est pas identifié.
- [`script-global-sync.svg`](script-global-sync.svg) est une proposition vectorielle de revue, à la taille physique de la capture de référence (1919 × 1025). Les libellés visibles sont ceux de la capture; la seconde piste de texte est explicitement illustrative. L’image ne prouve ni le rendu du binaire ni les interactions.
- [Aperçu PNG](script-global-sync.png), rendu déterministe depuis le SVG pour la revue visuelle.
- Le code a été modifié avant la production de cette proposition, pendant la correction de l’interprétation précédente. Cette fiche permet de revoir le contrat corrigé; elle ne constitue pas une approbation visuelle préalable.

![Proposition du Script global et de la timeline sans rangée Passages](script-global-sync.png)

## Tâche visée

Depuis **Texte**, lire ou corriger le texte global de la vidéo. Un mot peut provenir d’un clip texte sur n’importe quelle piste ou du texte de narration déjà associé à un clip vocal. Le champ reste éditable et les modifications des éléments existants se propagent entre Script et leurs objets source sans déplacer les sources préexistantes. Un nouveau texte ajouté comme ligne ou comme phrase à la fin du Script devient automatiquement un clip Texte chronologique; sa durée est estimée, recalculée pendant la saisie, et les clips Script générés suivants se décalent pour garder l’enchaînement.

## Contrat d’interface

1. Le sélecteur **Source du script** disparaît. Le titre visible devient **Script**.
2. La zone Script présente les textes source dans l’ordre `(départ effectif, ordre des pistes, ID du clip)`, un retour à la ligne séparant chaque élément.
3. `TextClip.text` et `AudioClip.narration_text` non vide sur un clip de type `Voiceover` contribuent à la projection. Une piste mixte vidéo/texte fournit uniquement son texte; le média vidéo n’est jamais modifié. La métadonnée de voix peut être corrigée depuis Script, mais le fichier audio n’est pas modifié.
4. La saisie dans Script modifie le champ texte source correspondant. Modifier le texte dans l’Inspecteur actualise la projection. L’ID, le `track_id` et le timecode de départ de la source modifiée restent stables. Les sources existantes gardent leur durée; les clips créés depuis Script recalculent leur durée estimée quand leur texte grandit, puis décalent les clips Script générés suivants pour préserver l’enchaînement.
5. Cliquer un mot sélectionne l’élément source, révèle sa vraie piste et y amène le playhead. Un timecode de mot importé et lié est utilisé s’il existe; sinon, le début du clip est utilisé. Le champ ne prétend pas connaître une précision absente.
6. La rangée synthétique **Passages** disparaît de la timeline Texte. Les `TextPassage` restent disponibles pour la revue et n’alimentent pas le Script.
7. Un clip voix sans texte de narration associé n’est pas transcrit par le champ. Whisper sert à reconnaître la parole depuis l’audio; ce flux et son alignement mot par mot ne sont pas encore reliés automatiquement à Script. Les pistes Musique et Effets ne sont pas traitées comme narration.
8. Si aucune source n’existe, le Script manuel déjà enregistré est matérialisé à l’ouverture de l’onglet, et la première saisie crée des `TextClip` depuis ses lignes/phrases au début de la timeline. Si des sources existent, une ligne nouvelle ou une phrase ajoutée après une ponctuation terminale à la fin du Script crée un `TextClip` après le dernier timecode source, sur une piste texte modifiable. La durée estimée utilise le même repère que la génération manuelle existante (environ 300 ms par mot plus 700 ms, bornée entre 1,5 et 6 secondes), se recalcule pendant la saisie et décale les clips Script générés suivants. Les nouveaux éléments sont des clips source, jamais des `TextPassage`; les ajouts sont chronologiques à la fin et ne s’insèrent pas entre des éléments existants. L’édition d’une source verrouillée, ou le décalage d’un clip généré verrouillé, est refusé.

## Structure visuelle

- Garder la disposition Studio existante et sa palette sombre. Le champ global est l’élément principal du panneau gauche; l’aide explique le trajet clic → piste/timecode.
- Conserver la revue des repères sous Script dans le panneau, avec un intitulé explicite; ne pas représenter ses repères comme une rangée de timeline.
- Dans la timeline, montrer les clips sur leurs rangées sources réelles. Ne pas fusionner les pistes en catégories de narration/sous-titres/graphique.
- Le preview central et l’Inspecteur restent à leur place. La sélection de mot doit préserver le focus utile et révéler la rangée du clip ciblé.
- La capture utilisateur est en pixels physiques; le facteur DPI, la taille cliente et les points egui ne sont pas connus. La proposition reste limitée à cet état large, sans déclarer le mode compact vérifié.

## Revue et limites

Le changement vise à supprimer un choix de source peu clair et à éviter la ressaisie du transcript global. La hiérarchie place Script en premier, avec la timeline comme destination de navigation. Une vérification du code a révélé que la rangée Passages existait encore dans le renderer malgré son retrait annoncé dans la première fiche; cette correction enlève la rangée virtuelle et laisse les seules pistes réelles. La correction après l’enregistrement ajoute la matérialisation chronologique des nouveaux textes, le recalcul des durées pendant la saisie et le respect des pistes verrouillées. Les 31 tests filtrés du module passent, `cargo check` et le contrôle de formatage réussissent. Aucun processus de l’application n’était ouvert pour une capture reconstruite; la fidélité de la fenêtre et les gestes réels restent non vérifiés. Les horaires mot par mot ne sont précis que lorsqu’un `TextToken` importé lié à la source les fournit.

Voir aussi la [référence UI canonique](../../../native/track-content-desktop/docs/interface-ui-ux-reference.md), la [note de correction](../../../memory/2026-11-12/studio-text-script-editable-sync.md) et le [brief de la première proposition rejetée](../studio-text-auto-sync-2026-11-11/README.md).
