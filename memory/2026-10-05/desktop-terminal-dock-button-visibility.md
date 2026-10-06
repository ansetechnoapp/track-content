# Visibilité du choix de dock Terminal

## Contexte

Le 5 octobre 2026, correction de l’en-tête du terminal intégré de Track Content Desktop à partir de la capture fournie par l’utilisateur.

## Symptôme observé

Le choix « En bas » était visible dans le panneau Terminal, tandis que « À droite » semblait absent ou caché.

## Cause confirmée

Le bandeau Terminal a un fond bleu nuit. Les choix de position étaient des `selectable_label`; le choix inactif héritait de la couleur de texte sombre des contrôles inactifs du thème clair, ce qui le rendait presque invisible sur ce fond. Le choix actif recevait un fond de sélection, d’où la différence visible entre « En bas » et « À droite ».

## Résolution

Dans `native/track-content-desktop/src/terminal.rs`, les deux choix de dock sont désormais des boutons avec texte blanc, bordure et fond visibles. Le choix actif est bleu; le choix inactif garde un fond bleu ardoise. Des infobulles précisent l’action de chaque bouton.

## Prévention

Pour un contrôle sur une surface sombre, définir explicitement les couleurs du texte, du fond et de la bordure des états actif et inactif; ne pas dépendre des couleurs globales du thème clair.

## Validation

`rustfmt --edition 2024 native/track-content-desktop/src/terminal.rs` a été exécuté. Compilation, tests automatisés et observation de la fenêtre Desktop après la correction n’ont pas été exécutés.

## Limites / risques

La capture fournie précède cette modification; la visibilité doit encore être observée dans une fenêtre Desktop reconstruite pour confirmer le rendu réel.
