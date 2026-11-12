# Capture de la proposition intermédiaire — 12 novembre 2026

> L’image `proposed-screen.png` montre une première proposition, maintenant remplacée. Le contrat écrit ci-dessous a été corrigé pour représenter la synchronisation globale du Script; la proposition visuelle actuelle et la limite de sa validation sont dans [la fiche v2](../studio-script-global-sync-2026-11-12/README.md).

# Texte — Script global modifiable — synthèse corrigée du 12 novembre 2026

## Statut et sources

- **Demande corrigée :** enlever le choix de source, détecter les textes de la timeline, garder chaque clip sur sa piste et à son timecode, et laisser **Script** modifiable et automatiquement synchronisé.
- **L’erreur du 11 novembre :** la première proposition envoyait les textes vers **Passages** et rendait Script en lecture seule. Elle est conservée dans [`rejected-first-interpretation-2026-11-11`](rejected-first-interpretation-2026-11-11/README.md) comme exploration rejetée.
- Les captures utilisateur montrent l’onglet **Texte**, un sélecteur de source, cinq passages, des clips texte et des clips voix sur plusieurs rangées. La capture initiale est `C:/Users/kevin/AppData/Local/Temp/codex-clipboard-accb59a2-ae12-4aaf-98c4-be7f351836d4.png` (1919 × 1025). Le binaire et la composition source ne sont pas identifiés.
- [`proposed-screen.png`](proposed-screen.png) est une proposition déterministe superposée à la capture utilisateur, pas une capture d’un binaire modifié. Le texte visible dans le Script est un exemple tiré des libellés lisibles de la timeline; le contenu source complet n’est pas vérifié.

## Comportement attendu

1. **Script** remplace le libellé de navigation **SCRIPT SOURCE**; le sélecteur **Source du script** disparaît.
2. Le champ reflète les `TextClip.text` non vides et les `AudioClip.narration_text` non vides, toutes pistes confondues, dans l’ordre `(timecode de départ effectif, ordre de piste, ID du clip)`. Chaque source est séparée par un retour à la ligne.
3. Le champ reste modifiable. Une modification du Script met à jour la source texte correspondante sans changer son ID, sa piste, son timecode, sa durée ou son style. Une modification du texte source dans la timeline actualise le Script.
4. Une piste peut contenir à la fois vidéo et texte : seul le texte de son `TextClip` contribue au Script. La vidéo et le clip texte conservent leurs positions.
5. La rangée **Passages** reste indépendante des rangées source et affiche uniquement les objets `TextPassage` existants. La synchronisation du Script ne crée, ne déplace et ne fusionne aucun passage.
6. Le texte `narration_text` déjà associé à un clip audio apparaît dans le Script et reste éditable sans modifier le fichier audio. Un fichier audio sans texte associé n’est pas transcrit automatiquement par cette synchronisation.
7. Cliquer un mot sélectionne et révèle son clip sur la timeline. Un `TextToken` importé et lié peut préciser le timecode du mot; sinon le curseur rejoint le début du clip. Cliquer un clip de la timeline sélectionne son bloc dans le Script. Si aucun texte n’existe, un clip texte vide ou un clip voix sans narration sert d’ancrage d’édition; sans source disponible, Script reste manuel.

## Spécification de la proposition

- **Surface :** onglet natif **Texte**, panneau gauche, viewport de la capture utilisateur à 1919 × 1025 pixels. Le DPI et les points logiques ne sont pas connus.
- **Hiérarchie :** navigation locale; statut de synchronisation; champ **Script** avec l’état `Synchro active · modifiable`; nombre de mots et de sources; revue des repères temporels en dessous.
- **État de revue :** les `TextPassage` déjà présents restent visibles dans leur rangée dédiée et dans leur panneau de revue, indépendamment du Script et des rangées source des clips.
- **Thème :** préserver le thème Studio existant; cyan pour le statut et l’aide grise pour les limites de la synchronisation.
- **État sans texte :** Script reste modifiable. Dès qu’une source clip vide est disponible, la saisie y est associée sans déplacer l’élément; sinon la saisie reste manuelle.

## Revue et limites

La correction garde la distinction entre la projection Script modifiable, les clips temporels de la timeline et les objets de revue `TextPassage`. La correspondance des sources se fait par identité de clip, pas par rapprochement avec le contenu d’un passage. L’audit du code est documenté dans [la note de correction](../../../memory/2026-11-12/studio-text-script-editable-sync.md).

La capture post-build du binaire diagnostique est consignée dans la fiche de [rangées par piste source](source-track-rows-2026-11-12/README.md). Le clavier, les erreurs pendant l’édition des séparateurs et les états compacts restent à observer. Aucun test automatisé n’est lancé.

## Précision utilisateur — aucune fusion automatique des pistes, 12 novembre 2026

L’utilisateur a précisé que les éléments restent sur leurs pistes et à leurs timecodes, sauf regroupement explicitement choisi par lui dans le montage. La rangée **Passages** reste indépendante; elle ne rassemble pas les clips source. La [fiche des rangées par piste source](source-track-rows-2026-11-12/README.md) décrit le comportement attendu : une rangée par piste source, même lorsqu’une piste mélange vidéo et texte.

Le build diagnostique `051ab26038183569dd7d3cf8947eab2fbd2d1aa57d94a0e39963f0def3018876` réussit avec un avertissement `unused_mut` préexistant dans `src/app/script_ui.rs`. Sa capture synthétique montre **Passages** séparé de **Piste 1**; la fixture n’a qu’une piste et trois clips texte, et laisse inchangée sa révision. Le binaire n’a pas été activé.
