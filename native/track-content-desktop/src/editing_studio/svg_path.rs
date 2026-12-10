//! Parseur et échantillonneur déterministe de tracés SVG (`d="..."`) pour `VectorRig.Path`.

#[derive(Clone, Debug, PartialEq)]
pub struct SvgSubpath {
    pub points: Vec<[f32; 2]>,
    pub closed: bool,
}

#[derive(Clone, Copy)]
enum Token {
    Cmd(char),
    Num(f32),
}

fn tokenize_svg_path(d: &str) -> Result<Vec<Token>, String> {
    let bytes = d.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() {
            let c = b as char;
            if !matches!(
                c,
                'M' | 'm'
                    | 'L'
                    | 'l'
                    | 'H'
                    | 'h'
                    | 'V'
                    | 'v'
                    | 'C'
                    | 'c'
                    | 'S'
                    | 's'
                    | 'Q'
                    | 'q'
                    | 'T'
                    | 't'
                    | 'A'
                    | 'a'
                    | 'Z'
                    | 'z'
            ) {
                return Err(format!("Commande de tracé SVG non prise en charge : « {c} »."));
            }
            tokens.push(Token::Cmd(c));
            i += 1;
            continue;
        }
        let start = i;
        if matches!(bytes[i], b'+' | b'-') {
            i += 1;
        }
        let mut saw_digit = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            saw_digit = true;
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                saw_digit = true;
                i += 1;
            }
        }
        if saw_digit && i < bytes.len() && matches!(bytes[i], b'e' | b'E') {
            i += 1;
            if i < bytes.len() && matches!(bytes[i], b'+' | b'-') {
                i += 1;
            }
            let exp_start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i == exp_start {
                return Err("Exposant invalide dans le tracé SVG.".into());
            }
        }
        if !saw_digit || i == start {
            return Err("Jeton numérique invalide dans le tracé SVG.".into());
        }
        let val: f32 = d[start..i]
            .parse()
            .map_err(|_| "Nombre invalide dans le tracé SVG.".to_owned())?;
        if !val.is_finite() {
            return Err("Nombre non fini dans le tracé SVG.".into());
        }
        tokens.push(Token::Num(val));
    }
    Ok(tokens)
}

fn push_point(subpaths: &mut Vec<SvgSubpath>, current: &mut Option<usize>, x: f32, y: f32) {
    let idx = match *current {
        Some(i) => i,
        None => {
            subpaths.push(SvgSubpath {
                points: Vec::new(),
                closed: false,
            });
            let i = subpaths.len() - 1;
            *current = Some(i);
            i
        }
    };
    subpaths[idx].points.push([x, y]);
}

#[allow(clippy::too_many_arguments)]
fn sample_cubic(
    subpaths: &mut Vec<SvgSubpath>,
    current: &mut Option<usize>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    x3: f32,
    y3: f32,
) {
    for step in 1..=16 {
        let t = step as f32 / 16.0;
        let mt = 1.0 - t;
        let x = mt * mt * mt * x0
            + 3.0 * mt * mt * t * x1
            + 3.0 * mt * t * t * x2
            + t * t * t * x3;
        let y = mt * mt * mt * y0
            + 3.0 * mt * mt * t * y1
            + 3.0 * mt * t * t * y2
            + t * t * t * y3;
        push_point(subpaths, current, x, y);
    }
}

#[allow(clippy::too_many_arguments)]
fn sample_quad(
    subpaths: &mut Vec<SvgSubpath>,
    current: &mut Option<usize>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
) {
    for step in 1..=12 {
        let t = step as f32 / 12.0;
        let mt = 1.0 - t;
        let x = mt * mt * x0 + 2.0 * mt * t * x1 + t * t * x2;
        let y = mt * mt * y0 + 2.0 * mt * t * y1 + t * t * y2;
        push_point(subpaths, current, x, y);
    }
}

pub fn flatten_svg_path(d: &str) -> Result<Vec<SvgSubpath>, String> {
    let tokens = tokenize_svg_path(d)?;
    if tokens.is_empty() {
        return Err("Le tracé SVG est vide.".into());
    }
    let mut subpaths: Vec<SvgSubpath> = Vec::new();
    let mut current: Option<usize> = None;
    let mut cx = 0.0_f32;
    let mut cy = 0.0_f32;
    let mut sx = 0.0_f32;
    let mut sy = 0.0_f32;
    let mut last_cmd = '\0';
    let mut last_cp_x = 0.0_f32;
    let mut last_cp_y = 0.0_f32;
    let mut idx = 0usize;

    let read_num = |idx: &mut usize| -> Result<f32, String> {
        match tokens.get(*idx) {
            Some(Token::Num(v)) => {
                *idx += 1;
                Ok(*v)
            }
            _ => Err("Paramètre numérique manquant dans le tracé SVG.".into()),
        }
    };
    let has_num = |idx: usize| matches!(tokens.get(idx), Some(Token::Num(_)));

    while idx < tokens.len() {
        let cmd = match tokens[idx] {
            Token::Cmd(c) => {
                idx += 1;
                c
            }
            Token::Num(_) if last_cmd != '\0' => last_cmd,
            Token::Num(_) => return Err("Un tracé SVG doit commencer par une commande (ex. M).".into()),
        };
        let rel = cmd.is_ascii_lowercase();
        let upper = cmd.to_ascii_uppercase();
        match upper {
            'M' => {
                let mut first = true;
                while has_num(idx) || first {
                    let nx = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let ny = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    if first {
                        subpaths.push(SvgSubpath {
                            points: vec![[nx, ny]],
                            closed: false,
                        });
                        current = Some(subpaths.len() - 1);
                        sx = nx;
                        sy = ny;
                        first = false;
                    } else {
                        push_point(&mut subpaths, &mut current, nx, ny);
                    }
                    cx = nx;
                    cy = ny;
                }
                last_cmd = if rel { 'l' } else { 'L' };
            }
            'L' => {
                let mut first = true;
                while has_num(idx) || first {
                    first = false;
                    cx = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    cy = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    push_point(&mut subpaths, &mut current, cx, cy);
                }
                last_cmd = cmd;
            }
            'H' => {
                let mut first = true;
                while has_num(idx) || first {
                    first = false;
                    cx = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    push_point(&mut subpaths, &mut current, cx, cy);
                }
                last_cmd = cmd;
            }
            'V' => {
                let mut first = true;
                while has_num(idx) || first {
                    first = false;
                    cy = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    push_point(&mut subpaths, &mut current, cx, cy);
                }
                last_cmd = cmd;
            }
            'C' => {
                let mut first = true;
                while has_num(idx) || first {
                    first = false;
                    let x1 = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let y1 = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    let x2 = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let y2 = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    let x3 = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let y3 = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    sample_cubic(&mut subpaths, &mut current, cx, cy, x1, y1, x2, y2, x3, y3);
                    last_cp_x = x2;
                    last_cp_y = y2;
                    cx = x3;
                    cy = y3;
                }
                last_cmd = cmd;
            }
            'S' => {
                let mut first = true;
                while has_num(idx) || first {
                    first = false;
                    let (x1, y1) = if matches!(last_cmd, 'C' | 'c' | 'S' | 's') {
                        (2.0 * cx - last_cp_x, 2.0 * cy - last_cp_y)
                    } else {
                        (cx, cy)
                    };
                    let x2 = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let y2 = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    let x3 = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let y3 = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    sample_cubic(&mut subpaths, &mut current, cx, cy, x1, y1, x2, y2, x3, y3);
                    last_cp_x = x2;
                    last_cp_y = y2;
                    cx = x3;
                    cy = y3;
                    last_cmd = cmd;
                }
            }
            'Q' => {
                let mut first = true;
                while has_num(idx) || first {
                    first = false;
                    let x1 = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let y1 = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    let x2 = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let y2 = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    sample_quad(&mut subpaths, &mut current, cx, cy, x1, y1, x2, y2);
                    last_cp_x = x1;
                    last_cp_y = y1;
                    cx = x2;
                    cy = y2;
                }
                last_cmd = cmd;
            }
            'T' => {
                let mut first = true;
                while has_num(idx) || first {
                    first = false;
                    let (x1, y1) = if matches!(last_cmd, 'Q' | 'q' | 'T' | 't') {
                        (2.0 * cx - last_cp_x, 2.0 * cy - last_cp_y)
                    } else {
                        (cx, cy)
                    };
                    let x2 = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let y2 = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    sample_quad(&mut subpaths, &mut current, cx, cy, x1, y1, x2, y2);
                    last_cp_x = x1;
                    last_cp_y = y1;
                    cx = x2;
                    cy = y2;
                    last_cmd = cmd;
                }
            }
            'A' => {
                let mut first = true;
                while has_num(idx) || first {
                    first = false;
                    let _rx = read_num(&mut idx)?;
                    let _ry = read_num(&mut idx)?;
                    let _rot = read_num(&mut idx)?;
                    let _large = read_num(&mut idx)?;
                    let _sweep = read_num(&mut idx)?;
                    let ex = read_num(&mut idx)? + if rel { cx } else { 0.0 };
                    let ey = read_num(&mut idx)? + if rel { cy } else { 0.0 };
                    push_point(&mut subpaths, &mut current, ex, ey);
                    cx = ex;
                    cy = ey;
                }
                last_cmd = cmd;
            }
            'Z' => {
                if let Some(sp_idx) = current {
                    subpaths[sp_idx].closed = true;
                    if !subpaths[sp_idx].points.is_empty() {
                        push_point(&mut subpaths, &mut current, sx, sy);
                    }
                }
                cx = sx;
                cy = sy;
                last_cmd = cmd;
            }
            other => return Err(format!("Commande SVG non supportée : « {other} ».")),
        }
    }
    if subpaths.is_empty() {
        return Err("Le tracé SVG ne contient aucun segment exploitable.".into());
    }
    Ok(subpaths)
}

#[allow(dead_code)]
pub fn slice_subpaths(subpaths: &[SvgSubpath], trim_start: f32, trim_end: f32) -> Vec<Vec<[f32; 2]>> {
    let lo = trim_start.min(trim_end).clamp(0.0, 1.0);
    let hi = trim_start.max(trim_end).clamp(0.0, 1.0);
    if hi - lo <= 0.0001 {
        return Vec::new();
    }
    let lengths: Vec<f32> = subpaths
        .iter()
        .map(|sp| {
            sp.points
                .windows(2)
                .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
                .sum::<f32>()
        })
        .collect();
    let total_len: f32 = lengths.iter().sum();
    if total_len <= 0.0001 {
        return Vec::new();
    }
    let target_start = lo * total_len;
    let target_end = hi * total_len;
    let mut out = Vec::new();
    let mut cursor = 0.0_f32;
    for (sp, &sp_len) in subpaths.iter().zip(lengths.iter()) {
        if cursor + sp_len < target_start || cursor > target_end || sp.points.len() < 2 {
            cursor += sp_len;
            continue;
        }
        let mut pts = Vec::new();
        let mut seg_start = cursor;
        for w in sp.points.windows(2) {
            let [ax, ay] = w[0];
            let [bx, by] = w[1];
            let seg_len = (bx - ax).hypot(by - ay);
            let seg_end = seg_start + seg_len;
            if seg_len > 0.00001 && seg_end >= target_start && seg_start <= target_end {
                let t0 = ((target_start - seg_start) / seg_len).clamp(0.0, 1.0);
                let t1 = ((target_end - seg_start) / seg_len).clamp(0.0, 1.0);
                if t1 >= t0 {
                    let p0 = [ax + (bx - ax) * t0, ay + (by - ay) * t0];
                    let p1 = [ax + (bx - ax) * t1, ay + (by - ay) * t1];
                    if pts.is_empty() {
                        pts.push(p0);
                    }
                    pts.push(p1);
                }
            }
            seg_start = seg_end;
        }
        if pts.len() >= 2 {
            out.push(pts);
        }
        cursor += sp_len;
    }
    out
}
