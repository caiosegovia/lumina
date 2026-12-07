//! Approved physical copies. Sources are only read; cloud protection is a
//! separate condition and is never inferred from a physical SHA-256 check.
use super::library_view::archive_revision as revision;
use super::review::content;
use super::*;
use std::path::Component;
pub(super) const SCHEMA:&str="
ALTER TABLE source_roots ADD COLUMN area TEXT NOT NULL DEFAULT 'personal' CHECK(area IN('personal','whatsapp'));
CREATE TABLE archive_volumes(id TEXT PRIMARY KEY,name TEXT NOT NULL,path TEXT NOT NULL,volume_id TEXT NOT NULL UNIQUE,relative_path TEXT NOT NULL);
CREATE TABLE archive_files(content_id INTEGER PRIMARY KEY REFERENCES contents(id),volume_id TEXT NOT NULL REFERENCES archive_volumes(id),relative_path TEXT NOT NULL,verified_at TEXT NOT NULL,UNIQUE(volume_id,relative_path));
CREATE TABLE archive_plans(id TEXT PRIMARY KEY,source_id TEXT REFERENCES source_roots(id),revision INTEGER NOT NULL,state TEXT NOT NULL,phase TEXT NOT NULL,cursor INTEGER NOT NULL DEFAULT 0,created_at TEXT NOT NULL,approved_at TEXT,last_error TEXT,pending_decisions INTEGER NOT NULL,excluded INTEGER NOT NULL);
CREATE TABLE archive_plan_items(id INTEGER PRIMARY KEY,plan_id TEXT NOT NULL REFERENCES archive_plans(id),content_id INTEGER NOT NULL REFERENCES contents(id),volume_id TEXT REFERENCES archive_volumes(id),relative_path TEXT,state TEXT NOT NULL DEFAULT 'pending',bytes INTEGER NOT NULL,is_new INTEGER NOT NULL,warning TEXT,last_error TEXT,UNIQUE(plan_id,content_id));
CREATE INDEX idx_archive_plan_work ON archive_plan_items(plan_id,state,id);
";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveVolume {
    pub id: String,
    pub name: String,
    pub path: String,
    pub connected: bool,
    pub available: Option<u64>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub id: String,
    pub source_id: Option<String>,
    pub state: String,
    pub phase: String,
    pub created_at: String,
    pub last_error: Option<String>,
    pub items: i64,
    pub bytes: i64,
    pub new_bytes: i64,
    pub verified: i64,
    pub failed: i64,
    pub blocked: i64,
    pub pending_decisions: i64,
    pub excluded: i64,
    pub destinations: Vec<Distribution>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Distribution {
    pub name: String,
    pub period: String,
    pub items: i64,
    pub bytes: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub id: i64,
    pub content: Content,
    pub destination: Option<String>,
    pub volume_name: Option<String>,
    pub state: String,
    pub warning: Option<String>,
    pub last_error: Option<String>,
}
struct ConnectedVolume {
    id: String,
    root: PathBuf,
    available: u64,
}
// Keep a period together when capacity permits. Existing placement is an
// affinity, never permission to overfill a volume or move verified files.
fn choose_volume(
    volumes: &[ConnectedVolume],
    affinity: &[(String, i64)],
    remaining: u64,
    bytes: u64,
) -> Option<usize> {
    let score = |v: &ConnectedVolume| {
        affinity
            .iter()
            .find(|(id, _)| id == &v.id)
            .map(|(_, count)| *count)
            .unwrap_or(0)
    };
    let select = |required| {
        volumes
            .iter()
            .enumerate()
            .filter(|(_, v)| v.available >= required)
            .max_by_key(|(_, v)| (score(v), v.available, std::cmp::Reverse(v.id.clone())))
            .map(|(i, _)| i)
    };
    select(remaining.max(bytes)).or_else(|| select(bytes))
}
fn remaining_periods(
    conn: &Connection,
    plan: &str,
    source: Option<&str>,
) -> Result<std::collections::BTreeMap<String, u64>> {
    let mut stmt=conn.prepare("SELECT CASE WHEN EXISTS(SELECT 1 FROM source_files f JOIN source_roots r ON r.id=f.source_id WHERE f.content_id=c.id AND r.area='personal') THEN 'Pessoal/' ELSE 'WhatsApp/' END || CASE WHEN s.captured IS NULL THEN 'Sem data' ELSE replace(substr(s.captured,1,7),'-','/') END,SUM(c.bytes) FROM contents c JOIN preservation p ON p.content_id=c.id AND p.value='preserve' JOIN content_search s ON s.content_id=c.id WHERE NOT EXISTS(SELECT 1 FROM archive_files a WHERE a.content_id=c.id) AND NOT EXISTS(SELECT 1 FROM archive_plan_items i WHERE i.plan_id=?1 AND i.content_id=c.id) AND EXISTS(SELECT 1 FROM source_files f WHERE f.content_id=c.id AND f.state='observed' AND (?2 IS NULL OR f.source_id=?2)) GROUP BY 1").map_err(err)?;
    let rows = stmt
        .query_map(params![plan, source], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1).and_then(|value| {
                    u64::try_from(value)
                        .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(1, value))
                })?,
            ))
        })
        .map_err(err)?
        .collect::<std::result::Result<_, _>>()
        .map_err(err)?;
    Ok(rows)
}
fn period_affinity(conn: &Connection, plan: &str, folder: &str) -> Result<Vec<(String, i64)>> {
    let mut stmt=conn.prepare("SELECT volume_id,COUNT(*) FROM(SELECT volume_id,relative_path FROM archive_files UNION ALL SELECT volume_id,relative_path FROM archive_plan_items WHERE plan_id=?1 AND is_new=1) WHERE substr(relative_path,1,length(?2)+1)=?2||'/' GROUP BY volume_id").map_err(err)?;
    let rows = stmt
        .query_map(params![plan, folder], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<std::result::Result<_, _>>()
        .map_err(err)?;
    Ok(rows)
}
#[cfg(test)]
mod allocation_tests {
    use super::*;
    fn volumes() -> Vec<ConnectedVolume> {
        vec![
            ConnectedVolume {
                id: "small".into(),
                root: PathBuf::new(),
                available: 40,
            },
            ConnectedVolume {
                id: "large".into(),
                root: PathBuf::new(),
                available: 100,
            },
        ]
    }
    #[test]
    fn period_capacity_beats_registration_order_and_unusable_affinity() {
        let v = volumes();
        assert_eq!(choose_volume(&v, &[], 70, 20), Some(1));
        assert_eq!(choose_volume(&v, &[("small".into(), 50)], 70, 20), Some(1));
        assert_eq!(choose_volume(&v, &[("small".into(), 50)], 30, 20), Some(0));
        assert_eq!(choose_volume(&v, &[("small".into(), 50)], 200, 50), Some(1));
        assert_eq!(choose_volume(&v, &[], 200, 101), None);
    }
}
fn resolve_volume(conn: &Connection, id: &str) -> Result<PathBuf> {
    let (path, expected): (String, String) = conn
        .query_row(
            "SELECT path,volume_id FROM archive_volumes WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(err)?;
    let root = canonical_root(Path::new(&path))?;
    if volume::identify(&root)?.id != expected {
        return Err("A unidade conectada não corresponde ao disco do acervo.".into());
    }
    Ok(root)
}
pub(super) fn archive_media(conn: &Connection, id: i64) -> Result<Option<(PathBuf, String)>> {
    let entry:Option<(String,String,String)>=conn.query_row("SELECT f.volume_id,f.relative_path,v.name FROM archive_files f JOIN archive_volumes v ON v.id=f.volume_id WHERE f.content_id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(err)?;
    entry
        .map(|(volume, path, name)| {
            let root = resolve_volume(conn, &volume)?;
            Ok((safe_join(&root, &path, false)?, format!("Acervo — {name}")))
        })
        .transpose()
}
pub(super) fn safe_join(root: &Path, relative: &str, create_parent: bool) -> Result<PathBuf> {
    let path = Path::new(relative);
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err("Caminho de destino inválido no plano.".into());
    }
    let mut parent = root.to_path_buf();
    let parts: Vec<_> = path.components().collect();
    for part in parts.iter().take(parts.len() - 1) {
        parent.push(part.as_os_str());
        if !parent.exists() && create_parent {
            fs::create_dir(&parent).map_err(err)?;
        }
        if !canonical_root(&parent)?.starts_with(root) {
            return Err("O destino contém um link ou saiu do disco aprovado.".into());
        }
    }
    let destination = root.join(path);
    if let Ok(meta) = fs::symlink_metadata(&destination) {
        if is_link(&meta) || !meta.is_file() {
            return Err("O destino é um link ou não é um arquivo comum.".into());
        }
    }
    Ok(destination)
}
fn clean_name(name: &str) -> String {
    let mut value: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
        .take(70)
        .collect();
    value = value.trim_matches([' ', '.']).to_string();
    if value.is_empty() {
        "midia".into()
    } else {
        value
    }
}
fn destination_name(conn: &Connection, id: i64, c: &Content) -> Result<String> {
    if c.sha256.len() != 64 || !c.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Identidade de conteúdo inválida.".into());
    }
    let json: Option<String> = conn
        .query_row(
            "SELECT report_json FROM content_media WHERE content_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let report =
        json.and_then(|j| serde_json::from_str::<crate::source_media::Inspection>(&j).ok());
    let period = report
        .as_ref()
        .and_then(|r| r.fields.iter().find(|f| f.key == "capturedAt"))
        .and_then(|f| f.value.as_str())
        .and_then(|date| {
            let prefix = date.get(..7)?;
            let bytes = prefix.as_bytes();
            if bytes[4] == b'-'
                && bytes
                    .iter()
                    .enumerate()
                    .all(|(i, b)| i == 4 || b.is_ascii_digit())
            {
                Some(prefix.replace('-', "/"))
            } else {
                None
            }
        })
        .unwrap_or_else(|| "Sem data".into());
    let personal:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM source_files f JOIN source_roots s ON s.id=f.source_id WHERE f.content_id=?1 AND s.area='personal')",[id],|r|r.get(0)).map_err(err)?;
    let path = Path::new(&c.filename);
    let stem = clean_name(path.file_stem().and_then(|s| s.to_str()).unwrap_or("midia"));
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .filter(|s| s.len() <= 16 && s.bytes().all(|b| b.is_ascii_alphanumeric()))
        .unwrap_or("bin")
        .to_ascii_lowercase();
    Ok(format!(
        "{}/{period}/{stem}.{ext}",
        if personal { "Pessoal" } else { "WhatsApp" },
    ))
}
impl Workspace {
    pub fn register_archive(&self, path: &str, name: &str) -> Result<String> {
        let root = canonical_root(Path::new(path))?;
        let local = fs::canonicalize(&self.root).map_err(err)?;
        if root.starts_with(&local) || local.starts_with(&root) {
            return Err("Escolha uma pasta fora do catálogo local.".into());
        }
        let conn = self.open()?;
        let identity = volume::identify(&root)?;
        let relative = volume::relative_path(&root)?;
        let mut stmt = conn
            .prepare("SELECT relative_path FROM source_roots WHERE volume_id=?1")
            .map_err(err)?;
        for row in stmt
            .query_map([&identity.id], |r| r.get::<_, String>(0))
            .map_err(err)?
        {
            let source = PathBuf::from(row.map_err(err)?);
            if relative.starts_with(&source) || source.starts_with(&relative) {
                return Err("O destino não pode conter uma fonte nem ficar dentro de uma fonte. Use uma pasta separada para o acervo.".into());
            }
        }
        let known: Option<(String, String)> = conn
            .query_row(
                "SELECT id,relative_path FROM archive_volumes WHERE volume_id=?1",
                [&identity.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(err)?;
        if let Some((id, known)) = known {
            if relative != Path::new(&known) {
                return Err("Este disco já possui uma pasta de acervo cadastrada. Reconecte a pasta original para manter os caminhos estáveis.".into());
            }
            conn.execute(
                "UPDATE archive_volumes SET path=?2,name=?3 WHERE id=?1",
                params![id, root.to_string_lossy(), name.trim()],
            )
            .map_err(err)?;
            return Ok(id);
        }
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO archive_volumes VALUES(?1,?2,?3,?4,?5)",
            params![
                id,
                if name.trim().is_empty() {
                    &identity.label
                } else {
                    name.trim()
                },
                root.to_string_lossy(),
                identity.id,
                relative.to_string_lossy()
            ],
        )
        .map_err(err)?;
        Ok(id)
    }
    pub fn archive_volumes(&self) -> Result<Vec<ArchiveVolume>> {
        let conn = self.open()?;
        let mut s = conn
            .prepare("SELECT id,name,path FROM archive_volumes ORDER BY rowid LIMIT 20")
            .map_err(err)?;
        let rows = s
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok(rows
            .into_iter()
            .map(|(id, name, path)| {
                let available = resolve_volume(&conn, &id)
                    .ok()
                    .and_then(|root| fs2::available_space(root).ok());
                ArchiveVolume {
                    id,
                    name,
                    path,
                    connected: available.is_some(),
                    available,
                }
            })
            .collect())
    }
    pub fn set_source_area(&self, id: &str, area: &str) -> Result<()> {
        if !["personal", "whatsapp"].contains(&area) {
            return Err("Área de origem inválida.".into());
        }
        let mut connection = self.open()?;
        let conn = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let changed = conn
            .execute(
                "UPDATE source_roots SET area=?2 WHERE id=?1",
                params![id, area],
            )
            .map_err(err)?;
        if changed == 0 {
            return Err("Fonte não encontrada.".into());
        }
        let first: Option<i64> = conn
            .query_row(
                "SELECT MIN(content_id) FROM source_files WHERE source_id=?1",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if let Some(first) = first {
            super::review::record(
                &conn,
                "source_area",
                first,
                None,
                None,
                Some(if area == "whatsapp" {
                    "Origem WhatsApp"
                } else {
                    "Origem pessoal"
                }),
            )?;
        }
        conn.execute("UPDATE archive_plans SET state='stale',last_error='A área de origem mudou. Prepare um novo plano.' WHERE state IN('ready','paused','incomplete','interrupted')",[]).map_err(err)?;
        conn.commit().map_err(err)?;
        Ok(())
    }
    pub fn create_plan(&self, source: Option<&str>) -> Result<String> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento antes de preparar o plano.".into());
        }
        if !self.archive_volumes()?.iter().any(|v| v.connected) {
            return Err(
                "Cadastre e conecte ao menos um disco do acervo para preparar a distribuição."
                    .into(),
            );
        }
        let conn = self.open()?;
        let count = |value: &str| {
            conn.query_row("SELECT COUNT(*) FROM contents c LEFT JOIN preservation p ON p.content_id=c.id WHERE COALESCE(p.value,'pending')=?1 AND EXISTS(SELECT 1 FROM source_files f WHERE f.content_id=c.id AND f.state='observed' AND (?2 IS NULL OR f.source_id=?2))",params![value,source],|r|r.get::<_,i64>(0)).map_err(err)
        };
        let id = Uuid::new_v4().to_string();
        conn.execute("INSERT INTO archive_plans(id,source_id,revision,state,phase,created_at,pending_decisions,excluded)VALUES(?1,?2,?3,'building','planning',?4,?5,?6)",params![id,source,revision(&conn)?,now(),count("pending")?,count("exclude")?]).map_err(err)?;
        *active = Some((id.clone(), CancellationToken::default()));
        Ok(id)
    }
    pub fn start_plan(&self, id: &str, approve: bool) -> Result<()> {
        let mut active = self.work_slot()?;
        if active.is_some() {
            return Err("Aguarde ou pause a tarefa em andamento.".into());
        }
        let conn = self.open()?;
        let (state, phase, planned, approved): (String, String, i64, Option<String>) = conn
            .query_row(
                "SELECT state,phase,revision,approved_at FROM archive_plans WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .map_err(err)?;
        if !["ready", "paused", "interrupted", "incomplete"].contains(&state.as_str()) {
            return Err("Este plano não pode ser executado. Prepare um novo plano após conferir as decisões.".into());
        }
        if planned != revision(&conn)? {
            conn.execute("UPDATE archive_plans SET state='stale',last_error='As decisões mudaram. Prepare e confira um novo plano.' WHERE id=?1",[id]).map_err(err)?;
            return Err("As decisões mudaram. Prepare e confira um novo plano.".into());
        }
        let phase = if phase == "planning" && state != "ready" {
            "planning"
        } else {
            "copying"
        };
        if phase == "copying" && !approve && approved.is_none() {
            return Err("Confira e aprove o plano antes de copiar.".into());
        }
        let items:i64=conn.query_row("SELECT COUNT(*) FROM archive_plan_items WHERE plan_id=?1 AND state NOT IN('blocked','verified')",[id],|r|r.get(0)).map_err(err)?;
        if phase == "copying" && items == 0 {
            return Err("Não há cópias pendentes executáveis neste plano. Confira os bloqueios ou prepare outro plano.".into());
        }
        conn.execute("UPDATE archive_plan_items SET state='pending',last_error=NULL WHERE plan_id=?1 AND state IN('failed','copying')",[id]).map_err(err)?;
        conn.execute("UPDATE archive_plans SET state=?2,phase=?3,last_error=NULL,approved_at=CASE WHEN ?4 THEN COALESCE(approved_at,?5) ELSE approved_at END WHERE id=?1",params![id,if phase=="planning"{"building"}else{"running"},phase,approve,now()]).map_err(err)?;
        notices::next_attempt(&conn, "archive", id)?;
        *active = Some((id.into(), CancellationToken::default()));
        Ok(())
    }
    pub fn execute_plan(&self, id: &str) {
        let token = self.active.lock().ok().and_then(|a| {
            a.as_ref()
                .filter(|(known, _)| known == id)
                .map(|(_, t)| t.clone())
        });
        let Some(token) = token else { return };
        let result = self.plan_work(id, &token);
        if let Err(error) = result {
            if let Ok(conn) = self.open() {
                let _ = conn.execute(
                    "UPDATE archive_plans SET state='incomplete',last_error=?2 WHERE id=?1",
                    params![id, error],
                );
            }
        }
        if let Ok(mut active) = self.active.lock() {
            if active.as_ref().is_some_and(|(known, _)| known == id) {
                *active = None;
            }
        }
    }
    fn plan_work(&self, id: &str, token: &CancellationToken) -> Result<()> {
        let mut conn = self.open()?;
        let source: Option<String> = conn
            .query_row(
                "SELECT source_id FROM archive_plans WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        let mut periods = remaining_periods(&conn, id, source.as_deref())?;
        loop {
            let _ = crate::resource::background_checkpoint(token);
            let (phase, planned, source, cursor): (String, i64, Option<String>, i64) = conn
                .query_row(
                    "SELECT phase,revision,source_id,cursor FROM archive_plans WHERE id=?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .map_err(err)?;
            if token.is_cancelled() {
                conn.execute("UPDATE archive_plans SET state='paused' WHERE id=?1", [id])
                    .map_err(err)?;
                break;
            }
            if planned != revision(&conn)? {
                conn.execute("UPDATE archive_plans SET state='stale',last_error='As decisões mudaram. Confira um novo plano; as cópias já verificadas permanecem registradas.' WHERE id=?1",[id]).map_err(err)?;
                break;
            }
            if phase == "planning" {
                let ids = {
                    let mut s=conn.prepare("SELECT c.id FROM contents c JOIN preservation p ON p.content_id=c.id AND p.value='preserve' WHERE c.id>?1 AND EXISTS(SELECT 1 FROM source_files f WHERE f.content_id=c.id AND f.state='observed' AND (?2 IS NULL OR f.source_id=?2)) ORDER BY c.id LIMIT 50").map_err(err)?;
                    let rows = s
                        .query_map(params![cursor, source], |r| r.get::<_, i64>(0))
                        .map_err(err)?
                        .collect::<std::result::Result<Vec<_>, _>>()
                        .map_err(err)?;
                    rows
                };
                if ids.is_empty() {
                    conn.execute("UPDATE archive_plans SET state='ready' WHERE id=?1", [id])
                        .map_err(err)?;
                    break;
                }
                let mut volumes = vec![];
                for volume in self.archive_volumes()?.into_iter().filter(|v| v.connected) {
                    let reserved:i64=conn.query_row("SELECT COALESCE(SUM(bytes),0) FROM archive_plan_items WHERE plan_id=?1 AND volume_id=?2 AND is_new=1",params![id,volume.id],|r|r.get(0)).map_err(err)?;
                    volumes.push(ConnectedVolume {
                        id: volume.id.clone(),
                        root: resolve_volume(&conn, &volume.id)?,
                        available: volume
                            .available
                            .unwrap_or(0)
                            .saturating_sub(reserved as u64),
                    });
                }
                for content_id in ids {
                    if token.is_cancelled() {
                        break;
                    }
                    let c = content(&conn, content_id)?;
                    let known: Option<(String, String)> = conn
                        .query_row(
                            "SELECT volume_id,relative_path FROM archive_files WHERE content_id=?1",
                            [content_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()
                        .map_err(err)?;
                    let warning = if c.media_state.as_deref() == Some("invalid") {
                        Some("Mídia com indícios de problema. A cópia preserva os bytes; não comprova saúde de decodificação.")
                    } else {
                        None
                    };
                    let proposed = destination_name(&conn, content_id, &c)?;
                    let folder = Path::new(&proposed)
                        .parent()
                        .ok_or("Destino sem período")?
                        .to_string_lossy()
                        .replace('\\', "/");
                    let remaining = periods.get(&folder).copied().unwrap_or(c.bytes as u64);
                    let affinity = period_affinity(&conn, id, &folder)?;
                    let chosen = choose_volume(&volumes, &affinity, remaining, c.bytes as u64);
                    let (volume, path, new, blocked) = if let Some((volume, path)) = known {
                        (Some(volume), Some(path), false, false)
                    } else if let Some(index) = chosen {
                        let volume = &mut volumes[index];
                        let mut relative = proposed;
                        let occupied:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM archive_plan_items WHERE volume_id=?1 AND relative_path=?2 COLLATE NOCASE AND content_id<>?3 UNION SELECT 1 FROM archive_files WHERE volume_id=?1 AND relative_path=?2 COLLATE NOCASE AND content_id<>?3)",params![volume.id,relative,content_id],|r|r.get(0)).map_err(err)?;
                        let existing = volume.root.join(&relative);
                        let existing_conflict = existing.exists()
                            && storage::sha256_cancel(
                                &safe_join(&volume.root, &relative, false)?,
                                Some(token),
                            )? != c.sha256;
                        if occupied || existing_conflict {
                            let current = Path::new(&relative);
                            let stem = current
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("midia");
                            let ext = current
                                .extension()
                                .and_then(|s| s.to_str())
                                .unwrap_or("bin");
                            relative = current
                                .with_file_name(format!("{stem}--{}.{ext}", c.sha256))
                                .to_string_lossy()
                                .replace('\\', "/");
                        }
                        volume.available -= c.bytes as u64;
                        if let Some(left) = periods.get_mut(&folder) {
                            *left = left.saturating_sub(c.bytes as u64);
                        }
                        (Some(volume.id.clone()), Some(relative), true, false)
                    } else {
                        (None, None, true, true)
                    };
                    let tx = conn.transaction().map_err(err)?;
                    tx.execute("INSERT OR IGNORE INTO archive_plan_items(plan_id,content_id,volume_id,relative_path,bytes,is_new,state,warning,last_error)VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",params![id,content_id,volume,path,c.bytes,new,if blocked{"blocked"}else{"pending"},warning,if blocked{Some("Não há espaço disponível nos discos conectados. Adicione ou conecte outro disco e prepare um novo plano.")}else{None}]).map_err(err)?;
                    tx.execute(
                        "UPDATE archive_plans SET cursor=?2 WHERE id=?1",
                        params![id, content_id],
                    )
                    .map_err(err)?;
                    tx.commit().map_err(err)?;
                }
            } else {
                let item:Option<(i64,i64,String,String)>=conn.query_row("SELECT id,content_id,volume_id,relative_path FROM archive_plan_items WHERE plan_id=?1 AND state='pending' ORDER BY id LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(err)?;
                let Some((item, content_id, volume, relative)) = item else {
                    let failures:i64=conn.query_row("SELECT COUNT(*) FROM archive_plan_items WHERE plan_id=?1 AND state IN('failed','blocked')",[id],|r|r.get(0)).map_err(err)?;
                    conn.execute(
                        "UPDATE archive_plans SET state=?2 WHERE id=?1",
                        params![
                            id,
                            if failures == 0 {
                                "completed"
                            } else {
                                "incomplete"
                            }
                        ],
                    )
                    .map_err(err)?;
                    break;
                };
                conn.execute(
                    "UPDATE archive_plan_items SET state='copying',last_error=NULL WHERE id=?1",
                    [item],
                )
                .map_err(err)?;
                let result = self.copy_plan_item(&conn, id, content_id, &volume, &relative, token);
                if token.is_cancelled() {
                    conn.execute(
                        "UPDATE archive_plan_items SET state='pending' WHERE id=?1",
                        [item],
                    )
                    .map_err(err)?;
                    continue;
                }
                match result {
                    Ok(()) => {
                        let tx = conn.transaction().map_err(err)?;
                        tx.execute("INSERT INTO archive_files VALUES(?1,?2,?3,?4) ON CONFLICT(content_id) DO UPDATE SET volume_id=excluded.volume_id,relative_path=excluded.relative_path,verified_at=excluded.verified_at",params![content_id,volume,relative,now()]).map_err(err)?;
                        tx.execute("UPDATE archive_plan_items SET state='verified',last_error=NULL WHERE id=?1",[item]).map_err(err)?;
                        tx.commit().map_err(err)?;
                    }
                    Err(error) => {
                        conn.execute("UPDATE archive_plan_items SET state='failed',last_error=?2 WHERE id=?1",params![item,error]).map_err(err)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn copy_plan_item(
        &self,
        conn: &Connection,
        plan: &str,
        id: i64,
        volume: &str,
        relative: &str,
        token: &CancellationToken,
    ) -> Result<()> {
        let root = resolve_volume(conn, volume)?;
        let c = content(conn, id)?;
        let destination = safe_join(&root, relative, true)?;
        if destination.exists() {
            if storage::sha256_cancel(&destination, Some(token))? == c.sha256 {
                return Ok(());
            }
            return Err("O destino já contém outros bytes. O arquivo existente foi preservado; confira o conflito antes de retomar.".into());
        }
        let source = self.resolve_content(id, token)?;
        if fs2::available_space(&root).map_err(err)? < c.bytes as u64 {
            return Err("O espaço disponível mudou. Libere espaço ou prepare outro plano.".into());
        }
        let temporary_relative = format!(".lumina-tmp/{plan}-{id}.part");
        let temporary = safe_join(&root, &temporary_relative, true)?;
        let ready = if temporary.exists() {
            storage::sha256_cancel(&temporary, Some(token))? == c.sha256
        } else {
            false
        };
        if !ready {
            let hash = storage::copy_hash_to_temp_verified(&source.path, &temporary, Some(token))?;
            if hash != c.sha256 {
                return Err(
                    "O conteúdo da fonte mudou. Atualize a análise antes de copiar.".into(),
                );
            }
        }
        if token.is_cancelled() {
            return Err("JOB_CANCELED".into());
        }
        // Revalidate both paths before promotion, and never overwrite a conflict.
        safe_join(&root, &temporary_relative, false)?;
        safe_join(&root, relative, false)?;
        storage::promote_preverified_temp(&temporary, &destination, &c.sha256)?;
        storage::preserve_modified_time(&source.path, &destination)?;
        if storage::sha256_cancel(&destination, Some(token))? != c.sha256 {
            return Err("A conferência final do arquivo de destino falhou.".into());
        }
        let _stable_source = source.file;
        Ok(())
    }
    pub fn plans(&self, source: Option<&str>) -> Result<Vec<Plan>> {
        let conn = self.open()?;
        let mut s=conn.prepare("SELECT id,source_id,state,phase,created_at,last_error,pending_decisions,excluded FROM archive_plans WHERE (?1 IS NULL OR source_id=?1) ORDER BY rowid DESC LIMIT 10").map_err(err)?;
        let rows = s
            .query_map([source], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows.into_iter().map(|(id,source_id,state,phase,created_at,last_error,pending_decisions,excluded)|{let(items,bytes,new_bytes,verified,failed,blocked)=conn.query_row("SELECT COUNT(*),COALESCE(SUM(bytes),0),COALESCE(SUM(CASE WHEN is_new=1 AND state<>'blocked' THEN bytes ELSE 0 END),0),COALESCE(SUM(state='verified'),0),COALESCE(SUM(state='failed'),0),COALESCE(SUM(state='blocked'),0) FROM archive_plan_items WHERE plan_id=?1",[&id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).map_err(err)?;let destinations={let mut stmt=conn.prepare("SELECT COALESCE(v.name,'Sem disco disponível'),COUNT(*),SUM(i.bytes),CASE WHEN i.relative_path IS NULL THEN 'Sem destino' WHEN instr(i.relative_path,'Sem data/')>0 THEN substr(i.relative_path,1,instr(i.relative_path,'Sem data/')+7) ELSE substr(i.relative_path,1,instr(i.relative_path,'/')+7) END AS period FROM archive_plan_items i LEFT JOIN archive_volumes v ON v.id=i.volume_id WHERE i.plan_id=?1 GROUP BY i.volume_id,period ORDER BY v.name,period").map_err(err)?;let rows=stmt.query_map([&id],|r|Ok(Distribution{name:r.get(0)?,period:r.get(3)?,items:r.get(1)?,bytes:r.get(2)?})).map_err(err)?.collect::<std::result::Result<Vec<_>,_>>().map_err(err)?;rows};Ok(Plan{id,source_id,state,phase,created_at,last_error,items,bytes,new_bytes,verified,failed,blocked,pending_decisions,excluded,destinations})}).collect()
    }
    pub fn plan_items(&self, plan: &str, after: i64) -> Result<Page<PlanItem>> {
        let conn = self.open()?;
        let mut s=conn.prepare("SELECT i.id,i.content_id,i.relative_path,v.name,i.state,i.warning,i.last_error FROM archive_plan_items i LEFT JOIN archive_volumes v ON v.id=i.volume_id WHERE i.plan_id=?1 AND i.id>?2 ORDER BY i.id LIMIT 51").map_err(err)?;
        let rows = s
            .query_map(params![plan, after], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let next = if rows.len() > 50 {
            Some(rows[49].0)
        } else {
            None
        };
        let items = rows
            .into_iter()
            .take(50)
            .map(
                |(id, c, destination, volume_name, state, warning, last_error)| {
                    Ok(PlanItem {
                        id,
                        content: content(&conn, c)?,
                        destination,
                        volume_name,
                        state,
                        warning,
                        last_error,
                    })
                },
            )
            .collect::<Result<Vec<_>>>()?;
        Ok(Page { items, next })
    }
}
#[tauri::command]
pub async fn register_global_archive(
    path: String,
    name: String,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || w.register_archive(&path, &name)).await
}
#[tauri::command]
pub async fn global_archive_volumes(state: tauri::State<'_, Shared>) -> Result<Vec<ArchiveVolume>> {
    let w = state.inner().clone();
    blocking(move || w.archive_volumes()).await
}
#[tauri::command]
pub async fn set_global_source_area(
    source_id: String,
    area: String,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.set_source_area(&source_id, &area)).await
}
#[tauri::command]
pub async fn create_global_plan(
    source_id: Option<String>,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let w = state.inner().clone();
    blocking(move || {
        let id = w.create_plan(source_id.as_deref())?;
        let worker = id.clone();
        tauri::async_runtime::spawn_blocking(move || w.execute_plan(&worker));
        Ok(id)
    })
    .await
}
#[tauri::command]
pub async fn start_global_plan(
    id: String,
    approve: bool,
    state: tauri::State<'_, Shared>,
) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || {
        w.start_plan(&id, approve)?;
        tauri::async_runtime::spawn_blocking(move || w.execute_plan(&id));
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn list_global_plans(
    source_id: Option<String>,
    state: tauri::State<'_, Shared>,
) -> Result<Vec<Plan>> {
    let w = state.inner().clone();
    blocking(move || w.plans(source_id.as_deref())).await
}
#[tauri::command]
pub async fn global_plan_items(
    plan_id: String,
    after: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Page<PlanItem>> {
    let w = state.inner().clone();
    blocking(move || w.plan_items(&plan_id, after)).await
}
