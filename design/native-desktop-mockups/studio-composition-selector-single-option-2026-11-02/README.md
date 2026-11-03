# Sélecteur de composition à une seule option — 2 novembre 2026

**Périmètre :** Studio natif → Montage vidéo, barre contextuelle supérieure.  
**Statut :** changement source appliqué et capture diagnostique post-changement revue. La fenêtre de l’utilisateur reste sur son ancien binaire tant qu’elle n’est pas relancée. La capture utilise une fixture synthétique.

## Décision

Quand le projet actif contient zéro ou une composition, ne pas afficher de ComboBox. Si une composition est active, garder son nom en texte simple à l’emplacement du sélecteur. Quand le projet en contient deux ou plus, conserver le ComboBox et son comportement actuels. Le nom **Montage des rushs** dans la maquette reprend la capture utilisateur; il n’est pas une option ajoutée.

La sélection d’une autre composition reste disponible dans **Bibliothèque → Compositions du projet** et dans les états vides qui proposent d’ouvrir une composition. Le changement de visibilité ne modifie ni le montage, ni la sauvegarde, ni l’export.

## Comparaison code / captures

Le code de `composition_selector` parcourt `editor.compositions` puis appelle `select_composition`. Le chargement affecte la première composition quand aucune n’était active. La fixture native `gui-diagnostics` crée une composition unique; la [capture native actuelle](../studio-ab-montage-video-replacement-2026-11-02/postbuild-native-2026-11-02/editing-studio-montage-video.png) montre pourtant le ComboBox, ce qui confirme que l’affordance reste visible avec une seule entrée. Son manifeste identifie le build diagnostique `62ba4701…`; la fixture est synthétique et son projet ne contient pas de données utilisateur.

La capture utilisateur jointe montre le libellé **Montage des rushs** dans le bandeau, menu fermé. Son build n’est pas identifié. La maquette reprend le chrome, le titre et les libellés de cette capture, puis retire uniquement l’affordance de liste pour l’état à une composition. Le second état garde le contrôle existant lorsque plusieurs compositions sont disponibles.

## Maquettes déterministes

- [Une composition : nom statique](mockup/single-composition.png)
- [Plusieurs compositions : sélecteur conservé](mockup/multiple-compositions.png)

Les images sont des recadrages du chrome natif : bandeau de fenêtre, onglets globaux et barre du Studio. La page, l’aperçu, la timeline et les panneaux restent hors du recadrage et ne changent pas.

Le rendu est reproductible avec :

~~~powershell
node design/native-desktop-mockups/studio-composition-selector-single-option-2026-11-02/render-mockup.mjs
~~~

## Audit fonctionnel

`select_composition` refuse un basculement pendant une édition non sauvegardée, une sauvegarde ou un import. Un basculement accepté change le contexte actif, remet la tête de lecture à zéro et vide la sélection ainsi que l’historique Annuler/Rétablir; il ne sauvegarde pas une nouvelle composition. Masquer le ComboBox avec zéro ou une entrée ne change pas ces règles. La bibliothèque reste le parcours de sélection quand l’utilisateur a besoin de retrouver une composition.

La commande en lecture seule `editing-studio timeline list` appliquée au projet affiché `projet-777d310e-93ff-4e7c-b546-838c5ce79553` confirme une seule entrée : **Montage des rushs**, révision 134. La suppression conditionnelle de la flèche correspond donc au cas montré par l’utilisateur; les projets à plusieurs compositions gardent le sélecteur.

## Validation

La capture post-changement [1920 × 1080](postbuild-single-composition-2026-11-02/editing-studio-montage-video.png) provient du build `gui-diagnostics` isolé, avec une composition synthétique. Elle montre le nom en texte simple, sans flèche ni cadre de liste. Le manifeste confirme que la révision de fixture est restée inchangée; la capture a été revue visuellement. La maquette à plusieurs compositions confirme l’affordance conservée, et le code laisse le ComboBox existant intact pour deux entrées ou plus.

Le build Rust a compilé le binaire diagnostique, puis Cargo a échoué lors du remplacement de `target/debug/track-content-desktop.exe`, verrouillé par la fenêtre déjà ouverte. Une copie isolée du binaire compilé a servi à produire la capture, sans fermer ni modifier la session de l’utilisateur. L’exécutable principal et la fenêtre ouverte restent donc sur l’ancienne version. L’identité du build de la capture utilisateur n’est pas vérifiée; aucun état ouvert du menu réel n’est revendiqué.
