use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn collect_paths(root: &Path, current: &Path, paths: &mut Vec<(String, PathBuf)>) {
    let entries = fs::read_dir(current)
        .unwrap_or_else(|error| panic!("Impossible de lire {} : {error}", current.display()));
    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("Entrée dist invalide : {error}"));
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .expect("Chemin dist hors de sa racine")
            .to_string_lossy()
            .replace('\\', "/");
        paths.push((relative, path.clone()));
        if path.is_dir() {
            collect_paths(root, &path, paths);
        }
    }
}

fn main() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR manquant"));
    let dist_dir = manifest_dir.join("resources/ui-v2/dist");
    if !dist_dir.join("index.html").is_file() {
        panic!(
            "resources/ui-v2/dist/index.html manquant : exécutez `pnpm --dir native/track-content-desktop/resources/ui-v2 build`."
        );
    }

    println!("cargo:rerun-if-changed=resources/ui-v2/dist");
    let mut paths = Vec::new();
    collect_paths(&dist_dir, &dist_dir, &mut paths);
    paths.sort_by(|left, right| left.0.cmp(&right.0));
    for (relative, _) in &paths {
        println!("cargo:rerun-if-changed=resources/ui-v2/dist/{relative}");
    }

    let mut assets = paths
        .iter()
        .filter(|(_, path)| path.is_file())
        .map(|(relative, _)| relative.clone())
        .collect::<Vec<_>>();
    assets.sort();

    let mut generated =
        String::from("pub(crate) const EMBEDDED_UI_ASSETS: &[(&str, &[u8])] = &[\n");
    for relative in assets {
        generated.push_str(&format!(
            "    (\"{relative}\", include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/resources/ui-v2/dist/{relative}\"))),\n"
        ));
    }
    generated.push_str("];\n");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR manquant"));
    fs::write(out_dir.join("embedded_ui_v2.rs"), generated)
        .expect("Impossible d'écrire embedded_ui_v2.rs");
}
