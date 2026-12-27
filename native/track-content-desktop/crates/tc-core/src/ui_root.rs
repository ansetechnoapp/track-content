/// Racine de l'interface : `frontend/desktop-ui` à la racine du dépôt, sinon
/// `resources/ui-v2` dans le dossier Desktop (checkouts antérieurs au déplacement).
/// Ce fichier ne dépend que de `std` : `build.rs` l'utilise aussi.
pub fn ui_root(desktop_root: &std::path::Path) -> std::path::PathBuf {
    if let Some(repository) = desktop_root.ancestors().nth(2) {
        let moved = repository.join("frontend").join("desktop-ui");
        if moved.join("package.json").is_file() {
            return moved;
        }
    }
    desktop_root.join("resources").join("ui-v2")
}
