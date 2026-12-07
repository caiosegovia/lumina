//! Approximate comparison of cached thumbnails, never proof of binary identity
//! or original-pixel quality. Human confirmation remains mandatory.
use super::*;
use image::{imageops::FilterType, DynamicImage};
const ALGORITHM: i64 = 1;
const SIDE: u32 = 32;
pub(super) const SCHEMA:&str="
CREATE TABLE visual_pair_evidence(a INTEGER NOT NULL REFERENCES contents(id),b INTEGER NOT NULL REFERENCES contents(id),version INTEGER NOT NULL,report_json TEXT NOT NULL,PRIMARY KEY(a,b),CHECK(a<b));
CREATE TABLE visual_crop_hashes(content_id INTEGER NOT NULL REFERENCES contents(id),variant INTEGER NOT NULL,hash INTEGER NOT NULL,PRIMARY KEY(content_id,variant));
CREATE TRIGGER retirement_visual AFTER INSERT ON visual_pair_evidence WHEN EXISTS(SELECT 1 FROM version_retirements WHERE previous_id IN(NEW.a,NEW.b) OR preferred_id IN(NEW.a,NEW.b)) BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
CREATE TRIGGER retirement_visual_update AFTER UPDATE ON visual_pair_evidence WHEN OLD.report_json<>NEW.report_json AND EXISTS(SELECT 1 FROM version_retirements WHERE previous_id IN(NEW.a,NEW.b) OR preferred_id IN(NEW.a,NEW.b)) BEGIN UPDATE archive_generation SET revision=revision+1 WHERE id=1; END;
";
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub classification: String,
    pub label: String,
    pub detail: String,
    pub color_difference: f64,
    pub structure_difference: f64,
    pub crop_direction: Option<String>,
    pub limited: bool,
}
fn grid(image: &DynamicImage) -> Vec<[f64; 3]> {
    image
        .resize_exact(SIDE, SIDE, FilterType::Triangle)
        .to_rgb8()
        .pixels()
        .map(|p| {
            [
                p[0] as f64 / 255.0,
                p[1] as f64 / 255.0,
                p[2] as f64 / 255.0,
            ]
        })
        .collect()
}
fn normalized(grid: &[[f64; 3]]) -> (Vec<[f64; 3]>, f64) {
    let n = grid.len() as f64;
    let mut mean = [0.0; 3];
    let mut variance = [0.0; 3];
    for p in grid {
        for c in 0..3 {
            mean[c] += p[c] / n;
        }
    }
    for p in grid {
        for c in 0..3 {
            variance[c] += (p[c] - mean[c]).powi(2) / n;
        }
    }
    let texture = variance.iter().sum::<f64>() / 3.0;
    (
        grid.iter()
            .map(|p| std::array::from_fn(|c| (p[c] - mean[c]) / variance[c].sqrt().max(0.03)))
            .collect(),
        texture.sqrt(),
    )
}
fn metrics(a: &[[f64; 3]], b: &[[f64; 3]]) -> (f64, f64, bool) {
    let color = a
        .iter()
        .zip(b)
        .map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f64>())
        .sum::<f64>()
        / (a.len() * 3) as f64;
    let (an, at) = normalized(a);
    let (bn, bt) = normalized(b);
    let structure = an
        .iter()
        .zip(&bn)
        .map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).sum::<f64>())
        .sum::<f64>()
        / (a.len() * 3) as f64;
    (color, structure, at.min(bt) < 0.045)
}
pub(super) fn crop_hashes(image: &DynamicImage) -> Vec<u64> {
    crops(image)
        .iter()
        .map(crate::discovery::difference_hash)
        .collect()
}
fn crops(image: &DynamicImage) -> Vec<DynamicImage> {
    let mut out = vec![];
    let w = image.width();
    let h = image.height();
    for fraction in [0.8, 0.67, 0.5] {
        let cw = (w as f64 * fraction).round().max(1.0) as u32;
        let ch = (h as f64 * fraction).round().max(1.0) as u32;
        for (x, y) in [
            (0, 0),
            (w - cw, 0),
            (0, h - ch),
            (w - cw, h - ch),
            ((w - cw) / 2, (h - ch) / 2),
        ] {
            out.push(image.crop_imm(x, y, cw, ch));
        }
    }
    out
}
fn compare(a: &DynamicImage, b: &DynamicImage) -> Evidence {
    let ag = grid(a);
    let bg = grid(b);
    let (color, structure, limited) = metrics(&ag, &bg);
    let mut result=Evidence{classification:"uncertain".into(),label:"Sem conclusão pela prévia".into(),detail:"A análise usa prévias reduzidas. Não comprova nitidez, igualdade de conteúdo ou ausência de edição; confira as imagens.".into(),color_difference:color,structure_difference:structure,crop_direction:None,limited};
    if limited {
        result.label = "Pouco detalhe para comparar".into();
        return result;
    }
    if structure < 0.16 {
        if color > 0.055 {
            result.classification = "color_change".into();
            result.label = "Possível alteração de cor ou exposição".into();
            result.detail="A estrutura das prévias é próxima, com diferença de cor ou exposição. Preserve a possível edição até avaliar.".into();
        } else if color < 0.035 {
            result.classification = "close".into();
            result.label = "Conteúdo próximo no mesmo enquadramento".into();
            result.detail="As prévias têm cores e estrutura próximas. Isso é evidência aproximada; não demonstra qualidade superior nem substitui sua comparação visual.".into();
        }
        if result.classification != "color_change" {
            return result;
        }
    }
    // Both directions, bounded regions. Only a complete frame against a crop;
    // matching small regions in both images would make unrelated scenes match.
    let mut best = (structure, None);
    for (image, other, direction) in [(a, &bg, "b_in_a"), (b, &ag, "a_in_b")] {
        for crop in crops(image) {
            let (c, s, l) = metrics(&grid(&crop), other);
            if !l && s < best.0 && c < 0.12 {
                best = (s, Some(direction));
            }
        }
    }
    if best.0 < 0.13 && best.0 < structure * 0.55 {
        result.classification = "possible_crop".into();
        result.label = "Possível versão com recorte".into();
        result.detail="Uma região de uma prévia se aproxima do quadro completo da outra. O recorte pode ser uma edição relevante; confira e preserve até decidir.".into();
        result.crop_direction = best.1.map(str::to_owned);
    } else if structure > 0.55 && color > 0.12 {
        result.classification = "different".into();
        result.label = "Diferenças visuais relevantes".into();
        result.detail="As prévias diferem em estrutura e cor. Confira se são outra captura, recorte, tratamento ou uma prévia inadequada.".into();
    }
    result
}
pub(super) fn cached(conn: &Connection, a: i64, b: i64) -> Result<Option<Evidence>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT report_json FROM visual_pair_evidence WHERE a=?1 AND b=?2 AND version=?3",
            params![a.min(b), a.max(b), ALGORITHM],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    json.map(|s| serde_json::from_str(&s).map_err(err))
        .transpose()
}
pub(super) fn has_edits(conn: &Connection, capture: i64) -> Result<bool> {
    conn.query_row("SELECT EXISTS(SELECT 1 FROM visual_pair_evidence p WHERE p.a IN(SELECT content_id FROM capture_members WHERE capture_id=?1) AND p.b IN(SELECT content_id FROM capture_members WHERE capture_id=?1) AND p.version=?2 AND json_extract(p.report_json,'$.classification') IN('possible_crop','color_change'))",params![capture,ALGORITHM],|r|r.get(0)).map_err(err)
}
pub(super) fn load(path: &Path) -> Result<DynamicImage> {
    let mut reader = image::ImageReader::open(path)
        .map_err(err)?
        .with_guessed_format()
        .map_err(err)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(err)
}
impl Workspace {
    pub(super) fn compare_cached_photos(&self, a: i64, b: i64) -> Result<Option<Evidence>> {
        let conn = self.open()?;
        if let Some(e) = cached(&conn, a, b)? {
            return Ok(Some(e));
        }
        if a == b
            || [a, b].iter().any(|id| {
                review::content(&conn, *id).is_ok_and(|c| c.family.as_deref() != Some("photo"))
            })
        {
            return Ok(None);
        }
        let (Ok(ap), Ok(bp)) = (
            self.cached_media_file(a, "thumbnail"),
            self.cached_media_file(b, "thumbnail"),
        ) else {
            return Ok(None);
        };
        let (Ok(ai), Ok(bi)) = (load(&ap), load(&bp)) else {
            return Ok(None);
        };
        let evidence = if a < b {
            compare(&ai, &bi)
        } else {
            compare(&bi, &ai)
        };
        conn.execute("INSERT INTO visual_pair_evidence VALUES(?1,?2,?3,?4) ON CONFLICT(a,b) DO UPDATE SET version=excluded.version,report_json=excluded.report_json",params![a.min(b),a.max(b),ALGORITHM,serde_json::to_string(&evidence).map_err(err)?]).map_err(err)?;
        Ok(Some(evidence))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn patterned() -> DynamicImage {
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(160, 120, |x, y| {
            image::Rgb([
                (x * 255 / 160) as u8,
                (y * 255 / 120) as u8,
                ((x / 16 * 25 + y / 12 * 11) % 255) as u8,
            ])
        }))
    }
    #[test]
    fn resized_and_color_treated_images_are_distinguished() {
        let a = patterned();
        let b = a.resize_exact(80, 60, FilterType::Triangle);
        assert_eq!(compare(&a, &b).classification, "close");
        let mut c = a.to_rgb8();
        for p in c.pixels_mut() {
            p[0] = (p[0] as f64 * 0.6 + 50.0) as u8;
            p[1] = (p[1] as f64 * 0.6 + 50.0) as u8;
            p[2] = (p[2] as f64 * 0.6 + 50.0) as u8;
        }
        let e = compare(&a, &DynamicImage::ImageRgb8(c));
        assert_eq!(e.classification, "color_change");
    }
    #[test]
    fn crop_and_uniform_images_do_not_become_equivalent() {
        let a = patterned();
        let b = a.crop_imm(16, 12, 128, 96);
        assert_eq!(compare(&a, &b).classification, "possible_crop");
        let u = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            100,
            100,
            image::Rgb([80, 80, 80]),
        ));
        assert!(compare(&u, &u).limited);
        assert_ne!(compare(&u, &u).classification, "close");
    }
}
