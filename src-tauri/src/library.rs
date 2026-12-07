use chrono::Utc;
use fs2::FileExt;
use rusqlite::params;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Component, Path, PathBuf},
};
use uuid::Uuid;
#[derive(Debug)]
pub struct LibraryLock {
    file: File,
}

pub fn configuration_issues(cfg: &crate::models::LibraryConfig) -> Vec<String> {
    let mut issues = Vec::new();
    let master = Path::new(&cfg.master_path);
    let backup = Path::new(&cfg.backup_path);
    if !master.is_dir() {
        issues.push(
            "O acervo mestre não está acessível. Reconecte a unidade ou escolha outra pasta."
                .into(),
        );
    } else {
        let catalog = master.join(".lumina/catalog.sqlite");
        if !catalog.is_file() {
            issues.push("O catálogo do acervo mestre não foi encontrado nessa pasta.".into());
        } else if crate::catalog::open(&catalog).is_err() {
            issues.push("O catálogo do acervo mestre não pôde ser aberto.".into());
        }
    }
    if !backup.is_dir() {
        issues.push(
            "A pasta de réplica não está acessível. Reconecte a unidade ou escolha outra pasta."
                .into(),
        );
    }
    if master.is_dir() && backup.is_dir() {
        if let (Ok(master), Ok(backup)) = (fs::canonicalize(master), fs::canonicalize(backup)) {
            if master == backup || master.starts_with(&backup) || backup.starts_with(&master) {
                issues.push(
                    "O acervo mestre e a réplica precisam ficar em pastas independentes.".into(),
                );
            }
        }
    }
    issues
}

pub fn ensure_ready(cfg: &crate::models::LibraryConfig) -> Result<(), String> {
    let issues = configuration_issues(cfg);
    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues.join(" "))
    }
}
impl LibraryLock {
    pub fn acquire(master: &Path, instance: &str) -> Result<Self, String> {
        let dir = master.join(".lumina");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join("library.lock");
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        file.try_lock_exclusive().map_err(|_|"Esta biblioteca já está aberta por outra instância do Lumina. Feche a outra instância antes de continuar.".to_string())?;
        file.set_len(0).map_err(|e| e.to_string())?;
        write!(file, "instance={instance}\npid={}\n", std::process::id())
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        Ok(Self { file })
    }
}
impl Drop for LibraryLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}
#[derive(Debug)]
pub struct MigrationOutcome {
    pub progress: crate::models::MigrationProgress,
    pub guard: LibraryLock,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct MigrationReservation {
    library_id: String,
    old_master: PathBuf,
    new_master: PathBuf,
    id: String,
}

fn destination_path(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err("Escolha um caminho absoluto, sem segmentos '..', para o novo acervo".into());
    }
    let ancestor = path
        .ancestors()
        .find(|parent| parent.exists())
        .ok_or("A unidade de destino não está acessível")?;
    let canonical = fs::canonicalize(ancestor).map_err(|e| e.to_string())?;
    Ok(canonical.join(path.strip_prefix(ancestor).map_err(|e| e.to_string())?))
}

fn reserve_migration(
    cfg: &crate::models::LibraryConfig,
    destination: &Path,
) -> Result<(MigrationReservation, LibraryLock), String> {
    let old = fs::canonicalize(&cfg.master_path).map_err(|e| e.to_string())?;
    let backup = fs::canonicalize(&cfg.backup_path)
        .map_err(|e| format!("Reconecte a réplica antes de migrar: {e}"))?;
    let new = destination_path(destination)?;
    for protected in [&old, &backup] {
        if new.starts_with(protected) || protected.starts_with(&new) {
            return Err("O novo acervo precisa ficar fora do acervo atual e da réplica, sem sobreposição de pastas".into());
        }
    }
    let marker = new.join(".lumina/migration.json");
    let reservation: Option<MigrationReservation> = if marker.is_file() {
        let value: MigrationReservation =
            serde_json::from_slice(&fs::read(&marker).map_err(|e| e.to_string())?)
                .map_err(|_| "O destino possui uma reserva de migração inválida")?;
        if value.library_id != cfg.id || value.old_master != old || value.new_master != new {
            return Err("O destino pertence a outra migração; escolha uma pasta vazia".into());
        }
        Some(value)
    } else {
        if new.exists()
            && (!new.is_dir()
                || fs::read_dir(&new)
                    .map_err(|e| e.to_string())?
                    .next()
                    .is_some())
        {
            return Err("O destino precisa ser uma pasta vazia ou uma migração interrompida desta biblioteca".into());
        }
        None
    };
    // All path/content checks precede creation. Hold this lock through copying,
    // catalog promotion and the caller's configuration switch.
    fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let guard = LibraryLock::acquire(&new, &Uuid::new_v4().to_string())?;
    if reservation.is_none() {
        let unexpected = fs::read_dir(&new).map_err(|e| e.to_string())?.any(|entry| {
            entry
                .map(|entry| entry.file_name() != ".lumina")
                .unwrap_or(true)
        }) || fs::read_dir(new.join(".lumina"))
            .map_err(|e| e.to_string())?
            .any(|entry| {
                entry
                    .map(|entry| entry.file_name() != "library.lock")
                    .unwrap_or(true)
            });
        if unexpected {
            return Err("O destino mudou durante a preparação. Nenhum catálogo será substituído; escolha uma pasta vazia.".into());
        }
    }
    let reservation = reservation.unwrap_or_else(|| MigrationReservation {
        library_id: cfg.id.clone(),
        old_master: old,
        new_master: new,
        id: Uuid::new_v4().to_string(),
    });
    crate::storage::atomic_write(
        &marker,
        &serde_json::to_vec(&reservation).map_err(|e| e.to_string())?,
    )?;
    Ok((reservation, guard))
}

pub fn migrate_master(
    cfg: &crate::models::LibraryConfig,
    new_master: &Path,
) -> Result<MigrationOutcome, String> {
    let (reservation, guard) = reserve_migration(cfg, new_master)?;
    let old = reservation.old_master;
    let new = reservation.new_master;
    let db_path = old.join(".lumina/catalog.sqlite");
    let conn = crate::catalog::open(&db_path).map_err(|e| e.to_string())?;
    let (total_items, total_bytes): (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*),COALESCE(SUM(bytes),0)FROM assets",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let available = fs2::available_space(&new).map_err(|e| e.to_string())?;
    let reserve = 1024u64 * 1024 * 1024;
    if total_bytes.max(0) as u64 + reserve > available {
        return Err(format!(
            "O novo acervo precisa de {} e possui {} livres",
            crate::storage::human_bytes(total_bytes.max(0) as u64),
            crate::storage::human_bytes(available)
        ));
    }
    let id = reservation.id;
    let now = Utc::now().to_rfc3339();
    conn.execute("INSERT INTO library_migrations(id,old_master,new_master,state,total_items,total_bytes,created_at,updated_at)VALUES(?1,?2,?3,'copying',?4,?5,?6,?6) ON CONFLICT(id) DO UPDATE SET state='copying',last_error=NULL,total_items=excluded.total_items,total_bytes=excluded.total_bytes,updated_at=excluded.updated_at",params![id,old.to_string_lossy(),new.to_string_lossy(),total_items,total_bytes,now]).map_err(|e|e.to_string())?;
    let mut processed = 0i64;
    let mut processed_bytes = 0i64;
    let mut cursor = String::new();
    loop {
        let page = {
            let mut statement = conn
                .prepare("SELECT id,master_path,hash,bytes FROM assets WHERE id>?1 ORDER BY id LIMIT 500")
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map([&cursor], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                })
                .map_err(|error| error.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            rows
        };
        if page.is_empty() {
            break;
        }
        for (asset, path, hash, bytes) in page {
            cursor = asset;
            let source = fs::canonicalize(&path)
                .map_err(|e| format!("Não foi possível acessar {path}: {e}"))?;
            let rel = source
                .strip_prefix(&old)
                .map_err(|_| format!("Arquivo fora do acervo atual: {path}"))?;
            let destination = new.join(rel);
            if let Err(error) = crate::storage::copy_verified(&source, &destination, &hash) {
                conn.execute("UPDATE library_migrations SET state='failed',last_error=?2,updated_at=?3 WHERE id=?1",params![id,error,Utc::now().to_rfc3339()]).ok();
                return Err(error);
            }
            processed += 1;
            processed_bytes += bytes;
            conn.execute("UPDATE library_migrations SET processed_items=?2,processed_bytes=?3,updated_at=?4 WHERE id=?1",params![id,processed,processed_bytes,Utc::now().to_rfc3339()]).map_err(|error|error.to_string())?;
        }
    }
    conn.execute(
        "UPDATE library_migrations SET state='verified',updated_at=?2 WHERE id=?1",
        params![id, Utc::now().to_rfc3339()],
    )
    .map_err(|e| e.to_string())?;
    fs::create_dir_all(new.join(".lumina")).map_err(|e| e.to_string())?;
    crate::catalog::snapshot(&db_path, &new.join(".lumina/catalog.sqlite"))
        .map_err(|error| error.to_string())?;
    let target =
        crate::catalog::open(&new.join(".lumina/catalog.sqlite")).map_err(|e| e.to_string())?;
    let mut cursor = String::new();
    loop {
        let page = {
            let mut statement = target
                .prepare("SELECT id,master_path FROM assets WHERE id>?1 ORDER BY id LIMIT 500")
                .map_err(|error| error.to_string())?;
            let rows = statement
                .query_map([&cursor], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|error| error.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            rows
        };
        if page.is_empty() {
            break;
        }
        let transaction = target
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        for (asset, path) in page {
            cursor = asset.clone();
            let source = fs::canonicalize(&path).map_err(|error| error.to_string())?;
            let rel = source
                .strip_prefix(&old)
                .map_err(|error| error.to_string())?;
            transaction
                .execute(
                    "UPDATE assets SET master_path=?2 WHERE id=?1",
                    params![asset, new.join(rel).to_string_lossy()],
                )
                .map_err(|error| error.to_string())?;
        }
        transaction.commit().map_err(|error| error.to_string())?;
    }
    target.execute("UPDATE thumbnails SET state='stale',path='',last_error='Acervo migrado; miniatura será reconstruída',updated_at=?1",[Utc::now().to_rfc3339()]).ok();
    target
        .execute(
            "UPDATE library_migrations SET state='completed',updated_at=?2 WHERE id=?1",
            params![id, Utc::now().to_rfc3339()],
        )
        .ok();
    target.execute_batch("PRAGMA wal_checkpoint(FULL)").ok();
    Ok(MigrationOutcome {
        guard,
        progress: crate::models::MigrationProgress {
            id,
            old_master: old.to_string_lossy().into(),
            new_master: new.to_string_lossy().into(),
            state: "completed".into(),
            processed_items: processed,
            total_items,
            processed_bytes,
            total_bytes,
            last_error: None,
        },
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;
    #[test]
    fn prevents_two_writers() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let first = LibraryLock::acquire(&root, "one").unwrap();
        assert!(LibraryLock::acquire(&root, "two").is_err());
        drop(first);
        assert!(LibraryLock::acquire(&root, "three").is_ok());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn reports_missing_library_paths_before_work_is_queued() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let cfg = crate::models::LibraryConfig {
            id: "l".into(),
            name: "test".into(),
            master_path: root.join("missing-master").to_string_lossy().into(),
            backup_path: root.join("missing-backup").to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let issues = configuration_issues(&cfg);
        assert_eq!(issues.len(), 2);
        assert!(issues[0].contains("acervo mestre"));
        assert!(issues[1].contains("réplica"));
    }
    #[test]
    fn migration_rejects_overlap_and_existing_content_before_writing() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let old = root.join("old");
        let backup = root.join("backup");
        let occupied = root.join("occupied");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(occupied.join(".lumina")).unwrap();
        let sentinel = occupied.join(".lumina/catalog.sqlite");
        fs::write(&sentinel, b"another library").unwrap();
        let cfg = crate::models::LibraryConfig {
            id: "l".into(),
            name: "test".into(),
            master_path: old.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        for target in [
            &backup,
            &backup.join("nested"),
            &old,
            &old.join("nested"),
            &occupied,
        ] {
            assert!(migrate_master(&cfg, target).is_err());
        }
        assert!(!backup.join("nested").exists());
        assert!(!old.join("nested").exists());
        assert_eq!(fs::read(sentinel).unwrap(), b"another library");
        assert!(!occupied.join(".lumina/library.lock").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn interrupted_migration_keeps_a_resumable_reservation_and_exclusive_target() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let old = root.join("old");
        let backup = root.join("backup");
        let new = root.join("new");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = crate::models::LibraryConfig {
            id: "l".into(),
            name: "test".into(),
            master_path: old.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let (first, guard) = reserve_migration(&cfg, &new).unwrap();
        assert!(reserve_migration(&cfg, &new).is_err());
        drop(guard);
        let (retry, guard) = reserve_migration(&cfg, &new).unwrap();
        assert_eq!(first.id, retry.id);
        let mut another = cfg.clone();
        another.id = "another".into();
        assert!(reserve_migration(&another, &new).is_err());
        drop(guard);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn migration_copies_and_verifies_before_switching_catalog_paths() {
        // The catalog owns its metadata directory; production creates it during onboarding.
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let old = root.join("old");
        let new = root.join("new");
        let backup = root.join("backup");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let media = old.join("2026/01/photo.jpg");
        fs::create_dir_all(media.parent().unwrap()).unwrap();
        fs::write(&media, b"original bytes").unwrap();
        let hash = crate::storage::sha256(&media).unwrap();
        let cfg = crate::models::LibraryConfig {
            id: "l".into(),
            name: "test".into(),
            master_path: old.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = crate::catalog::open(&old.join(".lumina/catalog.sqlite")).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('a',?1,'photo.jpg','photo','jpg',?2,'file',14,?3,?2)",params![hash,Utc::now().to_rfc3339(),media.to_string_lossy()]).unwrap();
        drop(conn);
        let result = migrate_master(&cfg, &new).unwrap();
        assert_eq!(result.progress.state, "completed");
        assert_eq!(
            fs::read(new.join("2026/01/photo.jpg")).unwrap(),
            b"original bytes"
        );
        assert!(media.exists());
        let migrated = crate::catalog::open(&new.join(".lumina/catalog.sqlite")).unwrap();
        let path: String = migrated
            .query_row("SELECT master_path FROM assets WHERE id='a'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(Path::new(&path).starts_with(fs::canonicalize(&new).unwrap()));
        drop(migrated);
        drop(result);
        fs::remove_dir_all(root).unwrap();
    }
}
