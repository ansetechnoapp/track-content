//! Couleur des plans rendus par FFmpeg : la même équation que le shader de l'aperçu, en LUT 3D.
//!
//! Le vignettage dépend de la position : il n'a pas sa place dans une LUT, la page le dessine.
use super::super::composition::{Composition, CompositionClipEffectKind};
use super::super::visual_fx_ir::{ColorGradeSpec, evaluate_effective_grade_at_time};
use std::fmt::Write as _;

const LUT_SIZE: usize = 33;
const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// Opération colorimétrique, dans l'ordre où l'aperçu l'applique : filtres CSS puis étalonnage.
#[derive(Clone, Debug, PartialEq)]
pub enum ColorStep {
    Contrast(f64),
    Saturate(f64),
    Grayscale(f64),
    Sepia(f64),
    Grade(ColorGradeSpec),
}

/// Les filtres CSS de l'aperçu sont écrits avec deux décimales ; la LUT garde le même arrondi.
fn css(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// Étapes couleur d'un plan à l'instant donné ; vide quand l'image reste telle quelle.
pub fn color_steps(composition: &Composition, clip_id: &str, time_us: i64) -> Vec<ColorStep> {
    let mut steps = Vec::new();
    for effect in composition.clip_effects.get(clip_id).into_iter().flatten() {
        if !effect.enabled {
            continue;
        }
        let k = f64::from(effect.intensity.clamp(0.0, 1.0));
        match effect.kind {
            CompositionClipEffectKind::Grayscale => steps.push(ColorStep::Grayscale(css(k))),
            CompositionClipEffectKind::Sepia => steps.push(ColorStep::Sepia(css(k * 0.85))),
            CompositionClipEffectKind::ColorAdjust => {
                steps.push(ColorStep::Contrast(css(1.0 + k * 0.16)));
                steps.push(ColorStep::Saturate(css(1.0 + k * 0.18)));
            }
            CompositionClipEffectKind::GaussianBlur
            | CompositionClipEffectKind::DropShadow
            | CompositionClipEffectKind::Glow
            | CompositionClipEffectKind::Vignette => {}
        }
    }
    if composition.clip_visual_variations(clip_id).subtle_look {
        steps.push(ColorStep::Contrast(1.06));
        steps.push(ColorStep::Saturate(1.08));
    }
    if let Some(grade) = evaluate_effective_grade_at_time(composition, clip_id, time_us)
        && grade_changes_color(&grade)
    {
        steps.push(ColorStep::Grade(ColorGradeSpec {
            vignette: 0.0,
            lut_preset: None,
            ..grade
        }));
    }
    steps
}

fn grade_changes_color(grade: &ColorGradeSpec) -> bool {
    [
        grade.exposure,
        grade.contrast,
        grade.saturation,
        grade.temperature,
        grade.highlights,
        grade.shadows,
        grade.fade,
    ]
    .iter()
    .any(|value| value.abs() > 1e-4)
}

fn smoothstep(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn dot(color: [f64; 3], weights: [f64; 3]) -> f64 {
    color[0] * weights[0] + color[1] * weights[1] + color[2] * weights[2]
}

fn clamp(color: [f64; 3]) -> [f64; 3] {
    color.map(|channel| channel.clamp(0.0, 1.0))
}

/// Équation du shader `VISUAL_FX_WEBGL2_FRAGMENT_SHADER`, sans son vignettage.
pub fn apply_grade(source: [f64; 3], grade: &ColorGradeSpec) -> [f64; 3] {
    let gain = 2f64.powf(f64::from(grade.exposure));
    let contrast = 1.0 + f64::from(grade.contrast);
    let mut color = source.map(|channel| (channel * gain - 0.5) * contrast + 0.5);
    let temperature = f64::from(grade.temperature) * 0.08;
    color[0] += temperature;
    color[2] -= temperature;
    let luma = dot(color, LUMA);
    color = color.map(|channel| mix(luma, channel, 1.0 + f64::from(grade.saturation)));
    let lift = smoothstep(0.55, 1.0, luma) * f64::from(grade.highlights) * 0.15
        + (1.0 - smoothstep(0.0, 0.45, luma)) * f64::from(grade.shadows) * 0.15;
    color = color.map(|channel| {
        let lifted = channel + lift;
        mix(lifted, 0.12 + lifted * 0.85, f64::from(grade.fade))
    });
    let graded = clamp(color);
    let intensity = f64::from(grade.intensity.clamp(0.0, 1.0));
    [0, 1, 2].map(|i| mix(source[i], graded[i], intensity))
}

fn apply_step(color: [f64; 3], step: &ColorStep) -> [f64; 3] {
    match step {
        ColorStep::Contrast(k) => clamp(color.map(|channel| (channel - 0.5) * k + 0.5)),
        ColorStep::Saturate(s) => {
            let luma = dot(color, [0.213, 0.715, 0.072]);
            clamp(color.map(|channel| mix(luma, channel, *s)))
        }
        ColorStep::Grayscale(k) => {
            let luma = dot(color, LUMA);
            clamp(color.map(|channel| mix(channel, luma, *k)))
        }
        ColorStep::Sepia(k) => {
            let toned = [
                dot(color, [0.393, 0.769, 0.189]),
                dot(color, [0.349, 0.686, 0.168]),
                dot(color, [0.272, 0.534, 0.131]),
            ];
            clamp([0, 1, 2].map(|i| mix(color[i], toned[i], *k)))
        }
        ColorStep::Grade(grade) => apply_grade(color, grade),
    }
}

/// Fichier `.cube` 33 × 33 × 33 des étapes données ; le rouge varie le plus vite.
pub fn generate_cube_lut_33(steps: &[ColorStep]) -> String {
    let mut cube = String::with_capacity(LUT_SIZE.pow(3) * 27 + 64);
    let _ = writeln!(cube, "LUT_3D_SIZE {LUT_SIZE}");
    cube.push_str("DOMAIN_MIN 0.0 0.0 0.0\nDOMAIN_MAX 1.0 1.0 1.0\n");
    let level = |index: usize| index as f64 / (LUT_SIZE - 1) as f64;
    for blue in 0..LUT_SIZE {
        for green in 0..LUT_SIZE {
            for red in 0..LUT_SIZE {
                let [r, g, b] = steps
                    .iter()
                    .fold([level(red), level(green), level(blue)], apply_step);
                let _ = writeln!(cube, "{r:.6} {g:.6} {b:.6}");
            }
        }
    }
    cube
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(cube: &str) -> Vec<[f64; 3]> {
        cube.lines()
            .skip(3)
            .map(|line| {
                let mut values = line.split(' ').map(|value| value.parse::<f64>().unwrap());
                [(); 3].map(|()| values.next().unwrap())
            })
            .collect()
    }

    fn close(actual: [f64; 3], expected: [f64; 3]) {
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-6, "{actual:?} au lieu de {expected:?}");
        }
    }

    #[test]
    fn neutral_lut_is_the_identity_with_red_varying_first() {
        let rows = rows(&generate_cube_lut_33(&[]));
        assert_eq!(rows.len(), 33 * 33 * 33);
        close(rows[0], [0.0, 0.0, 0.0]);
        close(rows[1], [0.03125, 0.0, 0.0]);
        close(rows[33], [0.0, 0.03125, 0.0]);
        close(rows[33 * 33], [0.0, 0.0, 0.03125]);
        close(rows[33 * 33 * 33 - 1], [1.0, 1.0, 1.0]);
        close(apply_grade([0.2, 0.5, 0.9], &ColorGradeSpec::default()), [0.2, 0.5, 0.9]);
    }

    #[test]
    fn every_grade_parameter_follows_the_preview_equation() {
        let gray = |spec: ColorGradeSpec, value: f64| apply_grade([value; 3], &spec);
        let base = ColorGradeSpec::default();
        // Exposition : un cran double la lumière.
        close(gray(ColorGradeSpec { exposure: 1.0, ..base }, 0.25), [0.5; 3]);
        // Contraste : pivot à mi-gris.
        close(gray(ColorGradeSpec { contrast: 0.5, ..base }, 0.5), [0.5; 3]);
        close(gray(ColorGradeSpec { contrast: 0.5, ..base }, 0.6), [0.65; 3]);
        // Température : le rouge monte, le bleu descend, de 0,08 au maximum.
        close(gray(ColorGradeSpec { temperature: 1.0, ..base }, 0.5), [0.58, 0.5, 0.42]);
        // Hautes lumières et ombres : 0,15 au maximum, chacune dans sa zone.
        close(gray(ColorGradeSpec { highlights: -1.0, ..base }, 1.0), [0.85; 3]);
        close(gray(ColorGradeSpec { highlights: -1.0, ..base }, 0.5), [0.5; 3]);
        close(gray(ColorGradeSpec { shadows: 1.0, ..base }, 0.0), [0.15; 3]);
        close(gray(ColorGradeSpec { shadows: 1.0, ..base }, 0.5), [0.5; 3]);
        // Voile : noir relevé à 0,12.
        close(gray(ColorGradeSpec { fade: 1.0, ..base }, 0.0), [0.12; 3]);
        // Saturation nulle : la luminance BT.709.
        close(
            apply_grade([1.0, 0.0, 0.0], &ColorGradeSpec { saturation: -1.0, ..base }),
            [0.2126; 3],
        );
        // Intensité : mélange avec la source.
        close(gray(ColorGradeSpec { exposure: 1.0, intensity: 0.5, ..base }, 0.25), [0.375; 3]);
    }

    #[test]
    fn clip_filters_come_before_the_grade_and_ignore_the_vignette() {
        let mut composition = Composition::blank("projet", "Couleur");
        composition.clip_visual_variations.insert(
            "plan".into(),
            super::super::super::ClipVisualVariations {
                subtle_look: true,
                ..Default::default()
            },
        );
        composition.clip_color_grades.insert(
            "plan".into(),
            ColorGradeSpec {
                vignette: 0.6,
                ..ColorGradeSpec::default()
            },
        );
        // Un vignettage seul ne demande aucune LUT.
        assert_eq!(
            color_steps(&composition, "plan", 0),
            [ColorStep::Contrast(1.06), ColorStep::Saturate(1.08)]
        );
        composition.clip_color_grades.get_mut("plan").unwrap().exposure = 0.2;
        let steps = color_steps(&composition, "plan", 0);
        assert!(matches!(&steps[2], ColorStep::Grade(grade) if grade.vignette == 0.0));
        assert!(color_steps(&composition, "autre", 0).is_empty());
    }
}
