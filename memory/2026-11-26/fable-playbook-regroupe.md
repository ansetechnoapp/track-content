# Montage Fable regroupé dans le Studio

Les sept manifestes de scène exposaient chacun une carte. Le playbook de 24 s décrivait un ordre de montage mais le Studio lisait uniquement les manifestes individuels.

Le playbook `fable-5-2-reel-playbook` assemble sept scènes de 4 s. Le catalogue présente une seule entrée et garde les clips sources accessibles comme briques. L’insertion crée une instance repliée sur cinq pistes réutilisées. Les paramètres sont identifiés par section et un autre changement de paramètre conserve la retouche directe d’un calque texte. L’invite et le mot principal de la fenêtre de code sont des textes natifs.

Le premier essai de compilation du playbook a repéré une taille de police et une hauteur de ligne de 1 px sur le cadre de la fenêtre. Le manifeste de scène impose un minimum de 8 px, même pour un cadre vide. Les deux valeurs ont été corrigées dans le manifeste. Une scène requise indisponible laisse les autres scènes disponibles dans le catalogue.

Après correction du manifeste, les 63 tests Rust ciblés `template` et les cinq tests Node de la fabrique passent. Le test de montage valide les deux ratios, le groupe, les images clés et la réouverture après modification du texte. Le build de diagnostic montre une seule carte Fable dans le catalogue de la fixture. Un contrôle CLI dans un profil temporaire retrouve le montage en recherchant « css wave », crée une seule instance de 37 calques et relit les 28 champs texte remplacés en 9:16 et en 16:9. Le pilote de 28 s condense la référence de 47,55 s. La comparaison image et son avec la référence reste ouverte.
