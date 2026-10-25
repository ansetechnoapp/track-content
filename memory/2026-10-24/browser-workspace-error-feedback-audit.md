# Audit du pied d’erreur partagé et du runtime CEF — 24 octobre 2026

## Contexte

L’utilisateur a précisé que le Navigateur possède déjà un panneau d’erreur en bas, fermable, et que les erreurs Outils/HyperFrames doivent le réutiliser. L’audit s’est concentré sur ce flux, le runtime CEF source et les validations Desktop.

## Défauts établis et corrections

- Le bouton **Réessayer** était calculé à partir de toute erreur visible. Une erreur Outils ou HyperFrames pouvait donc déclencher une relance Navigateur/Flow. Le panneau associe maintenant cette action uniquement à une erreur Flow visible que le retry sait reprendre.
- Outils et HyperFrames copiaient leurs erreurs dans une liste de chaînes sans provenance ni retrait à la résolution. Le modèle sépare maintenant les notifications d’événements des erreurs d’état actives. Les notifications restent jusqu’à **Fermer**; les états actifs se retirent au rétablissement, et une nouvelle occurrence redevient visible. Les lignes affichent leur surface source. L’état de session Tools et l’erreur de workspace HyperFrames sont synchronisés à chaque cycle, même quand l’utilisateur est dans une autre surface.
- Le dismiss était indexé seulement par texte. Deux surfaces avec le même message pouvaient se confondre, et une nouvelle occurrence pouvait rester masquée. Les clés incluent maintenant la source et l’état; fermer un événement le retire, et les erreurs d’état gardent leur masque uniquement tant qu’elles restent actives.
- Le test de sauvegarde Studio attendait une ancienne sous-chaîne (« pas encore » manquait); son assertion est alignée sur le message courant. La fixture du test `tool_catalog` oubliait `audio.voice-transform`, pourtant présent dans le catalogue et le registre courant; l’identifiant a été ajouté à la fixture. Ces deux corrections ne modifient pas le comportement métier.

## Runtime CEF

Le manifeste de développement canonique `native/track-content-desktop/runtime/cef/154.0.34/runtime.json` annonçait le protocole **5**, alors que le binaire source attend le protocole **6**. Le bundle pointé par `latest.json` embarquait déjà le runtime protocole 6 avec les codecs H.264/AAC; vérifier `latest.json` seul ne suffisait donc pas à valider la source de développement. La cause confirmée est un décalage entre le runtime source et celui du bundle. Le chemin exact sélectionné par le constructeur lors du précédent bundle n’a pas été établi.

Avant le remplacement, le processus Desktop PID 10916 a été observé sans helper CEF chargé; quelques minutes plus tard, le PID avait disparu sans action de fermeture ou de relance de l’agent. Une lecture ultérieure n’a trouvé aucune instance Desktop ou helper CEF. L’ancien runtime protocole 5 a été conservé à `native/track-content-desktop/runtime/cef/154.0.34-protocol5-archive-2026-10-24`; le runtime protocole 6 avec codecs a été installé au chemin canonique. Les trois empreintes du helper, de la DLL cliente et de `libcef.dll` concordent avec les manifestes source et bundle.

Le bundle de diagnostic `8dd9b8b9b1a810df273e5803bd7ec8b1d9783b595828103df19676d2a9135bf2` est maintenant référencé par `latest.json`. Son protocole de bundle reste **5**; son runtime CEF est au protocole **6**. SHA-256 de l’exécutable : `c5cc92cef7ba1a4e80e90bd3c1020ee21fb4c3083a2b4e0ecb1f176aa5f1ea5c`. SHA-256 du manifeste runtime : `fea97cb518553bb9b1267ed7a5a245a3fe49dddd800e5379b5b6b0546a1aad7d`.

## Validation et limites

- Suite Desktop complète : **471 réussis, 0 échec, 2 ignorés sur 473**. Elle comprend les tests source, dismiss, nouvelle occurrence et restriction du bouton de reprise.
- `Build-AgentUpdate.mjs --diagnostics` a réussi et publié le bundle ci-dessus. Les empreintes de `latest.json`, `bundle.json`, `runtime.json`, de l’exécutable, du helper CEF, de la DLL cliente et de `libcef.dll` ont été contrôlées.
- La suite du composant CEF Release validée précédemment passe **15/15**; elle n’a pas été rejouée après ces changements Desktop, qui ne modifient pas le code CEF.
- Le raccourci Windows n’a pas été activé. Aucune fenêtre n’a été lancée ou qualifiée avec le nouveau bundle; le comportement visuel en fenêtre reste donc à vérifier.

## Prévention

Après un changement de protocole, vérifier séparément le manifeste runtime source de développement et le manifeste du runtime dans le bundle publié, puis comparer les trois empreintes CEF. La présence d’un bundle cohérent dans `latest.json` ne prouve pas que `runtime/cef/154.0.34` est synchronisé.
