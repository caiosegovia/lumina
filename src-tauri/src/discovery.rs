use crate::{
    catalog,
    models::{
        DiscoveryCoverage, DiscoveryGroup, DiscoveryIndexResult, DiscoveryItem, DiscoveryOverview,
        DiscoveryPeriod, LibraryConfig, LocationResolveResult, LocationStatus,
    },
};
use chrono::{Datelike, NaiveDateTime, Utc};
use image::{GenericImageView, ImageReader};
use rusqlite::{params, OptionalExtension};
use std::{
    collections::{HashMap, HashSet},
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

const ALGORITHM_VERSION: i64 = 2;
const LOCATION_ALGORITHM_VERSION: i64 = 4;

const CITIES: &[(&str, &str, &str, f64, f64)] = &[
    ("São Paulo", "SP", "Brasil", -23.5505, -46.6333),
    ("Rio de Janeiro", "RJ", "Brasil", -22.9068, -43.1729),
    ("Brasília", "DF", "Brasil", -15.7939, -47.8828),
    ("Salvador", "BA", "Brasil", -12.9777, -38.5016),
    ("Fortaleza", "CE", "Brasil", -3.7319, -38.5267),
    ("Belo Horizonte", "MG", "Brasil", -19.9167, -43.9345),
    ("Curitiba", "PR", "Brasil", -25.4284, -49.2733),
    ("Recife", "PE", "Brasil", -8.0476, -34.8770),
    ("Porto Alegre", "RS", "Brasil", -30.0346, -51.2177),
    ("Manaus", "AM", "Brasil", -3.1190, -60.0217),
    ("Belém", "PA", "Brasil", -1.4558, -48.4902),
    ("Goiânia", "GO", "Brasil", -16.6869, -49.2648),
    ("Campinas", "SP", "Brasil", -22.9056, -47.0608),
    ("Santos", "SP", "Brasil", -23.9608, -46.3336),
    ("Florianópolis", "SC", "Brasil", -27.5954, -48.5480),
    ("Vitória", "ES", "Brasil", -20.3155, -40.3128),
    ("Natal", "RN", "Brasil", -5.7793, -35.2009),
    ("Maceió", "AL", "Brasil", -9.6498, -35.7089),
    ("João Pessoa", "PB", "Brasil", -7.1195, -34.8450),
    ("São Luís", "MA", "Brasil", -2.5307, -44.3068),
    ("Aracaju", "SE", "Brasil", -10.9472, -37.0731),
    ("Boa Vista", "RR", "Brasil", 2.8235, -60.6758),
    ("Campo Grande", "MS", "Brasil", -20.4697, -54.6201),
    ("Cuiabá", "MT", "Brasil", -15.6014, -56.0979),
    ("Macapá", "AP", "Brasil", 0.0349, -51.0694),
    ("Palmas", "TO", "Brasil", -10.1840, -48.3336),
    ("Porto Velho", "RO", "Brasil", -8.7608, -63.8999),
    ("Rio Branco", "AC", "Brasil", -9.9754, -67.8249),
    ("Teresina", "PI", "Brasil", -5.0919, -42.8034),
    ("Lisboa", "Lisboa", "Portugal", 38.7223, -9.1393),
    ("Porto", "Porto", "Portugal", 41.1579, -8.6291),
    ("Nova York", "NY", "Estados Unidos", 40.7128, -74.0060),
    ("Miami", "FL", "Estados Unidos", 25.7617, -80.1918),
    ("Paris", "Île-de-France", "França", 48.8566, 2.3522),
    ("Londres", "Inglaterra", "Reino Unido", 51.5074, -0.1278),
    ("Roma", "Lácio", "Itália", 41.9028, 12.4964),
    (
        "Buenos Aires",
        "Buenos Aires",
        "Argentina",
        -34.6037,
        -58.3816,
    ),
];

fn distance_km(a: f64, b: f64, c: f64, d: f64) -> f64 {
    let r = 6371.0;
    let x = (c - a).to_radians();
    let y = (d - b).to_radians();
    let h = (x / 2.0).sin().powi(2)
        + a.to_radians().cos() * c.to_radians().cos() * (y / 2.0).sin().powi(2);
    2.0 * r * h.sqrt().asin()
}
fn cell_key(lat: f64, lon: f64) -> String {
    format!("v3:{lat:.3}:{lon:.3}")
}

fn normalized_path(value: &str) -> String {
    value.replace('/', "\\").to_lowercase()
}

#[derive(Clone, Debug, Default)]
struct EmbeddedLocation {
    sublocation: Option<String>,
    city: Option<String>,
    region: Option<String>,
    country: Option<String>,
    altitude: Option<f64>,
    accuracy_m: Option<f64>,
    source: &'static str,
}

fn text_tag(value: &serde_json::Value, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        value
            .get(*name)
            .and_then(|item| item.as_str())
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_string)
    })
}

fn number_tag(value: &serde_json::Value, names: &[&str]) -> Option<f64> {
    names.iter().find_map(|name| {
        value.get(*name).and_then(|item| {
            item.as_f64().or_else(|| {
                item.as_str()
                    .and_then(|text| text.split_whitespace().next())
                    .and_then(|text| text.parse().ok())
            })
        })
    })
}

fn embedded_geolocations(
    rows: &[(String, f64, f64, String)],
    cancel: &crate::process::CancellationToken,
) -> HashMap<String, EmbeddedLocation> {
    let ids = rows
        .iter()
        .map(|(id, _, _, path)| (normalized_path(path), id.clone()))
        .collect::<HashMap<_, _>>();
    let mut found = HashMap::new();
    for batch in rows.chunks(100) {
        if cancel.is_cancelled() {
            break;
        }
        let mut args = vec![
            OsString::from("-json"),
            OsString::from("-api"),
            OsString::from("Geolocation"),
            OsString::from("-GeolocationCity"),
            OsString::from("-GeolocationRegion"),
            OsString::from("-GeolocationCountry"),
            OsString::from("-GeolocationDistance#"),
            OsString::from("-City"),
            OsString::from("-State"),
            OsString::from("-Country"),
            OsString::from("-Location"),
            OsString::from("-Sub-location"),
            OsString::from("-LocationCreatedCity"),
            OsString::from("-LocationCreatedProvinceState"),
            OsString::from("-LocationCreatedCountryName"),
            OsString::from("-LocationCreatedSublocation"),
            OsString::from("-LocationShownCity"),
            OsString::from("-LocationShownProvinceState"),
            OsString::from("-LocationShownCountryName"),
            OsString::from("-LocationShownSublocation"),
            OsString::from("-GPSAltitude#"),
            OsString::from("-GPSHPositioningError#"),
        ];
        args.extend(batch.iter().map(|row| OsString::from(&row.3)));
        let output = crate::process::run(
            crate::process::ProcessSpec::new("ExifTool", "exiftool")
                .args(args)
                .timeout(Duration::from_secs(120))
                .logical("ExifTool offline geolocation"),
            cancel,
        );
        let Ok(output) = output else { continue };
        let Ok(values) = serde_json::from_slice::<Vec<serde_json::Value>>(&output.stdout) else {
            continue;
        };
        for value in values {
            let Some(id) = value
                .get("SourceFile")
                .and_then(|x| x.as_str())
                .and_then(|path| ids.get(&normalized_path(path)))
            else {
                continue;
            };
            let native_city = text_tag(
                &value,
                &["City", "LocationCreatedCity", "LocationShownCity"],
            );
            let native_region = text_tag(
                &value,
                &[
                    "State",
                    "LocationCreatedProvinceState",
                    "LocationShownProvinceState",
                ],
            );
            let native_country = text_tag(
                &value,
                &[
                    "Country",
                    "LocationCreatedCountryName",
                    "LocationShownCountryName",
                ],
            );
            let sublocation = text_tag(
                &value,
                &[
                    "Sub-location",
                    "Sublocation",
                    "Location",
                    "LocationCreatedSublocation",
                    "LocationShownSublocation",
                ],
            );
            let generated_city = text_tag(&value, &["GeolocationCity"]);
            let generated_region = text_tag(&value, &["GeolocationRegion"]);
            let generated_country = text_tag(&value, &["GeolocationCountry"]);
            let native = native_city.is_some()
                || native_region.is_some()
                || native_country.is_some()
                || sublocation.is_some();
            // Reverse geocoding names the nearest populated place, not an address.
            // Do not present a remote locality as the capture location.
            if !native
                && number_tag(&value, &["GeolocationDistance"])
                    .is_none_or(|km| !km.is_finite() || km > 25.0)
            {
                continue;
            }
            // Never compose a trustworthy native phone place with unrelated
            // reverse-geocoder fragments. Native fields stay together; the
            // offline result is only used when the file has no place names.
            let location = EmbeddedLocation {
                sublocation: if native { sublocation } else { None },
                city: if native { native_city } else { generated_city },
                region: if native {
                    native_region
                } else {
                    generated_region
                },
                country: if native {
                    native_country
                } else {
                    generated_country
                },
                altitude: number_tag(&value, &["GPSAltitude"]),
                accuracy_m: number_tag(&value, &["GPSHPositioningError"]),
                source: if native { "embedded" } else { "offline" },
            };
            if location.city.is_some() || location.sublocation.is_some() {
                found.insert(id.clone(), location);
            }
        }
    }
    found
}

pub fn resolve_locations(cfg: &LibraryConfig) -> Result<LocationResolveResult, String> {
    let work = crate::discovery_work::Work::begin("Lugares")?;
    let mut conn = db(cfg)?;
    let rows = {
        let mut s=conn.prepare("SELECT id,latitude,longitude,master_path FROM assets WHERE latitude IS NOT NULL AND longitude IS NOT NULL").map_err(|e|e.to_string())?;
        let values = s
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, f64>(1)?,
                    r.get::<_, f64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        values
    };
    work.update(0, rows.len());
    let manual_names = {
        let mut statement = conn.prepare("SELECT al.asset_id,COALESCE(ao.display_name,o.display_name) FROM asset_locations al LEFT JOIN asset_location_overrides ao ON ao.asset_id=al.asset_id LEFT JOIN location_overrides o ON o.cell_key=al.cell_key WHERE ao.display_name IS NOT NULL OR o.display_name IS NOT NULL")
            .map_err(|e| e.to_string())?;
        let values = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<HashMap<_, _>, _>>()
            .map_err(|e| e.to_string())?;
        values
    };
    let now = Utc::now().to_rfc3339();
    let mut named = 0;
    let mut approximate = 0;
    for batch in rows.chunks(50) {
        if work.token.is_cancelled() {
            break;
        }
        let embedded = embedded_geolocations(batch, &work.token);
        if work.token.is_cancelled() {
            break;
        }
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for (id, lat, lon, _) in batch {
            let key = cell_key(*lat, *lon);
            let nearest = CITIES
                .iter()
                .map(|city| (city, distance_km(*lat, *lon, city.3, city.4)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let (
                city,
                region,
                country,
                sublocation,
                altitude,
                accuracy,
                detail_source,
                label,
                source,
                precision,
            ) = match embedded.get(id) {
                Some(location) => {
                    let label = [
                        location.sublocation.as_deref(),
                        location.city.as_deref(),
                        location.region.as_deref(),
                        location.country.as_deref(),
                    ]
                    .into_iter()
                    .flatten()
                    .filter(|x| !x.is_empty())
                    .fold(Vec::<&str>::new(), |mut values, item| {
                        if !values.iter().any(|value| value.eq_ignore_ascii_case(item)) {
                            values.push(item);
                        }
                        values
                    })
                    .join(" · ");
                    (
                        location.city.as_deref(),
                        location.region.as_deref(),
                        location.country.as_deref(),
                        location.sublocation.as_deref(),
                        location.altitude,
                        location.accuracy_m,
                        location.source,
                        label,
                        "offline",
                        location
                            .accuracy_m
                            .map(|meters| meters / 1000.0)
                            .unwrap_or(0.1),
                    )
                }
                None => match nearest {
                    Some((c, d)) if d <= 45.0 => (
                        Some(c.0),
                        Some(c.1),
                        Some(c.2),
                        None,
                        None,
                        None,
                        "approximate",
                        format!("Próximo de {}, {} · {} (≈{d:.0} km)", c.0, c.1, c.2),
                        "approximate",
                        d,
                    ),
                    _ => (
                        None,
                        None,
                        None,
                        None,
                        None,
                        None,
                        "approximate",
                        format!("Região {:.2}, {:.2}", lat, lon),
                        "approximate",
                        8.0,
                    ),
                },
            };
            if source == "offline" {
                named += 1
            } else {
                approximate += 1
            };
            tx.execute("INSERT INTO location_cells(cell_key,latitude,longitude,city,region,country,display_name,source,precision_km,resolved_at)VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)ON CONFLICT(cell_key)DO UPDATE SET latitude=excluded.latitude,longitude=excluded.longitude,city=excluded.city,region=excluded.region,country=excluded.country,display_name=excluded.display_name,source=excluded.source,precision_km=excluded.precision_km,resolved_at=excluded.resolved_at",params![key,lat,lon,city,region,country,label,source,precision,now]).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO asset_locations(asset_id,cell_key)VALUES(?1,?2)ON CONFLICT(asset_id)DO UPDATE SET cell_key=excluded.cell_key",params![id,key]).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO asset_location_details(asset_id,altitude,accuracy_m,sublocation,city,region,country,source,algorithm_version,resolved_at)VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)ON CONFLICT(asset_id)DO UPDATE SET altitude=excluded.altitude,accuracy_m=excluded.accuracy_m,sublocation=excluded.sublocation,city=excluded.city,region=excluded.region,country=excluded.country,source=excluded.source,algorithm_version=excluded.algorithm_version,resolved_at=excluded.resolved_at",params![id,altitude,accuracy,sublocation,city,region,country,detail_source,LOCATION_ALGORITHM_VERSION,now]).map_err(|e|e.to_string())?;
            if let Some(manual_name) = manual_names.get(id) {
                tx.execute("INSERT INTO location_overrides(cell_key,display_name,updated_at)VALUES(?1,?2,?3)ON CONFLICT(cell_key)DO UPDATE SET display_name=excluded.display_name,updated_at=excluded.updated_at",params![key,manual_name,now]).map_err(|e|e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        work.update((named + approximate) as usize, rows.len());
    }
    Ok(LocationResolveResult {
        resolved: named + approximate,
        named,
        approximate,
    })
}

pub fn rename_location(cfg: &LibraryConfig, key: &str, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err("Nome do lugar inválido".into());
    }
    let conn = db(cfg)?;
    let affected=conn.execute("INSERT INTO location_overrides(cell_key,display_name,updated_at)SELECT cell_key,?2,?3 FROM location_cells WHERE cell_key=?1 ON CONFLICT(cell_key)DO UPDATE SET display_name=excluded.display_name,updated_at=excluded.updated_at",params![key,name,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    if affected == 0 {
        return Err("Lugar não encontrado".into());
    }
    Ok(())
}

pub fn rename_assets_location(
    cfg: &LibraryConfig,
    asset_ids: &[String],
    name: &str,
) -> Result<i64, String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err("Nome do lugar inválido".into());
    }
    if asset_ids.is_empty() || asset_ids.len() > 500 {
        return Err("Selecione entre 1 e 500 arquivos".into());
    }
    let mut conn = db(cfg)?;
    let tx = conn.transaction().map_err(|error| error.to_string())?;
    let now = Utc::now().to_rfc3339();
    let mut affected = 0;
    let mut previous = Vec::new();
    for id in asset_ids {
        let old: Option<String> = tx
            .query_row(
                "SELECT display_name FROM asset_location_overrides WHERE asset_id=?1",
                [id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;
        affected += tx.execute("INSERT INTO asset_location_overrides(asset_id,display_name,updated_at)SELECT id,?2,?3 FROM assets WHERE id=?1 AND latitude IS NOT NULL AND longitude IS NOT NULL ON CONFLICT(asset_id)DO UPDATE SET display_name=excluded.display_name,updated_at=excluded.updated_at",params![id,name,now]).map_err(|error|error.to_string())? as i64;
        previous.push(serde_json::json!({"assetId":id,"displayName":old}));
    }
    if affected > 0 {
        tx.execute("INSERT INTO catalog_actions(id,kind,payload,undo_payload,state,created_at)VALUES(?1,'location_name_batch',?2,?3,'applied',?4)",params![uuid::Uuid::new_v4().to_string(),serde_json::json!({"name":name,"affected":affected}).to_string(),serde_json::json!({"items":previous}).to_string(),now]).map_err(|error|error.to_string())?;
    }
    tx.commit().map_err(|error| error.to_string())?;
    Ok(affected)
}

pub fn set_burst_exclusions(
    cfg: &LibraryConfig,
    group_id: &str,
    asset_ids: &[String],
) -> Result<i64, String> {
    if !group_id.starts_with("sequence-") || asset_ids.len() > 500 {
        return Err("Grupo de burst inválido".into());
    }
    let mut conn = db(cfg)?;
    let tx = conn.transaction().map_err(|error| error.to_string())?;
    tx.execute(
        "DELETE FROM discovery_group_exclusions WHERE group_id=?1",
        [group_id],
    )
    .map_err(|error| error.to_string())?;
    let now = Utc::now().to_rfc3339();
    let mut affected = 0;
    for id in asset_ids {
        affected += tx.execute("INSERT OR IGNORE INTO discovery_group_exclusions(group_id,asset_id,created_at)SELECT ?1,id,?3 FROM assets WHERE id=?2",params![group_id,id,now]).map_err(|error|error.to_string())? as i64;
    }
    tx.commit().map_err(|error| error.to_string())?;
    Ok(affected)
}

fn location_status(conn: &rusqlite::Connection) -> Result<LocationStatus, String> {
    conn.query_row("SELECT (SELECT COUNT(*) FROM assets WHERE latitude IS NOT NULL AND longitude IS NOT NULL),(SELECT COUNT(*) FROM asset_locations al JOIN location_cells c ON c.cell_key=al.cell_key WHERE c.source='offline' OR EXISTS(SELECT 1 FROM location_overrides o WHERE o.cell_key=c.cell_key) OR EXISTS(SELECT 1 FROM asset_location_overrides ao WHERE ao.asset_id=al.asset_id)),(SELECT COUNT(*) FROM asset_locations al JOIN location_cells c ON c.cell_key=al.cell_key WHERE c.source='approximate' AND NOT EXISTS(SELECT 1 FROM location_overrides o WHERE o.cell_key=c.cell_key) AND NOT EXISTS(SELECT 1 FROM asset_location_overrides ao WHERE ao.asset_id=al.asset_id))",[],|r|Ok(LocationStatus{geotagged:r.get(0)?,named:r.get(1)?,approximate:r.get(2)?})).map_err(|e|e.to_string())
}

fn db(cfg: &LibraryConfig) -> Result<rusqlite::Connection, String> {
    catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        .map_err(|e| e.to_string())
}

struct VisualFeatures {
    hash: u64,
    width: u32,
    height: u32,
    brightness: f64,
    colorfulness: f64,
    sharpness: f64,
    quality: f64,
    labels: String,
}
fn analyze(path: &Path) -> Result<VisualFeatures, String> {
    let mut reader = ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?;
    let (width, height) = image.dimensions();
    let sample = image
        .resize(256, 256, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let mut brightness = 0.0;
    let mut colorfulness = 0.0;
    let mut sharpness = 0.0;
    let mut edges = 0_u64;
    for (x, y, pixel) in sample.enumerate_pixels() {
        let [r, g, b] = pixel.0;
        brightness += (r as f64 + g as f64 + b as f64) / 3.0;
        colorfulness += (r.max(g).max(b) - r.min(g).min(b)) as f64;
        if x > 0 {
            let left = sample.get_pixel(x - 1, y).0;
            sharpness += ((r as i32 - left[0] as i32).abs()
                + (g as i32 - left[1] as i32).abs()
                + (b as i32 - left[2] as i32).abs()) as f64
                / 3.0;
            edges += 1
        }
    }
    let pixels = (sample.width() as u64 * sample.height() as u64).max(1) as f64;
    brightness /= pixels;
    colorfulness /= pixels;
    sharpness /= edges.max(1) as f64;
    let mut labels = Vec::new();
    if width > height * 4 / 3 {
        labels.push("paisagem")
    } else if height > width * 4 / 3 {
        labels.push("retrato")
    } else {
        labels.push("quadrada")
    };
    if brightness < 75.0 {
        labels.push("escura")
    } else if brightness > 180.0 {
        labels.push("clara")
    };
    if colorfulness > 55.0 {
        labels.push("colorida")
    } else {
        labels.push("tons suaves")
    };
    let warmth = sample
        .pixels()
        .map(|p| p[0] as i64 - p[2] as i64)
        .sum::<i64>() as f64
        / pixels;
    if warmth > 12.0 {
        labels.push("quente")
    } else if warmth < -12.0 {
        labels.push("fria")
    };
    let exposure = (1.0 - ((brightness - 127.5).abs() / 127.5)).clamp(0.0, 1.0);
    let resolution = ((width as f64 * height as f64).ln() / 20.0).clamp(0.0, 1.0);
    let quality =
        (resolution * 0.35 + (sharpness / 45.0).clamp(0.0, 1.0) * 0.45 + exposure * 0.20) * 100.0;
    let value = difference_hash(&image);
    Ok(VisualFeatures {
        hash: value,
        width,
        height,
        brightness,
        colorfulness,
        sharpness,
        quality,
        labels: labels.join(","),
    })
}

/// Shared visual signal only: proximity does not prove capture identity.
pub(crate) fn difference_hash(image: &image::DynamicImage) -> u64 {
    let gray = image
        .resize_exact(9, 8, image::imageops::FilterType::Triangle)
        .to_luma8();
    let mut value = 0_u64;
    for y in 0..8 {
        for x in 0..8 {
            value <<= 1;
            if gray.get_pixel(x, y)[0] > gray.get_pixel(x + 1, y)[0] {
                value |= 1;
            }
        }
    }
    value
}

pub fn build_index(cfg: &LibraryConfig) -> Result<DiscoveryIndexResult, String> {
    let work = crate::discovery_work::Work::begin("Índice visual")?;
    let mut conn = db(cfg)?;
    let rows = {
        let mut stmt = conn.prepare("SELECT a.id,a.master_path,a.extension,a.hash FROM assets a LEFT JOIN asset_visual_fingerprints f ON f.asset_id=a.id AND f.algorithm_version=?1 LEFT JOIN asset_visual_traits t ON t.asset_id=a.id AND t.algorithm_version=?1 WHERE a.media_type IN('photo','raw') AND (f.asset_id IS NULL OR t.asset_id IS NULL) ORDER BY a.captured_at DESC").map_err(|e| e.to_string())?;
        let mapped = stmt
            .query_map([ALGORITHM_VERSION], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        mapped
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    let total = rows.len();
    work.update(0, total);
    let cache = Path::new(&cfg.master_path).join(".lumina/cache/discovery");
    let mut result = DiscoveryIndexResult {
        indexed: 0,
        skipped: 0,
        failed: 0,
    };
    for (position, (id, raw_path, extension, hash)) in rows.into_iter().enumerate() {
        if work.token.is_cancelled() {
            break;
        }
        work.update(position, total);
        let path = PathBuf::from(raw_path);
        if !path.is_file() {
            result.skipped += 1;
            continue;
        }
        // Never decode originals in the desktop process. Dedicated small previews
        // avoid racing the interactive viewer cache; subprocesses share global limits.
        let features = match crate::media::thumbnail_file(cfg, &id) {
            Ok(Some(preview)) => analyze(&preview),
            Ok(None) => {
                crate::media::generate_thumbnail(&path, &extension, &hash, &cache, &work.token)
                    .and_then(|preview| {
                        let result = analyze(&preview);
                        let _ = std::fs::remove_file(preview);
                        result
                    })
            }
            Err(error) => Err(error),
        };
        if work.token.is_cancelled() {
            break;
        }
        match features {
            Ok(features) => {
                let transaction = conn.transaction().map_err(|e| e.to_string())?;
                let hash = features.hash;
                let bands = [
                    (hash & 0xffff) as i64,
                    ((hash >> 16) & 0xffff) as i64,
                    ((hash >> 32) & 0xffff) as i64,
                    ((hash >> 48) & 0xffff) as i64,
                ];
                transaction.execute("INSERT INTO asset_visual_fingerprints(asset_id,dhash,band0,band1,band2,band3,algorithm_version,indexed_at)VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(asset_id) DO UPDATE SET dhash=excluded.dhash,band0=excluded.band0,band1=excluded.band1,band2=excluded.band2,band3=excluded.band3,algorithm_version=excluded.algorithm_version,indexed_at=excluded.indexed_at", params![id,hash as i64,bands[0],bands[1],bands[2],bands[3],ALGORITHM_VERSION,Utc::now().to_rfc3339()]).map_err(|e| e.to_string())?;
                transaction.execute("INSERT INTO asset_visual_traits(asset_id,width,height,brightness,colorfulness,sharpness,quality_score,labels,algorithm_version,indexed_at)VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10) ON CONFLICT(asset_id) DO UPDATE SET width=excluded.width,height=excluded.height,brightness=excluded.brightness,colorfulness=excluded.colorfulness,sharpness=excluded.sharpness,quality_score=excluded.quality_score,labels=excluded.labels,algorithm_version=excluded.algorithm_version,indexed_at=excluded.indexed_at",params![id,features.width,features.height,features.brightness,features.colorfulness,features.sharpness,features.quality,features.labels,ALGORITHM_VERSION,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
                transaction.commit().map_err(|e| e.to_string())?;
                result.indexed += 1;
            }
            Err(error) => {
                result.failed += 1;
                crate::diagnostics::append(
                    "discovery_index_failure",
                    &format!("asset={id} error={}", crate::process::sanitize(&error)),
                );
            }
        }
    }
    work.update(
        (result.indexed + result.skipped + result.failed) as usize,
        total,
    );
    Ok(result)
}

fn item(row: &rusqlite::Row<'_>) -> rusqlite::Result<DiscoveryItem> {
    Ok(DiscoveryItem {
        id: row.get(0)?,
        filename: row.get(1)?,
        media_type: row.get(2)?,
        captured_at: row.get(3)?,
        camera: row.get(4)?,
        quality_score: row.get(5)?,
        visual_labels: row
            .get::<_, Option<String>>(6)?
            .unwrap_or_default()
            .split(',')
            .filter(|x| !x.is_empty())
            .map(str::to_string)
            .collect(),
    })
}

fn all_items(conn: &rusqlite::Connection) -> Result<Vec<DiscoveryItem>, String> {
    let mut stmt=conn.prepare("SELECT a.id,a.filename,a.media_type,a.captured_at,a.camera,t.quality_score,t.labels FROM assets a LEFT JOIN asset_visual_traits t ON t.asset_id=a.id AND t.algorithm_version=?1 ORDER BY a.captured_at DESC,a.id").map_err(|e|e.to_string())?;
    let mapped = stmt
        .query_map([ALGORITHM_VERSION], item)
        .map_err(|e| e.to_string())?;
    mapped
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

fn parse_date(value: &str) -> Option<chrono::NaiveDateTime> {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|x| x.naive_local())
        .ok()
        .or_else(|| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S").ok())
        .or_else(|| NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S").ok())
        .or_else(|| {
            NaiveDateTime::parse_from_str(&format!("{value} 00:00:00"), "%Y-%m-%d %H:%M:%S").ok()
        })
}

fn belongs_to_burst(
    previous: &DiscoveryItem,
    current: &DiscoveryItem,
    hashes: &HashMap<String, u64>,
) -> bool {
    if !matches!(previous.media_type.as_str(), "photo" | "raw")
        || !matches!(current.media_type.as_str(), "photo" | "raw")
        || previous.camera != current.camera
    {
        return false;
    }
    let Some(gap) = parse_date(&current.captured_at)
        .zip(parse_date(&previous.captured_at))
        .map(|(current, previous)| (current - previous).num_seconds().abs())
    else {
        return false;
    };
    if gap <= 2 {
        return true;
    }
    if gap > 8 || previous.camera.is_none() {
        return false;
    }
    match (hashes.get(&previous.id), hashes.get(&current.id)) {
        (Some(left), Some(right)) => (*left ^ *right).count_ones() <= 18,
        _ => gap <= 4,
    }
}

fn location_groups(
    conn: &rusqlite::Connection,
    by_id: &HashMap<String, DiscoveryItem>,
) -> Result<(Vec<DiscoveryGroup>, Vec<DiscoveryGroup>), String> {
    type PlaceEntry = (String, Option<String>, Option<String>, f64, f64);
    let evidence = {
        let mut statement=conn.prepare("SELECT al.cell_key,CASE WHEN ao.asset_id IS NOT NULL OR o.cell_key IS NOT NULL THEN 'manual' ELSE COALESCE(d.source,'approximate') END,COUNT(*) FROM asset_locations al LEFT JOIN asset_location_details d ON d.asset_id=al.asset_id LEFT JOIN location_overrides o ON o.cell_key=al.cell_key LEFT JOIN asset_location_overrides ao ON ao.asset_id=al.asset_id GROUP BY al.cell_key,2").map_err(|e|e.to_string())?;
        let values = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut result: HashMap<String, Vec<String>> = HashMap::new();
        for (key, source, count) in values {
            let label = match source.as_str() {
                "manual" => "nome manual",
                "embedded" => "nome registrado no arquivo",
                "offline" => "nome estimado offline",
                _ => "coordenadas aproximadas",
            };
            result
                .entry(key)
                .or_default()
                .push(format!("{count} com {label}"));
        }
        result
    };
    let mut statement = conn
        .prepare("SELECT a.id,a.captured_at,a.latitude,a.longitude,al.cell_key,COALESCE(ao.display_name,o.display_name,c.display_name) FROM assets a LEFT JOIN asset_locations al ON al.asset_id=a.id LEFT JOIN location_cells c ON c.cell_key=al.cell_key LEFT JOIN location_overrides o ON o.cell_key=al.cell_key LEFT JOIN asset_location_overrides ao ON ao.asset_id=a.id WHERE a.latitude IS NOT NULL AND a.longitude IS NOT NULL ORDER BY a.captured_at,a.id")
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, f64>(2)?,
                row.get::<_, f64>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let mut buckets: HashMap<String, Vec<PlaceEntry>> = HashMap::new();
    for (id, _, latitude, longitude, key, label) in &rows {
        let group_key = key.clone().unwrap_or_else(|| {
            format!(
                "approx:{}:{}",
                (latitude * 10.0).round() as i32,
                (longitude * 10.0).round() as i32
            )
        });
        buckets.entry(group_key).or_default().push((
            id.clone(),
            key.clone(),
            label.clone(),
            *latitude,
            *longitude,
        ));
    }
    let mut places = buckets
        .into_iter()
        .map(|(group_key, entries)| {
            let ids = entries.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
            let count = ids.len();
            DiscoveryGroup {
                id: format!("place-{group_key}"),
                title: entries
                    .iter()
                    .find_map(|x| x.2.clone())
                    .unwrap_or_else(|| format!("Região {:.1}, {:.1}", entries[0].3, entries[0].4)),
                detail: format!("{count} registros com localização"),
                score: count as f64,
                items: ids
                    .into_iter()
                    .filter_map(|id| by_id.get(&id).cloned())
                    .take(12)
                    .collect(),
                recommended_id: None,
                recommendation: Some(evidence.get(&group_key).map(|labels|labels.join(" · ")).unwrap_or_else(||"Coordenadas sem nome confirmado; nenhum local inferido para arquivos sem GPS".into())),
                place_key: entries.iter().find_map(|x| x.1.clone()),
            }
        })
        .collect::<Vec<_>>();
    places.sort_by(|a, b| b.score.total_cmp(&a.score));
    places.truncate(30);

    type TripEntry = (
        String,
        NaiveDateTime,
        f64,
        f64,
        Option<String>,
        Option<String>,
    );
    let mut trip_rows: Vec<TripEntry> = rows
        .into_iter()
        .filter_map(|(id, date, lat, lon, key, label)| {
            Some((id, parse_date(&date)?, lat, lon, key, label))
        })
        .collect();
    trip_rows.sort_by_key(|row| row.1);
    let mut trips = Vec::new();
    let mut current: Vec<TripEntry> = Vec::new();
    let flush = |current: &mut Vec<TripEntry>, trips: &mut Vec<DiscoveryGroup>| {
        if current.len() < 3 {
            current.clear();
            return;
        }
        let taken = std::mem::take(current);
        let center_lat = taken.iter().map(|row| row.2).sum::<f64>() / taken.len() as f64;
        let center_lon = taken.iter().map(|row| row.3).sum::<f64>() / taken.len() as f64;
        let first = taken.first().map(|row| row.1).unwrap();
        let last = taken.last().map(|row| row.1).unwrap();
        let label = taken.iter().find_map(|row| row.5.clone());
        // A trip can span several places: filtering by only the first one is wrong.
        let place_key = None;
        trips.push(DiscoveryGroup {
            id: format!("trip-{}-{}", first.format("%Y%m%d"), taken[0].0),
            title: label
                .as_ref()
                .map(|name| format!("Viagem a {name}"))
                .unwrap_or_else(|| {
                    format!(
                        "Viagem de {} a {}",
                        first.format("%d/%m/%Y"),
                        last.format("%d/%m/%Y")
                    )
                }),
            detail: label
                .map(|_| {
                    format!(
                        "{} registros · {} a {}",
                        taken.len(),
                        first.format("%d/%m/%Y"),
                        last.format("%d/%m/%Y")
                    )
                })
                .unwrap_or_else(|| {
                    format!(
                        "{} registros · região {:.1}, {:.1}",
                        taken.len(),
                        center_lat,
                        center_lon
                    )
                }),
            score: taken.len() as f64,
            items: taken
                .into_iter()
                .filter_map(|row| by_id.get(&row.0).cloned())
                .take(12)
                .collect(),
            recommended_id: None,
            recommendation: Some(
                "Sequência sugerida por datas próximas e coordenadas presentes".into(),
            ),
            place_key,
        });
    };
    for row in trip_rows {
        let joins = current
            .last()
            .map(|last| {
                (row.1 - last.1).num_hours() <= 72
                    && distance_km(row.2, row.3, last.2, last.3) <= 250.0
            })
            .unwrap_or(true);
        if !joins {
            flush(&mut current, &mut trips);
        }
        current.push(row);
    }
    flush(&mut current, &mut trips);
    trips.sort_by(|a, b| b.id.cmp(&a.id));
    trips.truncate(20);
    Ok((places, trips))
}

pub fn overview(cfg: &LibraryConfig) -> Result<DiscoveryOverview, String> {
    let conn = db(cfg)?;
    let data_version: i64 = conn
        .pragma_query_value(None, "data_version", |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if let Some(payload) = conn
        .query_row(
            "SELECT payload FROM discovery_snapshots WHERE id=1 AND algorithm_version=?1",
            [ALGORITHM_VERSION],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| error.to_string())?
    {
        if let Ok(cached) = serde_json::from_str(&payload) {
            return Ok(cached);
        }
    }
    let indexable = conn
        .query_row(
            "SELECT COUNT(*) FROM assets WHERE media_type IN('photo','raw')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let indexed = conn
        .query_row(
            "SELECT COUNT(*) FROM asset_visual_fingerprints f JOIN asset_visual_traits t ON t.asset_id=f.asset_id AND t.algorithm_version=f.algorithm_version WHERE f.algorithm_version=?1",
            [ALGORITHM_VERSION],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    let assets = all_items(&conn)?;
    let by_id: HashMap<String, DiscoveryItem> =
        assets.iter().cloned().map(|x| (x.id.clone(), x)).collect();
    let fingerprints = {
        let mut stmt=conn.prepare("SELECT asset_id,dhash,band0,band1,band2,band3 FROM asset_visual_fingerprints WHERE algorithm_version=?1").map_err(|e|e.to_string())?;
        let mapped = stmt
            .query_map([ALGORITHM_VERSION], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)? as u64,
                    [
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, i64>(5)?,
                    ],
                ))
            })
            .map_err(|e| e.to_string())?;
        mapped
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    let mut buckets: HashMap<(usize, i64), Vec<usize>> = HashMap::new();
    for (idx, (_, _, bands)) in fingerprints.iter().enumerate() {
        for (band, value) in bands.iter().enumerate() {
            buckets.entry((band, *value)).or_default().push(idx)
        }
    }
    let mut similar = Vec::new();
    let mut emitted = HashSet::new();
    for (a, (_, hash, bands)) in fingerprints.iter().enumerate() {
        let mut candidates = HashSet::new();
        for (band, value) in bands.iter().enumerate() {
            if let Some(indexes) = buckets.get(&(band, *value)) {
                for candidate in indexes.iter().rev().take(64) {
                    if *candidate != a {
                        candidates.insert(*candidate);
                    }
                }
            }
        }
        let nearest = candidates
            .into_iter()
            .map(|b| (b, (*hash ^ fingerprints[b].1).count_ones()))
            .filter(|(_, distance)| *distance <= 10)
            .min_by_key(|(_, distance)| *distance);
        if let Some((b, distance)) = nearest {
            let pair = (a.min(b), a.max(b));
            if !emitted.insert(pair) {
                continue;
            }
            if let (Some(left), Some(right)) =
                (by_id.get(&fingerprints[a].0), by_id.get(&fingerprints[b].0))
            {
                similar.push(DiscoveryGroup {
                    id: format!("similar-{}-{}", left.id, right.id),
                    title: "Possível variação".into(),
                    detail: format!(
                        "{}% de proximidade visual",
                        100 - (distance as i64 * 100 / 64)
                    ),
                    score: 1.0 - distance as f64 / 64.0,
                    items: vec![left.clone(), right.clone()],
                    recommended_id: [left, right]
                        .into_iter()
                        .max_by(|a, b| {
                            a.quality_score
                                .unwrap_or(0.0)
                                .total_cmp(&b.quality_score.unwrap_or(0.0))
                        })
                        .map(|item| item.id.clone()),
                    recommendation: Some(
                        "Melhor equilíbrio estimado entre detalhe, resolução e luminosidade".into(),
                    ),
                    place_key: None,
                })
            }
        }
    }
    similar.sort_by(|a, b| b.score.total_cmp(&a.score));
    similar.truncate(80);
    let hash_by_id = fingerprints
        .iter()
        .map(|(id, hash, _)| (id.clone(), *hash))
        .collect::<HashMap<_, _>>();
    let mut sequences = Vec::new();
    let mut current: Vec<DiscoveryItem> = Vec::new();
    let mut chronological = assets.clone();
    chronological.sort_by_key(|x| parse_date(&x.captured_at));
    for asset in chronological {
        let joins = current
            .last()
            .map(|last| belongs_to_burst(last, &asset, &hash_by_id))
            .unwrap_or(false);
        if !joins && current.len() >= 3 {
            let taken = std::mem::take(&mut current);
            sequences.push(DiscoveryGroup {
                id: format!("sequence-{}", taken[0].id),
                title: format!("Burst com {} registros", taken.len()),
                detail: format!(
                    "{} · até 8 s entre registros",
                    taken[0]
                        .camera
                        .clone()
                        .unwrap_or_else(|| "Câmera não informada".into())
                ),
                score: taken.len() as f64,
                items: taken,
                recommended_id: None,
                recommendation: None,
                place_key: None,
            });
            if let Some(group) = sequences.last_mut() {
                group.recommended_id = group
                    .items
                    .iter()
                    .max_by(|a, b| {
                        a.quality_score
                            .unwrap_or(0.0)
                            .total_cmp(&b.quality_score.unwrap_or(0.0))
                    })
                    .map(|item| item.id.clone());
                group.recommendation =
                    Some("Sugestão técnica; sua escolha continua soberana".into())
            }
        } else if !joins {
            current.clear();
        }
        current.push(asset);
    }
    if current.len() >= 3 {
        sequences.push(DiscoveryGroup {
            id: format!("sequence-{}", current[0].id),
            title: format!("Burst com {} registros", current.len()),
            detail: format!(
                "{} · até 8 s entre registros",
                current[0]
                    .camera
                    .clone()
                    .unwrap_or_else(|| "Câmera não informada".into())
            ),
            score: current.len() as f64,
            items: current,
            recommended_id: None,
            recommendation: None,
            place_key: None,
        });
        if let Some(group) = sequences.last_mut() {
            group.recommended_id = group
                .items
                .iter()
                .max_by(|a, b| {
                    a.quality_score
                        .unwrap_or(0.0)
                        .total_cmp(&b.quality_score.unwrap_or(0.0))
                })
                .map(|item| item.id.clone());
            group.recommendation = Some("Sugestão técnica; sua escolha continua soberana".into())
        }
    }
    let exclusions = {
        let mut statement = conn
            .prepare("SELECT group_id,asset_id FROM discovery_group_exclusions")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        let mut grouped: HashMap<String, HashSet<String>> = HashMap::new();
        for (group, asset) in rows {
            grouped.entry(group).or_default().insert(asset);
        }
        grouped
    };
    for group in &mut sequences {
        if let Some(excluded) = exclusions.get(&group.id) {
            group.items.retain(|item| !excluded.contains(&item.id));
            group.score = group.items.len() as f64;
            group.title = format!("Burst com {} registros", group.items.len());
            if group
                .recommended_id
                .as_ref()
                .is_some_and(|id| excluded.contains(id))
            {
                group.recommended_id = group
                    .items
                    .iter()
                    .max_by(|a, b| {
                        a.quality_score
                            .unwrap_or(0.0)
                            .total_cmp(&b.quality_score.unwrap_or(0.0))
                    })
                    .map(|item| item.id.clone());
            }
        }
    }
    sequences.retain(|group| group.items.len() >= 2);
    sequences.sort_by(|a, b| b.score.total_cmp(&a.score));
    sequences.truncate(40);
    let now = Utc::now();
    let mut memory_map: HashMap<String, Vec<DiscoveryItem>> = HashMap::new();
    for asset in &assets {
        if let Some(date) = parse_date(&asset.captured_at) {
            if date.year() < now.year() && date.month() == now.month() {
                memory_map
                    .entry(date.format("%Y-%m").to_string())
                    .or_default()
                    .push(asset.clone());
            }
        }
    }
    let mut memories = memory_map
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(key, mut items)| {
            items.truncate(12);
            let year = key.get(0..4).unwrap_or("");
            DiscoveryGroup {
                id: format!("memory-{key}"),
                title: format!("Memórias de {year}"),
                detail: format!("{} registros deste período", items.len()),
                score: items.len() as f64,
                items,
                recommended_id: None,
                recommendation: None,
                place_key: None,
            }
        })
        .collect::<Vec<_>>();
    memories.sort_by(|a, b| b.id.cmp(&a.id));
    memories.truncate(12);
    let (places, trips) = location_groups(&conn, &by_id)?;
    let periods = {
        let mut statement=conn.prepare("SELECT substr(captured_at,1,7),COUNT(*) FROM assets WHERE substr(captured_at,1,7) GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' GROUP BY 1 ORDER BY 1 DESC LIMIT 60").map_err(|error|error.to_string())?;
        let result = statement
            .query_map([], |row| {
                let key: String = row.get(0)?;
                Ok(DiscoveryPeriod {
                    label: key.clone(),
                    key,
                    count: row.get(1)?,
                })
            })
            .map_err(|error| error.to_string())?;
        result
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?
    };
    let catalog_items = assets.len() as i64;
    let overview = DiscoveryOverview {
        indexed,
        indexable,
        similar,
        sequences,
        memories,
        places,
        trips,
        location_status: location_status(&conn)?,
        periods,
        coverage: DiscoveryCoverage {
            catalog_items,
            indexable_items: indexable,
            indexed_items: indexed,
            percent: if indexable == 0 {
                100.0
            } else {
                indexed as f64 * 100.0 / indexable as f64
            },
            generated_at: Utc::now().to_rfc3339(),
        },
    };
    let payload = serde_json::to_string(&overview).map_err(|error| error.to_string())?;
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(|error| error.to_string())?;
    let current_version: i64 = conn
        .pragma_query_value(None, "data_version", |row| row.get(0))
        .map_err(|error| error.to_string())?;
    if current_version == data_version {
        conn.execute("INSERT INTO discovery_snapshots(id,algorithm_version,payload,generated_at)VALUES(1,?1,?2,?3)ON CONFLICT(id)DO UPDATE SET algorithm_version=excluded.algorithm_version,payload=excluded.payload,generated_at=excluded.generated_at",params![ALGORITHM_VERSION,payload,Utc::now().to_rfc3339()]).map_err(|error|error.to_string())?;
    }
    conn.execute_batch("COMMIT")
        .map_err(|error| error.to_string())?;
    Ok(overview)
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn perceptual_distance_is_stable() {
        assert_eq!((0b1010_u64 ^ 0b1110_u64).count_ones(), 1);
    }
    #[test]
    fn internal_analysis_rejects_oversized_preview_dimensions() {
        let root = std::env::temp_dir().join(format!("lumina-analysis-limit-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("oversized.png");
        image::GrayImage::new(1025, 1).save(&path).unwrap();
        assert!(analyze(&path).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn date_parser_accepts_catalog_formats() {
        assert!(parse_date("2025-01-02T03:04:05+00:00").is_some());
        assert!(parse_date("2025-01-02T03:04:05").is_some());
        assert!(parse_date("2025-01-02").is_some());
    }

    #[test]
    fn burst_requires_temporal_camera_and_visual_coherence() {
        let item = |id: &str, captured_at: &str, camera: Option<&str>| DiscoveryItem {
            id: id.into(),
            filename: format!("{id}.jpg"),
            media_type: "photo".into(),
            captured_at: captured_at.into(),
            camera: camera.map(str::to_string),
            quality_score: None,
            visual_labels: vec![],
        };
        let first = item("a", "2026-01-02T14:30:00", Some("Canon"));
        let close = item("b", "2026-01-02T14:30:03", Some("Canon"));
        let different = item("c", "2026-01-02T14:30:06", Some("Canon"));
        let hashes = HashMap::from([
            ("a".into(), 0_u64),
            ("b".into(), 1_u64),
            ("c".into(), u64::MAX),
        ]);
        assert!(belongs_to_burst(&first, &close, &hashes));
        assert!(!belongs_to_burst(&close, &different, &hashes));
        assert!(!belongs_to_burst(
            &first,
            &item("d", "2026-01-02T14:30:01", Some("Nikon")),
            &hashes
        ));
    }
    #[test]
    fn location_v3_prefers_rich_phone_tags_and_uses_precise_cells() {
        let value = serde_json::json!({
            "City": "Campinas",
            "State": "SP",
            "Country": "Brasil",
            "Location": "Lagoa do Taquaral",
            "GeolocationCity": "São Paulo",
            "GPSHPositioningError": 7.5
        });
        assert_eq!(
            text_tag(&value, &["City", "GeolocationCity"]).as_deref(),
            Some("Campinas")
        );
        assert_eq!(
            text_tag(&value, &["Location"]).as_deref(),
            Some("Lagoa do Taquaral")
        );
        assert_eq!(number_tag(&value, &["GPSHPositioningError"]), Some(7.5));
        assert_ne!(cell_key(-22.9061, -47.0601), cell_key(-22.9081, -47.0601));
    }

    #[test]
    fn gps_records_form_local_places_and_trips_without_inference() {
        let _test = crate::discovery_work::TEST_LOCK.lock().unwrap();
        let root = std::env::temp_dir().join(format!("lumina-places-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "Teste".into(),
            master_path: root.to_string_lossy().into(),
            backup_path: root.join("backup").to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = db(&cfg).unwrap();
        for (index, date) in ["2026-01-01", "2026-01-02", "2026-01-03"]
            .into_iter()
            .enumerate()
        {
            conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,latitude,longitude,master_path,created_at)VALUES(?1,?2,?3,'photo','jpg',?4,'exif',1,-23.55,-46.63,?3,?4)",params![format!("a{index}"),format!("{:064x}",index+1),format!("a{index}.jpg"),date]).unwrap();
        }
        let items = all_items(&conn).unwrap();
        let by_id = items
            .into_iter()
            .map(|item| (item.id.clone(), item))
            .collect();
        let (places, trips) = location_groups(&conn, &by_id).unwrap();
        assert_eq!(places[0].score, 3.0);
        assert_eq!(trips[0].items.len(), 3);
        drop(conn);
        let resolved = resolve_locations(&cfg).unwrap();
        assert_eq!(resolved.approximate, 3);
        let found = overview(&cfg).unwrap();
        assert!(found.places[0].title.starts_with("Próximo de São Paulo"));
        assert_eq!(found.location_status.approximate, 3);
        assert!(found.trips[0].place_key.is_none());
        rename_location(&cfg, found.places[0].place_key.as_deref().unwrap(), "Casa").unwrap();
        assert_eq!(overview(&cfg).unwrap().places[0].title, "Casa");
        let resolved_again = resolve_locations(&cfg).unwrap();
        assert_eq!(resolved_again.resolved, 3);
        assert_eq!(overview(&cfg).unwrap().places[0].title, "Casa");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn local_index_finds_a_visual_pair_without_touching_sources() {
        let _test = crate::discovery_work::TEST_LOCK.lock().unwrap();
        let root = std::env::temp_dir().join(format!("lumina-discovery-{}", Uuid::new_v4()));
        let master = root.join("master");
        let backup = root.join("backup");
        std::fs::create_dir_all(&master).unwrap();
        std::fs::create_dir_all(&backup).unwrap();
        let first = master.join("first.png");
        let second = master.join("second.png");
        for (path, shift) in [(&first, 0_u8), (&second, 1_u8)] {
            let mut image = image::GrayImage::new(90, 80);
            for (x, y, pixel) in image.enumerate_pixels_mut() {
                *pixel = image::Luma([((x * 2 + y + shift as u32) % 255) as u8]);
            }
            image.save(path).unwrap();
        }
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "Teste".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = db(&cfg).unwrap();
        for (id, name, path, date) in [
            ("a", "first.png", &first, "2024-09-05"),
            ("b", "second.png", &second, "2024-09-05"),
        ] {
            conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES(?1,?2,?3,'photo','png',?4,'metadata',100,?5,?4)",params![id,id.repeat(64),name,date,path.to_string_lossy()]).unwrap();
        }
        drop(conn);
        let original = std::fs::read(&first).unwrap();
        let indexed = build_index(&cfg).unwrap();
        assert_eq!(indexed.indexed, 2);
        assert_eq!(
            build_index(&cfg).unwrap().indexed,
            0,
            "Índice incremental não deve reprocessar itens confirmados"
        );
        let found = overview(&cfg).unwrap();
        assert_eq!(found.indexed, 2);
        assert_eq!(found.similar.len(), 1);
        assert!(first.exists() && second.exists());
        assert_eq!(std::fs::read(&first).unwrap(), original);
        std::fs::remove_dir_all(root).unwrap();
    }
}
