# Studio de montage — notification flottante de relecture — 27 octobre 2026

La demande déplace le message jaune **Actualisation des données du Studio…** vers le coin inférieur droit rouge. Après le premier essai, l’utilisateur a précisé que la notification doit être très petite et collée au coin; la carte large de 380 px visible dans la capture actuelle masque trop la timeline.

## Capture et comparaison du code

La capture initiale utilisateur mesure 1518 × 858 px et montre l’état jaune et la zone rouge; une seconde capture montre la première notification, large et perturbante. Le code correspondant est `editing_studio_ui.rs` : `review_status_ui` reçoit l’erreur de lecture ou l’état pending. Les libellés concordent avec la source; les hash des builds ne sont pas visibles. Le MP4 joint n’était pas lisible depuis le chemin ScreenSketch (accès refusé); la correction suit les deux captures visibles.

## Maquettes de présentation

Les images de cette section sont des compositions déterministes pour comparer l’encombrement. Elles ne proviennent pas d’une capture du logiciel et ne constituent pas une preuve d’exécution.

![Notification pendant la lecture](proposal-pending.png)

![Notification d’erreur avec reprise](proposal-error-synthetic.png)

L’état d’erreur utilise un message synthétique pour exposer la place du bouton **Réessayer**. Les deux images sont des compositions déterministes, pas des captures d’application. La fiche des états, du comportement et des limites est dans [implementation-spec.md](implementation-spec.md).

## Captures réelles du logiciel

Ces deux captures viennent du binaire compilé `cb4bc3589e82d6152b3061d1c609fb1f0145a8b9c580dc43db04203190ca7974` (exécutable SHA‑256 `a1e6ad94dddfe42cf0b8174eb32ed699900125bc60f9e9f570d304a103e18817`). Elles ont été prises dans la vraie fenêtre avec `agent-control.mjs snapshot`; le reçu donne `scope: egui_framebuffer`, 1280 × 820 pixels et les empreintes ci-dessous. Les fichiers de ce dossier sont des copies byte-identiques des PNG natifs enregistrés sous `%USERPROFILE%\.track-content\TrackContent\Desktop\agent-snapshots` : `86de76c2cc6467fa60a2b8dcaa70435fd0beeaba705a0e32c6044469173057ff.png` et `5934c10bb2a9b3f75f100aac8572fb1a75250a6b375b7e3e8a966ae54f7fd880.png`.

### Vue Timeline

![Capture native du Studio en vue Timeline](captures/native-timeline.png)

SHA‑256 : `0b451e457cb4673e49aaca9d85c4064c90fe4c51f7c7052cebb03a13c2bbb034`.

### Vue Texte & audio

![Capture native du Studio en vue Texte et audio](captures/native-text-audio.png)

SHA‑256 : `ddfe8a14a60d0a1317f0ab0945039f6030f3821cad2e21c41c2d1b99eb459c65`.

L’actualisation s’était terminée au moment de ces deux captures : elles montrent donc le vrai binaire et deux vues réelles, mais **pas** la pastille pendant son état d’attente. Cet état bref n’a pas encore été capturé dans une frame native.

## Correction demandée

Utiliser une `egui::Area` au premier plan et dans le viewport du Studio, collée à 4 points du coin inférieur droit. Laisser egui dimensionner la pastille depuis son contenu, sans largeur fixe. Afficher **Actualisation…** avec le spinner; conserver le libellé complet au survol. En erreur, afficher **Erreur** et **Réessayer**, avec le diagnostic au survol. Ne réserver aucune hauteur dans le layout. La pastille d’attente laisse passer les clics.

## Critique de conception

- La pastille reste attachée au coin inférieur droit du Studio, distincte du panneau droit et du dock.
- Sa largeur suit son contenu court; elle recouvre seulement une petite zone au coin de la timeline. Le statut complet reste accessible au survol.
- Le chargement laisse passer les clics; l’état d’erreur ne capte que la petite zone de sa pastille et conserve le bouton de reprise.
- Les maquettes ne prouvent ni le timing d’egui, ni le focus clavier, ni le rendu/DPI d’une build native.

## Validation

La revue source confirme la couche `Foreground`, l’ancrage dans le viewport du Studio, l’absence d’allocation dans le flux et le maintien de **Réessayer**. Le build `Build-AgentUpdate.mjs` a réussi et publié le bundle ci-dessus; l’ordonnanceur a utilisé un seuil temporaire local de 7 168 Mio libres pour admettre l’estimation de 3 072 Mio. `rustfmt --check` et `git diff --check` passent. Aucun test n’a été lancé. La présence et la disparition de la pastille dans une capture native pendant l’état d’attente restent à qualifier.
