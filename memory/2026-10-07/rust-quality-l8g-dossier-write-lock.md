# L8g — Verrou partagé des écritures Dossiers

État mis à jour le 8 octobre 2026 lors de la fermeture de cette session.

## Contexte

Le lot L8f avait isolé la gestion du verrou de création Dossiers : le verrou précédent reposait sur la création d’un fichier sentinelle, puis sa suppression best-effort dans `Drop`. L’analyse a aussi trouvé des mutations concurrentes hors du flux de création : l’import appliqué modifie les documents, artefacts, `Index.md` et son reçu; la sauvegarde des notes utilisateur écrit dans la racine; l’export peut lui aussi viser cette racine. Le verrou limité à la création ne sérialisait donc pas ces opérations.

## Cause confirmée

`Drop::drop` ne peut pas retourner d’erreur. Supprimer silencieusement le fichier ne disait pas si le nettoyage avait réussi. En outre, la suppression d’un fichier sentinelle après usage n’est pas une exclusion sûre : un autre processus peut déjà avoir ouvert l’ancien inode pendant qu’un suivant recrée le chemin, créant deux verrous indépendants. L’import et les autres écritures ne prenaient pas tous le même verrou, ce qui permettait des chevauchements de mutations.

## Résolution

- `dossier_write_lock_path` canonicalise le registre Dossiers, calcule le SHA-256 de son chemin et crée un fichier distinct sous `local_app_data_root/locks/dossiers/dossier-write-{sha256}.lock`. Deux chemins alias du même registre aboutissent ainsi au même verrou; des racines distinctes ne se bloquent pas mutuellement. Le registre canonique reste sans fichier de contrôle.
- `DossierWriteLock` ouvre ce fichier sous le profil avec accès lecture/écriture, `.create(true)` et `.truncate(false)` explicite, vérifie le registre et les répertoires de verrou, puis appelle `File::try_lock`.
- Le fichier verrou reste en place. Le handle vivant porte l’exclusion et sa fermeture libère le verrou OS; aucun `remove_file` de fin d’opération ne peut masquer une erreur ni créer une course de remplacement.
- `WouldBlock` est rendu comme une erreur de contention compréhensible; les autres erreurs conservent leur chemin et leur cause.
- Création, import appliqué, sauvegarde des notes et export dont le parent canonique se trouve dans la racine passent par le même garde backend. L’interface désactive également les actions d’écriture disponibles pendant un import; le verrou backend reste l’autorité face aux appelants concurrents.
- Les anciens fichiers `.dossier-create.lock` ne sont pas utilisés ni supprimés automatiquement. Le fichier permanent sous `local_app_data_root/locks/dossiers/` est attendu et sa seule présence n’indique pas qu’une opération est active.

## Pratiques générales et décisions du projet

**Pratique générale :** une opération de verrouillage inter-processus doit couvrir toute la section critique et tous les écrivains coopérants doivent utiliser le même protocole. Distinguer la contention des autres erreurs d’E/S. `Drop` est utile pour la libération automatique des ressources, mais ne peut pas rapporter un résultat; un protocole qui dépend d’un nettoyage de fichier explicite ne doit pas ignorer silencieusement cet échec. Les verrous de fichier peuvent être advisory ou dépendre du système de fichiers et ne protègent pas les écrivains qui les ignorent.

**Décision Track Content :** pour chaque racine Dossiers, le handle du fichier de verrou sous `local_app_data_root/locks/dossiers/` porte le verrou OS; son suffixe SHA-256 dérive du chemin canonique, le fichier n’est jamais supprimé pendant le fonctionnement normal et chaque mutation applicative connue partage `with_dossier_write_lock`. Les exports dont le dossier parent canonique reste sous la racine sont sérialisés; les destinations externes n’occupent pas le registre Dossiers et ne prennent pas ce verrou. Les actions GUI sont désactivées pendant l’import pour réduire les refus visibles, sans remplacer le contrôle backend. Cette portée ne constitue pas un verrouillage de documents par éditeurs externes.

Le choix de garder un fichier permanent plutôt qu’un `create_new(true)` jetable évite la course de remplacement d’inode; `.truncate(false)` documente la préservation du contenu lors d’une réouverture. La racine est hachée afin de séparer les registres tout en partageant le verrou entre leurs chemins canoniques identiques.

Sources consultées :

- [`std::fs::File` — `try_lock`, durée de vie du verrou et plateformes](https://doc.rust-lang.org/std/fs/struct.File.html) : API stable depuis Rust 1.89; fermeture du handle pour libérer le verrou; restrictions et comportements dépendant de la plateforme.
- [`std::fs::TryLockError`](https://doc.rust-lang.org/std/fs/enum.TryLockError.html) : distinction explicite de la contention (`WouldBlock`) et des erreurs d’acquisition.
- [`OpenOptions::create`, `create_new` et `truncate`](https://doc.rust-lang.org/std/fs/struct.OpenOptions.html) : création ou réouverture d’un sentinelle permanent sans troncature; `create_new` n’est pas adapté quand les opérations doivent rouvrir le même fichier.
- [`std::fs` — TOCTOU](https://doc.rust-lang.org/std/fs/index.html#time-of-check-to-time-of-use-toctou) : une vérification `symlink_metadata` avant ouverture n’empêche pas le chemin de changer entre les deux opérations.
- [`std::ops::Drop`](https://doc.rust-lang.org/std/ops/trait.Drop.html) et [Rust Reference — destructeurs](https://doc.rust-lang.org/reference/destructors.html) : contrainte du trait qui ne fournit pas de résultat de libération.
- Jon Gjengset, *Rust for Rustaceans*, chapitre sur les destructeurs faillibles : garder `Drop` comme filet de sécurité et proposer un chemin explicite et faillible si l’appelant doit traiter une erreur de nettoyage. [Éditeur](https://www.oreilly.com/library/view/rust-for-rustaceans/9781098129828/).

## Validation

- Le test `dossier_write_lock_serializes_mutations_and_releases_on_error` passe seul (**1/1**) sur le binaire de tests compilé. Il vérifie le placement hors registre, l’identité du chemin via un alias canonique et la non-troncature du fichier permanent.
- La suite complète a été relancée avec `cargo test --offline --locked --jobs 2 --bin track-content-desktop -- --test-threads=2` : **267 réussis, 1 échec, 1 ignoré**. L’échec est `ui_theme::tests::density_configures_global_spacing` (attendu `[6, 5]`, obtenu `[8, 6]`); `ui_theme.rs` n’a pas été modifié dans L8g. La porte suite globale n’est donc pas validée.
- `cargo clippy --offline --locked --all-targets --jobs 2 --message-format=json`, sous le même ordonnanceur : code de sortie 0, zéro erreur, **358 diagnostics d’avertissement** tous targets; aucun diagnostic dans le nouveau code de verrouillage. Les diagnostics de `src/dossiers.rs` (lignes 690, 834, 1383, 1656) et `src/app/dossier_ui.rs` (lignes 25, 118, 356) concernent d’autres blocs.
- `rustfmt --edition 2024 --config skip_children=true --check` passe sur `src/dossiers.rs`; `rustfmt --edition 2024 --check` passe sur `src/app/dossier_ui.rs`. `git diff --check` et `git diff --cached --check` ciblés passent sur ces fichiers.
- Les tests couvrent la contention et la réacquisition après une opération en erreur; ils vérifient aussi les refus d’import/création/notes en cas de verrou occupé et l’usage du même verrou pour un export interne.
- Cargo a tourné hors ligne; `Cargo.lock` est inchangé. Les tests utilisent des fixtures temporaires, sans base utilisateur, projet réel, WebView2 ou partage réseau.

## Limites et suite

Le verrou protège uniquement les processus qui utilisent le protocole, et son comportement dépend des garanties du système de fichiers; aucun partage réseau n’a été validé. Les éditeurs externes qui écrivent directement dans la racine ne sont pas coordonnés. Les lecteurs (`list`, `load`, aperçus et lectures d’index) ne prennent pas ce verrou : ils peuvent observer un état intermédiaire pendant l’import; L8g garantit la sérialisation des écrivains, pas un instantané cohérent pour les lecteurs. Une ancienne build utilise encore `.dossier-create.lock` et n’est pas coordonnée avec cette implémentation; fermer les anciennes instances avant d’ouvrir celle-ci. L’ouverture du fichier de verrou suit une vérification `symlink_metadata` préalable; un remplacement concurrent entre cette vérification et l’ouverture n’est pas exclu. Le fichier sous `local_app_data_root/locks/dossiers` persiste volontairement et sa seule présence ne représente pas un verrou tenu. **L8g reste en cours : les tests ciblés du verrou passent, mais le lot n’est pas déclaré terminé tant que l’échec de la suite globale n’a pas été examiné.** Le lot L13 n’a pas été commencé.
