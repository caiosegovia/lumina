//! Bounded temporal video/audio evidence. Sampling never proves equivalence,
//! decodability of every frame, or permission to retire a version.
use super::*;
use crate::process::{self, ProcessSpec};
use image::RgbImage;

const ALGORITHM: i64 = 1;
const SAMPLES: usize = 8;
pub(super) const SCHEMA: &str = "
CREATE TABLE video_profiles(content_id INTEGER PRIMARY KEY REFERENCES contents(id),algorithm INTEGER NOT NULL,duration REAL NOT NULL,has_audio INTEGER NOT NULL,complete INTEGER NOT NULL DEFAULT 0,samples_json TEXT NOT NULL,created_at TEXT NOT NULL,single_track INTEGER NOT NULL DEFAULT 1);
CREATE INDEX idx_video_duration ON video_profiles(complete,algorithm,duration,content_id);
CREATE TABLE video_jobs(id TEXT PRIMARY KEY,left_id INTEGER REFERENCES contents(id),right_id INTEGER REFERENCES contents(id),source_id TEXT REFERENCES source_roots(id),state TEXT NOT NULL,created_at TEXT NOT NULL,finished_at TEXT,last_error TEXT);
CREATE TABLE video_job_items(job_id TEXT NOT NULL REFERENCES video_jobs(id),content_id INTEGER NOT NULL REFERENCES contents(id),state TEXT NOT NULL DEFAULT 'pending',last_error TEXT,PRIMARY KEY(job_id,content_id));
CREATE INDEX idx_video_work ON video_job_items(job_id,state,content_id);
";

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Audio {
    energy: f64,
    envelope: Vec<f64>,
    spectrum: Vec<f64>,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Sample {
    at: f64,
    hash: u64,
    colors: Vec<u8>,
    texture: f64,
    audio: Option<Audio>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Profile {
    duration: f64,
    has_audio: bool,
    single_track: bool,
    samples: Vec<Sample>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    left_at: f64,
    right_at: f64,
    frame_distance: u32,
    color_difference: f64,
    visual: String,
    audio: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub classification: String,
    pub label: String,
    pub reasons: Vec<String>,
    pub cautions: Vec<String>,
    observations: Vec<Observation>,
    left_duration: f64,
    right_duration: f64,
    pub sampled: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub left_id: Option<i64>,
    pub right_id: Option<i64>,
    pub source_id: Option<String>,
    pub state: String,
    pub created_at: String,
    pub items: i64,
    pub completed: i64,
    pub failed: i64,
    pub samples: i64,
    pub last_error: Option<String>,
}

fn load(conn: &Connection, id: i64, complete: bool) -> Result<Option<Profile>> {
    let row: Option<(f64, bool, String,bool)> = conn.query_row(
        "SELECT duration,has_audio,samples_json,single_track FROM video_profiles WHERE content_id=?1 AND algorithm=?2 AND (?3=0 OR complete=1)",
        params![id, ALGORITHM, complete], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?,r.get(3)?)),
    ).optional().map_err(err)?;
    row.map(|(duration, has_audio, json, single_track)| {
        let samples: Vec<Sample> = serde_json::from_str(&json).map_err(err)?;
        if !duration.is_finite()
            || duration <= 0.
            || samples.len() > SAMPLES
            || (complete && samples.len() != SAMPLES)
            || samples.iter().enumerate().any(|(i, s)| {
                s.colors.len() != 48
                    || !s.texture.is_finite()
                    || s.texture < 0.
                    || !s.at.is_finite()
                    || (s.at - duration * (i as f64 + 0.5) / SAMPLES as f64).abs() > 0.001
                    || s.audio.is_some() != has_audio
                    || s.audio.as_ref().is_some_and(|a| {
                        !a.energy.is_finite()
                            || a.energy < 0.
                            || a.envelope.len() != 32
                            || a.spectrum.len() != 12
                            || a.envelope
                                .iter()
                                .chain(&a.spectrum)
                                .any(|v| !v.is_finite() || *v < 0. || *v > 1.001)
                    })
            })
        {
            return Err(
                "O perfil temporal está incompleto ou inválido. Atualize a análise do vídeo."
                    .into(),
            );
        }
        Ok(Profile {
            duration,
            has_audio,
            single_track,
            samples,
        })
    })
    .transpose()
}
fn save(conn: &Connection, id: i64, profile: &Profile) -> Result<()> {
    conn.execute("INSERT INTO video_profiles VALUES(?1,?2,?3,?4,?5,?6,?7,?8) ON CONFLICT(content_id) DO UPDATE SET algorithm=excluded.algorithm,duration=excluded.duration,has_audio=excluded.has_audio,complete=excluded.complete,samples_json=excluded.samples_json,created_at=excluded.created_at,single_track=excluded.single_track",
        params![id, ALGORITHM, profile.duration, profile.has_audio, profile.samples.len()==SAMPLES, serde_json::to_string(&profile.samples).map_err(err)?,now(),profile.single_track]).map_err(err)?;
    Ok(())
}
fn frame(bytes: &[u8], at: f64) -> Result<Sample> {
    let image = RgbImage::from_raw(32, 32, bytes.to_vec())
        .ok_or("Não foi possível decodificar um dos quadros amostrados.")?;
    let mut colors = vec![];
    for y in 0..4 {
        for x in 0..4 {
            for channel in 0..3 {
                let mut sum = 0u32;
                for dy in 0..8 {
                    for dx in 0..8 {
                        sum += image.get_pixel(x * 8 + dx, y * 8 + dy)[channel] as u32;
                    }
                }
                colors.push((sum / 64) as u8);
            }
        }
    }
    let luminance: Vec<f64> = image
        .pixels()
        .map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 765.)
        .collect();
    let mean = luminance.iter().sum::<f64>() / luminance.len() as f64;
    let texture =
        (luminance.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / luminance.len() as f64).sqrt();
    Ok(Sample {
        at,
        hash: crate::discovery::difference_hash(&image::DynamicImage::ImageRgb8(image)),
        colors,
        texture,
        audio: None,
    })
}
fn audio(bytes: &[u8]) -> Result<Audio> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(2) || bytes.len() > 32000 {
        return Err("O trecho de áudio amostrado não pôde ser lido.".into());
    }
    let pcm: Vec<f64> = bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.)
        .collect();
    let energy = pcm.iter().map(|v| v * v).sum::<f64>() / pcm.len() as f64;
    let mut envelope: Vec<f64> = (0..32)
        .map(|i| {
            let c = &pcm[i * pcm.len() / 32..(i + 1) * pcm.len() / 32];
            (c.iter().map(|v| v * v).sum::<f64>() / c.len().max(1) as f64).sqrt()
        })
        .collect();
    let max = envelope.iter().copied().fold(0f64, f64::max).max(1e-8);
    for value in &mut envelope {
        *value /= max;
    }
    let mut spectrum = vec![];
    for hz in [
        100., 200., 300., 400., 500., 650., 800., 1000., 1300., 1700., 2300., 3000.,
    ] {
        let coefficient = 2. * (std::f64::consts::TAU * hz / 8000.).cos();
        let mut power = 0.;
        for block in pcm.chunks(512) {
            let (mut a, mut b) = (0., 0.);
            for value in block {
                let next = value + coefficient * a - b;
                b = a;
                a = next;
            }
            power += (a * a + b * b - coefficient * a * b).max(0.);
        }
        spectrum.push(power.sqrt());
    }
    let sum = spectrum.iter().sum::<f64>().max(1e-8);
    for value in &mut spectrum {
        *value /= sum;
    }
    Ok(Audio {
        energy,
        envelope,
        spectrum,
    })
}
fn audio_relation(a: Option<&Audio>, b: Option<&Audio>, has_audio: (bool, bool)) -> &'static str {
    match (a, b) {
        (None, None) if !has_audio.0 && !has_audio.1 => "absent",
        (Some(_), None) | (None, Some(_)) => "different",
        (Some(a), Some(b)) => {
            if a.energy < 1e-7 && b.energy < 1e-7 {
                return "uncertain";
            }
            if a.energy < 1e-7 || b.energy < 1e-7 {
                return "different";
            }
            let spectrum = a
                .spectrum
                .iter()
                .zip(&b.spectrum)
                .map(|(x, y)| (x - y).abs())
                .sum::<f64>()
                / 2.;
            let envelope = a
                .envelope
                .iter()
                .zip(&b.envelope)
                .map(|(x, y)| (x - y).abs())
                .sum::<f64>()
                / a.envelope.len().max(1) as f64;
            let db = (10. * (a.energy / b.energy).log10()).abs();
            if spectrum > 0.25 || envelope > 0.3 || db > 4. {
                "different"
            } else if spectrum < 0.12 && envelope < 0.15 && db < 2. {
                "close"
            } else {
                "uncertain"
            }
        }
        _ => "uncertain",
    }
}
fn compare(a: &Profile, b: &Profile) -> Report {
    let observations: Vec<_> = a
        .samples
        .iter()
        .zip(&b.samples)
        .map(|(a_sample, b_sample)| {
            let distance = (a_sample.hash ^ b_sample.hash).count_ones();
            let color = a_sample
                .colors
                .iter()
                .zip(&b_sample.colors)
                .map(|(x, y)| (*x as f64 - *y as f64).abs() / 255.)
                .sum::<f64>()
                / 48.;
            let visual = if distance > 12 || color > 0.12 {
                "different"
            } else if a_sample.texture < 0.02 || b_sample.texture < 0.02 {
                "uncertain"
            } else if distance <= 7 && color < 0.06 {
                "close"
            } else {
                "uncertain"
            };
            Observation {
                left_at: a_sample.at,
                right_at: b_sample.at,
                frame_distance: distance,
                color_difference: color,
                visual: visual.into(),
                audio: audio_relation(
                    a_sample.audio.as_ref(),
                    b_sample.audio.as_ref(),
                    (a.has_audio, b.has_audio),
                )
                .into(),
            }
        })
        .collect();
    let duration =
        (a.duration - b.duration).abs() > 0.25f64.max(a.duration.max(b.duration) * 0.005);
    let visual = observations.iter().any(|o| o.visual == "different");
    let audio = a.has_audio != b.has_audio || observations.iter().any(|o| o.audio == "different");
    let close = a.single_track
        && b.single_track
        && observations.len() == SAMPLES
        && observations
            .iter()
            .all(|o| o.visual == "close" && ["close", "absent"].contains(&o.audio.as_str()));
    let (classification, label) = if duration {
        ("duration_change", "Durações diferentes")
    } else if visual {
        ("visual_change", "Diferenças visuais em momentos amostrados")
    } else if audio {
        ("audio_change", "Possível diferença de áudio")
    } else if close {
        (
            "possible_recompression",
            "Possível recompressão do vídeo completo",
        )
    } else {
        ("uncertain", "A amostragem não permite concluir")
    };
    let mut reasons = vec![format!(
        "{} momentos distribuídos pelos vídeos foram comparados.",
        observations.len()
    )];
    if duration {
        reasons.push(format!(
            "Durações registradas: {:.3} s e {:.3} s.",
            a.duration, b.duration
        ));
    }
    if visual {
        reasons.push("Há diferenças de imagem em pelo menos um momento. Preserve as versões até comparar o conteúdo.".into());
    }
    if audio {
        reasons.push(
            "Presença, espectro, volume ou dinâmica do áudio diferem nos trechos consultados."
                .into(),
        );
    }
    if close {
        reasons.push("Imagem e áudio amostrados são próximos; isso sugere uma relação a conferir, sem provar redundância.".into());
    }
    if !a.single_track || !b.single_track {
        reasons.push("Há múltiplas faixas de imagem ou áudio. Somente as primeiras faixas de vídeo e áudio foram amostradas; outras faixas, legendas e anexos exigem revisão própria.".into());
    }
    Report {classification:classification.into(),label:label.into(),reasons,cautions:vec!["Análise por amostra: trechos não consultados podem conter mudanças de montagem, imagem, legenda ou áudio. Não é uma conferência integral do vídeo.".into(),"Momentos são aproximados, sem alinhamento automático de offsets ou busca de subclipes. Nenhuma escolha de preservação, vínculo ou substituição é alterada.".into()],observations,left_duration:a.duration,right_duration:b.duration,sampled:true}
}

impl Workspace {
    pub fn video_report(&self, left: i64, right: i64) -> Result<Option<Report>> {
        let conn = self.open()?;
        if left == right {
            return Err("Escolha dois vídeos diferentes.".into());
        }
        Ok(load(&conn, left, true)?
            .zip(load(&conn, right, true)?)
            .map(|(a, b)| compare(&a, &b)))
    }
    pub fn start_video_analysis(
        &self,
        pair: Option<(i64, i64)>,
        source: Option<&str>,
    ) -> Result<String> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa atual antes da análise de vídeos.".into());
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let id = Uuid::new_v4().to_string();
        if let Some((left, right)) = pair {
            if left == right {
                return Err("Escolha dois vídeos diferentes.".into());
            }
            for c in [left, right] {
                if review::content(&tx, c)?.family.as_deref() != Some("video") {
                    return Err("A comparação temporal requer dois vídeos.".into());
                }
            }
        }
        tx.execute("INSERT INTO video_jobs(id,left_id,right_id,source_id,state,created_at)VALUES(?1,?2,?3,?4,'running',?5)",params![id,pair.map(|p|p.0),pair.map(|p|p.1),source,now()]).map_err(err)?;
        if let Some((left, right)) = pair {
            for c in [left, right] {
                tx.execute(
                    "INSERT INTO video_job_items(job_id,content_id)VALUES(?1,?2)",
                    params![id, c],
                )
                .map_err(err)?;
            }
        } else {
            tx.execute("INSERT INTO video_job_items(job_id,content_id) SELECT ?1,c.id FROM contents c JOIN content_media m ON m.content_id=c.id WHERE m.family='video' AND EXISTS(SELECT 1 FROM source_files f WHERE f.content_id=c.id AND f.state='observed' AND (?2 IS NULL OR f.source_id=?2))",params![id,source]).map_err(err)?;
        }
        let count: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM video_job_items WHERE job_id=?1",
                [&id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if count == 0 {
            return Err("Não há vídeos analisados neste contexto de fontes.".into());
        }
        tx.commit().map_err(err)?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(id)
    }
    pub fn resume_video_analysis(&self, id: &str) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa atual.".into());
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        if tx.execute("UPDATE video_jobs SET state='running',finished_at=NULL,last_error=NULL WHERE id=?1 AND state IN('paused','interrupted','incomplete')",[id]).map_err(err)?!=1 {return Err("Esta análise não pode ser retomada.".into());}
        tx.execute("UPDATE video_job_items SET state='pending',last_error=NULL WHERE job_id=?1 AND state<>'completed'",[id]).map_err(err)?;
        tx.commit().map_err(err)?;
        notices::next_attempt(&conn, "video", id)?;
        *active = Some((id.into(), CancellationToken::default()));
        Ok(())
    }
    fn sample_video(&self, id: i64, cancel: &CancellationToken) -> Result<()> {
        let conn = self.open()?;
        if load(&conn, id, true).unwrap_or(None).is_some() {
            return Ok(());
        }
        let resolved = self.resolve_content(id, cancel)?;
        let path = resolved.path.to_string_lossy().into_owned();
        let raw = process::run(
            ProcessSpec::new("FFprobe", "ffprobe").args([
                "-v",
                "error",
                "-show_streams",
                "-show_format",
                "-of",
                "json",
                &path,
            ]),
            cancel,
        )
        .map_err(|e| e.message)?;
        let probe: serde_json::Value = serde_json::from_slice(&raw.stdout).map_err(err)?;
        let streams = probe["streams"]
            .as_array()
            .ok_or("Não foi possível ler os streams do vídeo.")?;
        let mut moving = streams
            .iter()
            .filter(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
        let video = moving
            .next()
            .ok_or("Nenhuma faixa de vídeo em movimento foi encontrada.")?;
        let video_map = format!(
            "0:{}",
            video["index"]
                .as_u64()
                .ok_or("Faixa de vídeo sem índice válido.")?
        );
        let audio_count = streams
            .iter()
            .filter(|s| s["codec_type"] == "audio")
            .count();
        let single_track = moving.next().is_none() && audio_count <= 1;
        let duration = probe["format"]["duration"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|s| s.is_finite() && *s > 0. && *s <= 604800.)
            .ok_or("O vídeo não tem duração utilizável para a amostragem.")?;
        let has_audio = audio_count > 0;
        let mut profile = load(&conn, id, false)
            .unwrap_or(None)
            .filter(|p| (p.duration - duration).abs() < 0.001 && p.has_audio == has_audio)
            .unwrap_or(Profile {
                duration,
                has_audio,
                single_track,
                samples: vec![],
            });
        for index in profile.samples.len()..SAMPLES {
            if cancel.is_cancelled() {
                return Err("Análise de vídeo pausada.".into());
            }
            let at = duration * (index as f64 + 0.5) / SAMPLES as f64;
            let seek = format!("{at:.6}");
            let output = process::run(
                ProcessSpec::new("FFmpeg", "ffmpeg")
                    .args([
                        "-v",
                        "error",
                        "-nostdin",
                        "-threads",
                        "1",
                        "-ss",
                        &seek,
                        "-i",
                        &path,
                        "-map",
                        &video_map,
                        "-frames:v",
                        "1",
                        "-vf",
                        "scale=32:32",
                        "-filter_threads",
                        "1",
                        "-pix_fmt",
                        "rgb24",
                        "-f",
                        "rawvideo",
                        "pipe:1",
                    ])
                    .timeout(Duration::from_secs(45)),
                cancel,
            )
            .map_err(|e| e.message)?;
            let mut sample = frame(&output.stdout, at)?;
            if has_audio {
                let start = (at - 1.).max(0.).min((duration - 2.).max(0.));
                let length = 2f64.min(duration - start);
                let pcm = process::run(
                    ProcessSpec::new("FFmpeg", "ffmpeg")
                        .args([
                            "-v",
                            "error",
                            "-nostdin",
                            "-threads",
                            "1",
                            "-ss",
                            &format!("{start:.6}"),
                            "-i",
                            &path,
                            "-map",
                            "0:a:0",
                            "-t",
                            &format!("{length:.6}"),
                            "-vn",
                            "-ac",
                            "1",
                            "-ar",
                            "8000",
                            "-f",
                            "s16le",
                            "pipe:1",
                        ])
                        .timeout(Duration::from_secs(45)),
                    cancel,
                )
                .map_err(|e| e.message)?;
                sample.audio = Some(audio(&pcm.stdout)?);
            }
            profile.samples.push(sample);
            save(&conn, id, &profile)?;
            crate::resource::background_checkpoint(cancel)?;
        }
        Ok(())
    }
    pub fn execute_video_analysis(&self, id: &str) {
        let token = self.active.lock().ok().and_then(|a| {
            a.as_ref()
                .filter(|(key, _)| key == id)
                .map(|(_, c)| c.clone())
        });
        let Some(token) = token else {
            return;
        };
        let result = (|| -> Result<()> {
            let conn = self.open()?;
            loop {
                if token.is_cancelled() {
                    return Err("Análise de vídeo pausada.".into());
                }
                let next:Option<i64>=conn.query_row("SELECT content_id FROM video_job_items WHERE job_id=?1 AND state='pending' ORDER BY content_id LIMIT 1",[id],|r|r.get(0)).optional().map_err(err)?;
                let Some(content) = next else {
                    break;
                };
                let result = self.sample_video(content, &token);
                if token.is_cancelled() {
                    return Err("Análise de vídeo pausada.".into());
                }
                conn.execute("UPDATE video_job_items SET state=?3,last_error=?4 WHERE job_id=?1 AND content_id=?2",params![id,content,if result.is_ok(){"completed"}else{"failed"},result.err()]).map_err(err)?;
            }
            conn.execute("UPDATE video_jobs SET state=CASE WHEN EXISTS(SELECT 1 FROM video_job_items WHERE job_id=?1 AND state='failed') THEN 'incomplete' ELSE 'completed' END,finished_at=?2,last_error=(SELECT last_error FROM video_job_items WHERE job_id=?1 AND state='failed' ORDER BY content_id LIMIT 1) WHERE id=?1",params![id,now()]).map_err(err)?;
            Ok(())
        })();
        if let Err(error) = result {
            if let Ok(conn) = self.open() {
                let _ = conn.execute(
                    "UPDATE video_jobs SET state=?2,last_error=?3 WHERE id=?1",
                    params![
                        id,
                        if token.is_cancelled() {
                            "paused"
                        } else {
                            "incomplete"
                        },
                        error
                    ],
                );
            }
        }
        if let Ok(mut active) = self.active.lock() {
            if active.as_ref().is_some_and(|(key, _)| key == id) {
                *active = None;
            }
        }
    }
    pub fn video_jobs(&self) -> Result<Vec<Job>> {
        let conn = self.open()?;
        let mut stmt=conn.prepare("SELECT j.id,j.left_id,j.right_id,j.source_id,j.state,j.created_at,COUNT(i.content_id),COALESCE(SUM(i.state='completed'),0),COALESCE(SUM(i.state='failed'),0),COALESCE(SUM(json_array_length(p.samples_json)),0),j.last_error FROM (SELECT * FROM video_jobs ORDER BY rowid DESC LIMIT 10) j LEFT JOIN video_job_items i ON i.job_id=j.id LEFT JOIN video_profiles p ON p.content_id=i.content_id AND p.algorithm=1 GROUP BY j.id ORDER BY j.created_at DESC,j.id").map_err(err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Job {
                    id: r.get(0)?,
                    left_id: r.get(1)?,
                    right_id: r.get(2)?,
                    source_id: r.get(3)?,
                    state: r.get(4)?,
                    created_at: r.get(5)?,
                    items: r.get(6)?,
                    completed: r.get(7)?,
                    failed: r.get(8)?,
                    samples: r.get(9)?,
                    last_error: r.get(10)?,
                })
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(rows)
    }
}
pub(super) fn candidates(conn: &Connection, id: i64, after: i64) -> Result<Vec<i64>> {
    let mut stmt=conn.prepare("SELECT b.content_id FROM video_profiles a JOIN video_profiles b ON b.complete=1 AND b.algorithm=a.algorithm AND b.duration BETWEEN a.duration*0.995-0.25 AND a.duration/0.995+0.25 WHERE a.content_id=?1 AND a.complete=1 AND a.algorithm=?2 AND b.content_id>?3 AND b.content_id<>a.content_id ORDER BY b.content_id LIMIT 51").map_err(err)?;
    let rows = stmt
        .query_map(params![id, ALGORITHM, after], |r| r.get(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(rows)
}
pub(super) fn cached_report(conn: &Connection, left: i64, right: i64) -> Result<Option<Report>> {
    Ok(load(conn, left, true)?
        .zip(load(conn, right, true)?)
        .map(|(a, b)| compare(&a, &b)))
}

#[tauri::command]
pub async fn start_global_video_comparison(
    left: i64,
    right: i64,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    let id = blocking({
        let w = w.clone();
        move || w.start_video_analysis(Some((left, right)), None)
    })
    .await?;
    let worker = id.clone();
    tauri::async_runtime::spawn_blocking(move || w.execute_video_analysis(&worker));
    Ok(id)
}
#[tauri::command]
pub async fn start_global_video_index(
    source_id: Option<String>,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    let id = blocking({
        let w = w.clone();
        move || w.start_video_analysis(None, source_id.as_deref())
    })
    .await?;
    let worker = id.clone();
    tauri::async_runtime::spawn_blocking(move || w.execute_video_analysis(&worker));
    Ok(id)
}
#[tauri::command]
pub async fn resume_global_video_analysis(
    id: String,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    let worker = id.clone();
    blocking({
        let w = w.clone();
        move || w.resume_video_analysis(&id)
    })
    .await?;
    tauri::async_runtime::spawn_blocking(move || w.execute_video_analysis(&worker));
    Ok(())
}
#[tauri::command]
pub async fn global_video_report(
    left: i64,
    right: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Option<Report>> {
    let w = state.inner().clone();
    blocking(move || w.video_report(left, right)).await
}
#[tauri::command]
pub async fn global_video_jobs(state: tauri::State<'_, Shared>) -> Result<Vec<Job>> {
    let w = state.inner().clone();
    blocking(move || w.video_jobs()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f64, amplitude: f64) -> Audio {
        let pcm = (0..16000)
            .flat_map(|i| {
                (((std::f64::consts::TAU * hz * i as f64 / 8000.).sin() * amplitude * 32767.)
                    .round() as i16)
                    .to_le_bytes()
            })
            .collect::<Vec<_>>();
        audio(&pcm).unwrap()
    }
    fn profile() -> Profile {
        let rgb = (0..32 * 32)
            .flat_map(|i| [(i % 32 * 7) as u8, (i / 32 * 7) as u8, 100])
            .collect::<Vec<_>>();
        Profile {
            duration: 8.,
            has_audio: true,
            single_track: true,
            samples: (0..8)
                .map(|i| {
                    let mut sample = frame(&rgb, i as f64 + 0.5).unwrap();
                    sample.audio = Some(tone(400., 0.3));
                    sample
                })
                .collect(),
        }
    }
    #[test]
    fn audio_features_detect_pitch_volume_and_presence_without_treating_silence_as_equality() {
        let a = tone(400., 0.3);
        let equal = tone(400., 0.3);
        let pitch = tone(1000., 0.3);
        let volume = tone(400., 0.03);
        let silence = tone(400., 0.);
        assert_eq!(
            audio_relation(Some(&a), Some(&equal), (true, true)),
            "close"
        );
        assert_eq!(
            audio_relation(Some(&a), Some(&pitch), (true, true)),
            "different"
        );
        assert_eq!(
            audio_relation(Some(&a), Some(&volume), (true, true)),
            "different"
        );
        assert_eq!(
            audio_relation(Some(&a), Some(&silence), (true, true)),
            "different"
        );
        assert_eq!(
            audio_relation(Some(&silence), Some(&silence), (true, true)),
            "uncertain"
        );
        assert_eq!(audio_relation(None, None, (false, false)), "absent");
    }
    #[test]
    fn all_temporal_samples_are_required_and_a_late_visual_change_blocks_recompression() {
        let original = profile();
        let mut other = original.clone();
        assert_eq!(
            compare(&original, &other).classification,
            "possible_recompression"
        );
        other.samples[6].colors = vec![0; 48];
        assert_eq!(compare(&original, &other).classification, "visual_change");
        other = original.clone();
        other.samples.pop();
        assert_eq!(compare(&original, &other).classification, "uncertain");
        other = original.clone();
        other.single_track = false;
        assert_eq!(compare(&original, &other).classification, "uncertain");
        other = original.clone();
        other.duration += 1.;
        assert_eq!(compare(&original, &other).classification, "duration_change");
    }
    #[test]
    fn low_texture_and_silence_remain_inconclusive_and_corrupt_profiles_are_rejected() {
        let mut a = profile();
        for sample in &mut a.samples {
            sample.texture = 0.;
        }
        assert_eq!(compare(&a, &a).classification, "uncertain");
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE contents(id INTEGER PRIMARY KEY);INSERT INTO contents VALUES(1);CREATE TABLE source_roots(id TEXT PRIMARY KEY);").unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        save(&conn, 1, &profile()).unwrap();
        assert!(load(&conn, 1, true).unwrap().is_some());
        a = profile();
        a.samples[0].audio.as_mut().unwrap().spectrum.clear();
        save(&conn, 1, &a).unwrap();
        assert!(load(&conn, 1, true).is_err());
    }
    #[test]
    fn duration_candidates_are_bounded_and_keyset_pagination_does_not_skip_near_duration_profiles()
    {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE contents(id INTEGER PRIMARY KEY);CREATE TABLE source_roots(id TEXT PRIMARY KEY);").unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        let profile = profile();
        for id in 1..=130 {
            conn.execute("INSERT INTO contents VALUES(?1)", [id])
                .unwrap();
            save(&conn, id, &profile).unwrap();
        }
        let mut ids = vec![];
        let mut after = 0;
        loop {
            let page = candidates(&conn, 1, after).unwrap();
            assert!(page.len() <= 51);
            let more = page.len() > 50;
            ids.extend(page.into_iter().take(50));
            if !more {
                break;
            }
            after = *ids.last().unwrap();
        }
        assert_eq!(ids, (2..=130).collect::<Vec<_>>());
        conn.execute(
            "UPDATE video_profiles SET duration=800 WHERE content_id=2",
            [],
        )
        .unwrap();
        assert!(!candidates(&conn, 1, 0).unwrap().contains(&2));
    }
}
