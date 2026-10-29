# Panneau Médias près de l’aperçu — 29 octobre 2026

**Statut :** présentation implémentée et auditée sur le source courant; captures diagnostiques post-build disponibles ci-dessous.

La demande porte sur la présentation du panneau gauche de **Montage vidéo**, juste à côté de **APERÇU DU MONTAGE**. La capture utilisateur est conservée à sa taille d’origine dans [mockup/target-panel-reference.png](mockup/target-panel-reference.png). Elle constitue la cible visuelle exacte pour ce panneau.

La spécification [implementation-spec.md](implementation-spec.md) liste les libellés, dimensions, couleurs et comportements à conserver. La barre supérieure reçoit le sélecteur de composition déjà présent afin que le panneau commence par les onglets de la référence; le sélecteur garde sa fonction.

![Mockup de contexte avec le panneau demandé](mockup/page-context.png)

Cette composition de contexte reprend la maquette V3 existante pour le shell et les régions voisines, puis remplace uniquement le bac gauche par la capture demandée. Seule cette région constitue l’intention approuvée de la présente demande; l’image V3 de fond n’approuve pas le reste de cette proposition. Le panneau de 422 px a été ramené à 420 px pour s’aligner sur la colonne de contexte.

## Baseline source avant modification

La capture [source-1280x820.png](baseline/source-1280x820.png) a été produite avant cette implémentation par le binaire diagnostique `track-content-desktop-agent-update.exe` (SHA-256 `E000CB10B7F756E58992534D45920520FE522519CAAD84D9630D47DCA92BFF29`), construit le 29 octobre à 12:59 depuis l’état local du dépôt au commit `08689d01b78718cb1d0d2e8932d279e3f37f9cc4`. L’image PNG a pour SHA-256 `5764E8ACB07A7AA172F5C52CE73A4EEC9B71AE9639EF61AC3B0DCD5DF85330A6`.

Cette surface est une fixture diagnostique synthétique : plusieurs ressources fictives apparaissent dans le bac et leurs vignettes sont des espaces réservés. Elle confirme la disposition du panneau dans l’application, pas le média réel du projet Mirinda. La fenêtre live observée avant changement affichait ce projet et le statut **Enregistré**, mais provenait d’un exécutable plus ancien que l’état source décrit ici. Le profil du diagnostic est isolé sous `%TEMP%`.

Une vérification trop tôt a précédé l’écriture asynchrone d’un PNG de diagnostic; le fichier s’est terminé quelques secondes plus tard. Les captures finales ont été attendues jusqu’à ce que l’écriture soit terminée et le fichier libéré.

Le premier rendu de la composition a échoué parce que Sharp avait reçu une URL `file:` au lieu d’un chemin système. Le script [compose-context-mockup.mjs](compose-context-mockup.mjs) convertit désormais les URL avec `fileURLToPath`; le PNG régénéré a été inspecté.

La vue complète reste dans le périmètre de la page **Studio de montage**, mais le reste de sa présentation n’est pas redessiné dans cette demande.

## Audit final — 29 octobre 2026

Le panneau demandé est implémenté dans `editing_studio_composition_ui.rs`. L’audit a révélé un défaut d’accès au sélecteur de composition lorsque la barre de navigation n’est pas fusionnée : le nouveau panneau supprimait alors l’ancien contrôle sans conserver le ComboBox dans l’en-tête. La condition a été corrigée pour garder le sélecteur interactif dans toute vue large **Montage vidéo**, fusionnée ou non. Les variantes compactes et **Timeline de composition** gardent leur placement.

Le build courant `target/debug/track-content-desktop.exe` a été produit après le dernier changement du source (source : 13:57:54; binaire : 13:58:23, heure locale), avec 60 avertissements Rust et aucune erreur. SHA-256 du binaire : `57A3509E2F43B054AE73C2AFF190B809671BECDAD6B3353D3C6C8DC73B420DE3`.

Captures framebuffer diagnostiques post-build : [1280 × 820](postbuild/audit-1280x820.png), SHA-256 `4107D2394E889B7042443041199D2C3BD0EB41BDAE61B58B6031DF3388F58818`; [1920 × 1080](postbuild/audit-1920x1080.png), SHA-256 `66E8043D9CA1FB2631806DAB39FBE0CA347F8FDEF7522AA0C731ECD2F2B930D3`. Elles montrent les onglets, le soulignement, l’en-tête et le bouton d’import au bord du panneau, placé à gauche de l’aperçu.

La fixture post-build montre trois cartes synthétiques (vidéo, image et audio) avec des vignettes de remplacement, alors que la capture de référence montre une seule carte vidéo avec sa vignette réelle. Cette différence concerne le contenu de démonstration : les cartes réelles continuent de suivre les médias de la composition. La fenêtre native observée pendant l’audit utilise toujours un ancien exécutable `agent-updates`; elle n’a pas été manipulée et n’est pas présentée comme preuve du build courant. Les manifests de capture confirment que les profils synthétiques n’ont créé aucun plan ni décision utilisateur. Aucun test automatisé n’a été lancé. `rustfmt --check` et `git diff --check` passent.
