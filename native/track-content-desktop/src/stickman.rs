use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};

pub struct Pose {
    pub index: u8,
    pub time: &'static str,
    pub name: &'static str,
    pub prompt: &'static str,
    pub png: &'static [u8],
}

pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub accent: [u8; 3],
    pub accessory: &'static str,
    pub prompt_accent: &'static str,
}

pub const MASTER_PROMPT: &str = r#"Vidéo verticale 9:16 de 5,00 secondes, plan unique de profil, un seul stickman adulte clairement identifiable, proportions et longueurs des membres constantes. Décor clair, sol horizontal fixe, une seule peau de banane jaune posée devant lui. De 0,00 à 0,80 s : posture debout à gauche, poids sur la jambe droite, genoux légèrement fléchis, bras détendus. De 0,80 à 2,30 s : accélération vers la droite avec appuis alternés crédibles, poussée du pied arrière, phase de suspension courte, balancement opposé des bras et rotation naturelle du bassin. De 2,30 à 3,00 s : le pied avant touche la peau de banane et glisse ; le bassin conserve son inertie tandis que le torse tente de compenser. De 3,00 à 4,10 s : perte d’équilibre progressive, torse en arrière, bras écartés, bassin en avant, rotation continue du corps et chute soumise à la gravité. De 4,10 à 5,00 s : impact au sol, amortissement par les bras et le haut du corps, rebond limité des jambes puis stabilisation. Caméra latérale avec suivi doux et léger zoom arrière uniquement pour garder tous les membres dans le cadre. Continuité stricte entre toutes les images, contacts pieds-sol lisibles, vitesse et inertie cohérentes. Interdits : morphing, membre supplémentaire ou manquant, articulation cassée, changement de proportions, téléportation, glissement des pieds avant le contact, coupe, mouvement brusque de caméra, nouveau personnage ou objet, changement de décor ou vêtement, texte parasite, logo, visage ou mains déformés."#;

const REUSE_PROMPT_TEMPLATE: &str = r#"Personnage stickman original du projet : silhouette noire compacte et arrondie, tête ronde crème bordée de noir, cheveux en trois petites mèches, yeux ovales très lisibles, sourcils expressifs et bouche capable de sourire, s’inquiéter ou réagir à l’impact. Bras et jambes épais avec extrémités arrondies, mains simplifiées à trois doigts, pieds ovales qui gardent le contact avec le sol. Ajouter un seul accent graphique constant selon le preset choisi : {accent}. Conserver exactement les proportions, la forme de la tête, l’épaisseur des membres, les couleurs et l’accessoire pendant toute la scène. Le mouvement doit venir des données mocap ou des poses clés, jamais d’un morphing libre."#;

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "signature",
        label: "Signature jaune",
        description: "Silhouette noire, visage expressif, mains lisibles et foulard jaune.",
        accent: [255, 201, 40],
        accessory: "Foulard",
        prompt_accent: "foulard jaune signature",
    },
    Preset {
        id: "ink",
        label: "Encre pure",
        description: "Version sobre et presque monochrome pour les scènes pédagogiques.",
        accent: [246, 241, 232],
        accessory: "Aucun",
        prompt_accent: "aucun accessoire encre pure",
    },
    Preset {
        id: "business",
        label: "Mini-business",
        description: "Même mouvement, avec une cravate rouge pour les histoires de travail.",
        accent: [255, 93, 93],
        accessory: "Cravate",
        prompt_accent: "cravate rouge mini-business",
    },
];

pub fn reuse_prompt(preset_index: usize) -> String {
    let preset = &PRESETS[preset_index.min(PRESETS.len() - 1)];
    REUSE_PROMPT_TEMPLATE.replace("{accent}", preset.prompt_accent)
}

pub const POSES: &[Pose] = &[
    Pose {
        index: 1,
        time: "0,00 s",
        name: "Mise en place",
        prompt: "De profil, le personnage reste debout à gauche du cadre, poids surtout sur la jambe droite, genoux légèrement fléchis et bras détendus.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-01.png"),
    },
    Pose {
        index: 2,
        time: "0,60 s",
        name: "Anticipation",
        prompt: "Le bassin descend subtilement, les genoux absorbent le poids et le torse prépare le départ sans glissement des pieds au sol.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-02.png"),
    },
    Pose {
        index: 3,
        time: "1,20 s",
        name: "Départ",
        prompt: "La jambe avant se lève, la jambe d’appui pousse au sol et les bras commencent un contre-balancement naturel.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-03.png"),
    },
    Pose {
        index: 4,
        time: "1,80 s",
        name: "Accélération",
        prompt: "La foulée s’allonge vers la droite ; le pied arrière quitte le sol après la poussée et les épaules restent opposées au bassin.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-04.png"),
    },
    Pose {
        index: 5,
        time: "2,40 s",
        name: "Contact",
        prompt: "Le pied avant atteint la peau de banane ; le bassin poursuit sa vitesse tandis que le pied perd son adhérence.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-05.png"),
    },
    Pose {
        index: 6,
        time: "3,00 s",
        name: "Déséquilibre",
        prompt: "Le bassin part en avant, le torse bascule en arrière et les deux bras s’écartent rapidement pour tenter de rétablir l’équilibre.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-06.png"),
    },
    Pose {
        index: 7,
        time: "3,60 s",
        name: "Chute",
        prompt: "Le corps pivote autour du bassin ; une jambe monte, l’autre se replie, et la tête suit la rotation du torse sans se détacher.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-07.png"),
    },
    Pose {
        index: 8,
        time: "4,20 s",
        name: "Impact",
        prompt: "Le haut du corps rencontre le sol, les bras amortissent partiellement l’impact et les jambes continuent par inertie vers le haut.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-08.png"),
    },
    Pose {
        index: 9,
        time: "4,97 s",
        name: "Immobilisation",
        prompt: "Après un petit rebond, le personnage reste au sol ; les membres se stabilisent et la peau de banane s’arrête à proximité.",
        png: include_bytes!("../../../public/demos/stickman-mocap-5s-poses/pose-09.png"),
    },
];

pub const MANIFEST_JSON: &[u8] = include_bytes!("../../../public/demos/stickman-mocap-5s.json");

pub fn demo_video() -> Result<Vec<u8>, String> {
    crate::demo_media::read_video("stickman-mocap-5s.mp4")
}

pub fn export_bundle(root: &Path) -> Result<Vec<String>, String> {
    let demo_mp4 = demo_video()?;
    let mut bundle_hasher = Sha256::new();
    bundle_hasher.update(MANIFEST_JSON);
    bundle_hasher.update(&demo_mp4);
    for pose in POSES {
        bundle_hasher.update(pose.png);
    }
    let bundle_hash = format!("{:x}", bundle_hasher.finalize());
    let bundle_root = root.join(format!("stickman-mocap-5s-{}", &bundle_hash[..12]));
    let pose_dir = bundle_root.join("stickman-mocap-5s-poses");
    fs::create_dir_all(&pose_dir)
        .map_err(|error| format!("Impossible de préparer le dossier d’export : {error}"))?;
    let mut paths = Vec::with_capacity(11);
    paths.push(write_immutable(
        &bundle_root,
        "stickman-mocap-5s.json",
        MANIFEST_JSON,
    )?);
    paths.push(write_immutable(
        &bundle_root,
        "stickman-mocap-5s.mp4",
        &demo_mp4,
    )?);
    for pose in POSES {
        paths.push(write_immutable(
            &pose_dir,
            &format!("pose-{:02}.png", pose.index),
            pose.png,
        )?);
    }
    Ok(paths)
}

pub fn export_manifest(root: &Path) -> Result<String, String> {
    write_immutable(root, "stickman-mocap-5s.json", MANIFEST_JSON)
}

pub fn export_video(root: &Path) -> Result<String, String> {
    let demo_mp4 = demo_video()?;
    write_immutable(root, "stickman-mocap-5s.mp4", &demo_mp4)
}

pub fn export_pose(root: &Path, pose_index: u8) -> Result<String, String> {
    let pose = POSES
        .iter()
        .find(|pose| pose.index == pose_index)
        .ok_or_else(|| format!("Pose inconnue : {pose_index}."))?;
    let pose_dir = root.join("stickman-mocap-5s-poses");
    write_immutable(&pose_dir, &format!("pose-{:02}.png", pose.index), pose.png)
}

/// Export into a new file, or reuse an existing file only when its bytes match.
/// A conflicting user file is preserved and the resource is written under a
/// SHA-256-suffixed name instead.
pub(crate) fn write_immutable(
    root: &Path,
    filename: &str,
    contents: &[u8],
) -> Result<String, String> {
    fs::create_dir_all(root)
        .map_err(|error| format!("Impossible de préparer l’export : {error}"))?;
    let preferred = root.join(filename);
    if write_new_or_match(&preferred, contents)? {
        return Ok(preferred.display().to_string());
    }

    let hash = format!("{:x}", Sha256::digest(contents));
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("resource");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    let versioned = root.join(format!("{stem}-{hash}{extension}"));
    if write_new_or_match(&versioned, contents)? {
        return Ok(versioned.display().to_string());
    }
    Err(format!(
        "Le fichier versionné existe déjà avec un contenu différent : {}",
        versioned.display()
    ))
}

/// Returns true when the file was created or already contained these exact bytes.
fn write_new_or_match(path: &Path, contents: &[u8]) -> Result<bool, String> {
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => {
            if let Err(error) = file.write_all(contents).and_then(|_| file.sync_all()) {
                drop(file);
                let _ = fs::remove_file(path);
                return Err(format!(
                    "Impossible d’écrire l’export {} : {error}",
                    path.display()
                ));
            }
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let existing = fs::read(path).map_err(|read_error| {
                format!(
                    "Impossible de vérifier l’export existant {} : {read_error}",
                    path.display()
                )
            })?;
            Ok(existing == contents)
        }
        Err(error) => Err(format!(
            "Impossible de créer l’export {} : {error}",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stickman_pages_keep_all_copyable_prompts_and_assets() {
        assert_eq!(POSES.len(), 9);
        assert_eq!(PRESETS.len(), 3);
        assert!(MASTER_PROMPT.contains("Interdits"));
        assert!(reuse_prompt(0).contains("foulard jaune signature"));
        assert!(reuse_prompt(1).contains("aucun accessoire encre pure"));
        assert!(reuse_prompt(2).contains("cravate rouge mini-business"));
        if let Ok(video) = demo_video() {
            assert!(video.starts_with(b"\x00\x00\x00"));
        }
        assert!(MANIFEST_JSON.starts_with(b"{"));
        assert!(POSES.iter().all(|pose| pose.png.starts_with(b"\x89PNG")));
        assert!(
            POSES
                .iter()
                .all(|pose| image::load_from_memory(pose.png).is_ok())
        );
    }

    #[test]
    fn exports_all_embedded_stickman_files() {
        let root =
            std::env::temp_dir().join(format!("track-content-stickman-{}", uuid::Uuid::new_v4()));
        let Ok(expected_video) = demo_video() else {
            assert!(export_bundle(&root).is_err());
            return;
        };
        let paths = export_bundle(&root).unwrap();
        assert_eq!(paths.len(), 11);
        assert!(paths[0].contains("stickman-mocap-5s-"));
        assert_eq!(fs::read(&paths[0]).unwrap(), MANIFEST_JSON);
        assert_eq!(fs::read(&paths[1]).unwrap(), expected_video);
        for pose in POSES {
            assert_eq!(
                fs::read(&paths[usize::from(pose.index) + 1]).unwrap(),
                pose.png
            );
        }
        assert_eq!(
            export_bundle(&root).unwrap(),
            paths,
            "un nouvel export identique réutilise son bundle immuable"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn individual_exports_preserve_conflicting_files_and_reuse_the_versioned_copy() {
        let root = std::env::temp_dir().join(format!(
            "track-content-stickman-conflict-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let original = root.join("stickman-mocap-5s.mp4");
        fs::write(&original, b"existing user file").unwrap();

        let Ok(expected_video) = demo_video() else {
            assert!(export_video(&root).is_err());
            assert_eq!(fs::read(&original).unwrap(), b"existing user file");
            fs::remove_dir_all(root).unwrap();
            return;
        };

        let exported = export_video(&root).unwrap();
        assert_ne!(Path::new(&exported), original);
        assert!(exported.contains("stickman-mocap-5s-"));
        assert_eq!(fs::read(&original).unwrap(), b"existing user file");
        assert_eq!(fs::read(&exported).unwrap(), expected_video);
        assert_eq!(export_video(&root).unwrap(), exported);

        fs::remove_dir_all(root).unwrap();
    }
}
