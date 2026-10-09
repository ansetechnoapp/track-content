# V5.1 · Workspaces audités

Cette itération corrige les écarts relevés en comparant le code natif, les captures du build courant et les premières images v5. Les brouillons v5 restent conservés; cette passe n’en écrase aucun.

## Écran repris

![Voix · workflows séparés · fixture de diagnostic active](native/voice-active-fixture.png)

![Vectorize · projet lié synthétique · aucune image sélectionnée](native/vectorize-active-fixture.png)

- [Spécification et comparaison source/capture](implementation-notes.md)
- [Générateur déterministe](generate_audited_workspaces_v51.py)
- [Image source du build courant · Voix](../observations/build-current/module-voice-active-fixture.png)
- [Image source du build courant · Vectorize](../observations/build-current/module-vectorize-active-fixture.png)

La capture Voix est une fixture synthétique active avec texte vide, aucune prise locale et registre de décisions en chargement. L’image de proposition conserve les options et gardes de cette fixture. La page est recomposée en deux workflows lisibles : nettoyage local, puis narration TTS. Le formulaire de narration expose ses sélecteurs, six réglages et deux actions dans le même espace de travail.

La capture Vectorize montre le projet et sa liaison synthétiques valides, la lecture CapCut pas encore lancée et aucune image sélectionnée. Les boutons du registre sont actifs pour choisir une action et ouvrir son formulaire; les commandes de précontrôle et de lancement du formulaire restent soumises aux gardes. Cette variante complète la maquette v5 « sans projet »; les deux images représentent des états distincts, pas une divergence du code.

## Statut

**Proposition vérifiée sur le contenu, pas encore approuvée pour l’implémentation.** Le rendu est déterministe à 1600 × 1000. Les pages métier React `/tools` restent hors de la refonte, conformément à la demande explicite de l’utilisateur. Le shell natif « Outils web », la WebView locale et ses docks restent dans le périmètre natif.
