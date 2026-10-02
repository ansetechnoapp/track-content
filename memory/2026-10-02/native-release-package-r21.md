# Paquet Windows Track Content Desktop r21

## Faits observés

Le 2 octobre 2026, le snapshot r21 a été assemblé après mise à jour des statuts natifs qui ne reflétaient pas les tests du paquet r20. Les autres scripts et le runtime restent identiques; le binaire est recompilé depuis les sources Rust actuelles.

## Résultat

- ZIP : `native/track-content-desktop/dist-native-20261002-r21/TrackContentDesktop-0.1.0.zip`, 681 280 285 octets, SHA-256 `743DF3C8594DD0ED21F65D2B8D36474BABE2752610834A8FE6AD6F9B9D2C2752`.
- 7-Zip : `Everything is Ok`, 47 602 fichiers, 4 296 dossiers, 1 904 846 442 octets décompressés.
- Manifeste : 33 fichiers critiques, dont `capcut-compilation-native-runner.mjs` et `capcut-compilation-service.mjs`.
- Rust : 115 tests réussis, 0 échec, 1 test ignoré (fixture locale opt-in).
- Smoke hors dépôt : GUI/SQLite initialisés, CLI 18 modules/2 pages stickman/83 scripts, Comparaison et Compilation testées depuis les fichiers empaquetés, autres fixtures CapCut, export stickman/FFmpeg, précontrôle HyperFrames hors réseau et données conservées après désinstallation.
- Installateur : raccourci, mise à jour, rejet d’un paquet altéré et désinstallation vérifiés sans suppression des données.

## Prévention et limites

Les statuts natifs distinguent désormais l’installation et les tests synthétiques des flux GUI et des essais sur copie réelle encore nécessaires. Le smoke ne constitue pas une validation visuelle. Aucun brouillon utilisateur n’a été ouvert ou modifié. Aucun chiffre de durée de compilation n’est conservé, car la mesure requise par le gestionnaire de scripts ne couvre pas ce lancement direct du packager.
