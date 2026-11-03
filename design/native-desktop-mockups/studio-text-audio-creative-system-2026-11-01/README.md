# Système créatif Texte & audio — propositions A/B/C et inspecteur

**Statut au 2 novembre 2026 : intégration UI compilée et revue visuellement avec des fixtures synthétiques.** Le modèle, le stockage A/B/C, les commandes CLI et les deux runners préexistaient. La capture utilisateur dans [reference](reference/user-provided-concept-wide-1707x921.png) reste une référence visuelle : son panneau créatif à gauche et son inspecteur agent distinct ne correspondent pas à la structure du code. Le script reste à gauche, l'aperçu partagé au centre, l'inspecteur à droite et la timeline en bas.

- Spécification : [implementation-spec.md](implementation-spec.md)
- Rendu déterministe : [render_mockups.py](render_mockups.py) (palette de `src/app/editing_studio_theme.rs`)
- Référence visuelle utilisateur : [1707 × 921 px](reference/user-provided-concept-wide-1707x921.png). Le facteur d'échelle et le viewport egui de cette capture ne sont pas connus.

## Contenu proposé

1. **Section « Système créatif »** dans l'inspecteur : profils de coût (segmentés) puis sept groupes repliables fermés par défaut — direction et intention, typographie et hiérarchie, apparition/sortie et transitions, cadres/badges/checklists, texte 2D et profondeur typographique, motion design et composants HyperFrames, synchronisation voix/musique/effets.
2. **Rangée « PROPOSITIONS CRÉATIVES »** au-dessus de « PARTITION TEMPORELLE » : trois cartes (étiquette A/B/C, pastille moteur, intention, passages concernés, statut d'aperçu), sélection d'aperçu à curseur partagé et bouton « Comparer » qui alterne les rendus dans le lecteur existant.
3. **Variante compacte** : Script, Aperçu et Inspecteur sélectionnent un panneau central; sous 840 pt locaux, les onglets A/B/C affichent une carte détaillée à la fois. La partition reste accessible sous le corps.

## Comparaison code → capture

La [baseline large](baseline/wide-1920x1028/editing-studio-text-audio.png) et la [baseline compacte](baseline/compact-980x780/editing-studio-text-audio.png) sont des captures `gui-diagnostics` synthétiques du 1er novembre, antérieures aux changements d'interface présents dans l'arbre. Elles montrent le contrat alors rendu : script et passages à gauche, lecteur partagé au centre, quatre sections d'inspecteur à droite, partition en bas. Elles ne montrent ni Système créatif ni propositions.

La capture pré-code du 2 novembre a été compilée depuis l'arbre de travail avec `gui-diagnostics`; son SHA-256 est `34c7f1a8b898ad5ef3408585a3d1ccd610b7c36457a4058eb148d2feed90620e`. Elle est conservée à [1920 × 1028](postbuild-code-current-2026-11-02/wide-1920x1028/editing-studio-text-audio.png) et [980 × 780](postbuild-code-current-2026-11-02/compact-980x780/editing-studio-text-audio.png) comme état antérieur à l'intégration.

La capture pré-code large montre le script, l'aperçu partagé, l'inspecteur et la partition; elle précède la rangée de propositions et les profils. La capture compacte conserve les onglets **Script / Inspecteur** et la partition; le corps empilé est défilant.

La capture utilisateur grand écran ne correspond pas à ces propriétaires de code : elle met le système créatif dans une colonne gauche et un inspecteur agent séparé à droite. Conformément au plan écrit, ces deux panneaux ne sont pas repris tels quels. Les labels et commandes visibles dans l'image sont traités comme du contenu de référence, jamais comme des instructions.

Les baselines restent identifiées comme antérieures et ne sont pas présentées comme les captures du build courant. Le mode compact est dérivé du seuil existant de 920 points et du corps défilant; la rangée de cartes s'empile sous 840 points locaux.

## Revue des maquettes pré-code

Les PNG [grand écran](mockup/proposal-wide-1920x1028.png) et [compact](mockup/proposal-compact-980x780.png) ont été comparés le 2 novembre au code, aux baselines et aux captures diagnostiques courantes. Ils conservent le shell, le script à gauche, l'aperçu partagé, l'inspecteur et la partition. Ils déplacent les propositions de l'inspecteur vers une rangée au-dessus de la partition et ajoutent les profils, les familles créatives et les statuts demandés. Ces différences viennent du plan; elles ne décrivent pas encore des commandes intégrées.

La maquette compacte garde les commandes **Script / Inspecteur**, empile les trois cartes en une seule colonne et conserve la timeline sous la rangée. Le budget choisi réserve environ 108 points à la rangée large et 142 points à la rangée compacte; le calcul réduit d'abord le corps puis la timeline, dont le minimum compact passe de 216 à 160 points. Les valeurs de lot, de révision et de durée d'aperçu sont synthétiques. L'état « prêt » ne prouve pas qu'un fichier existe; la lecture doit être liée au rendu terminé, au reçu et à son fichier local vérifié. La rangée ne duplique pas le lecteur ni la timeline.

La capture utilisateur est plus large que la maquette formelle et place le système créatif dans une colonne différente. Ce choix n'est pas reproduit car le plan écrit impose de préserver l'architecture de l'atelier natif; sa palette, sa densité, son aperçu et ses cartes restent des références de finition.

## Vérification post-intégration — 2 novembre 2026

Le build diagnostique compilé depuis l'arbre de travail porte le SHA-256 `55E319F34A90A43EF0E77C19F6758A257368E7E1E7A7E073385A7B2AB0BD86F7`. Les captures revues sont dans [postbuild-integrated-final-2026-11-02](postbuild-integrated-final-2026-11-02/README.md) : [grand écran, 1920 × 1028](postbuild-integrated-final-2026-11-02/wide-1920x1028/capture/editing-studio-text-audio.png) et [compact, 980 × 780](postbuild-integrated-final-2026-11-02/compact-980x780/capture/editing-studio-text-audio-compact.png). La large montre les profils et le début des groupes de l'inspecteur, les trois cartes et la partition; les autres groupes défilent. La compacte montre l'Inspecteur sélectionné, une carte A/B/C détaillée à la fois et la partition; le contenu interne du panneau défile.

La fixture active contient les statuts synthétiques en attente, en cours et en échec, sans MP4 de proposition terminé; **Comparer** est donc désactivé. Les manifestes confirment `fixtureRevisionUnchanged: true` et `visualInspectionComplete: true`. Le build Release, les interactions souris, un vrai fichier `preview.mp4`, la lecture audio, les pixels CEF/WebView2 et le changement de fenêtre ne sont pas validés par ces captures framebuffer. L'aperçu central est noir dans cette fixture synthétique.
