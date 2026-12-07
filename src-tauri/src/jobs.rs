use crate::{
    catalog, engine,
    models::{LibraryConfig, RecoverableJob},
    process::CancellationToken,
};
use chrono::{Duration as ChronoDuration, Utc};
use rusqlite::params;
use std::{
    collections::{HashMap, VecDeque},
    fs,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::Emitter;
use uuid::Uuid;

#[derive(Clone)]
pub struct JobManager {
    inner: Arc<Inner>,
}
struct Inner {
    submissions: Mutex<()>,
    instance_id: String,
    active: Mutex<Option<String>>,
    active_changed: Condvar,
    tokens: Mutex<HashMap<String, CancellationToken>>,
    library: Mutex<Option<LibraryConfig>>,
    thumbnail_worker_active: AtomicBool,
    thumbnail_dispatcher_active: AtomicBool,
    watchdog_active: AtomicBool,
    thumbnail_requests: Mutex<VecDeque<(LibraryConfig, String, i64)>>,
    background_cancel: CancellationToken,
    shutting_down: AtomicBool,
}
#[derive(Clone)]
struct PendingAnalysis {
    cfg: LibraryConfig,
    path: String,
    name: String,
    job: String,
}
struct PendingWork {
    cfg: LibraryConfig,
    job: String,
    path: String,
    name: String,
    stage: String,
    kind: String,
}

struct WorkerGuard {
    manager: JobManager,
    cfg: LibraryConfig,
    job: String,
}

const MAINTENANCE: &str = "_library_migration";
pub struct MaintenanceGuard(JobManager);
impl Drop for MaintenanceGuard {
    fn drop(&mut self) {
        self.0.release(MAINTENANCE);
    }
}

impl WorkerGuard {
    fn new(manager: JobManager, cfg: LibraryConfig, job: String) -> Self {
        Self { manager, cfg, job }
    }
}

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.manager
                .mark_failed(&self.cfg, &self.job, "Falha interna isolada no worker");
        }
        self.manager.release(&self.job);
    }
}
impl JobManager {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                submissions: Mutex::new(()),
                instance_id: Uuid::new_v4().to_string(),
                active: Mutex::new(None),
                active_changed: Condvar::new(),
                tokens: Mutex::new(HashMap::new()),
                library: Mutex::new(None),
                thumbnail_worker_active: AtomicBool::new(false),
                thumbnail_dispatcher_active: AtomicBool::new(false),
                watchdog_active: AtomicBool::new(false),
                thumbnail_requests: Mutex::new(VecDeque::new()),
                background_cancel: CancellationToken::default(),
                shutting_down: AtomicBool::new(false),
            }),
        }
    }
    pub fn request_thumbnail(
        &self,
        cfg: LibraryConfig,
        asset: String,
        priority: i64,
    ) -> Result<(), String> {
        let activity = self
            .inner
            .active
            .lock()
            .map_err(|_| "Gerenciador indisponível")?;
        if activity.as_deref() == Some(MAINTENANCE) {
            return Ok(());
        }
        if self.inner.shutting_down.load(Ordering::Acquire) {
            return Err("O aplicativo esta encerrando".into());
        }
        if priority < 150 && crate::resource::pressure_level() >= 1 {
            crate::diagnostics::append(
                "background_deferred",
                "kind=thumbnail reason=memory_pressure",
            );
            return Ok(());
        }
        let mut requests = self
            .inner
            .thumbnail_requests
            .lock()
            .map_err(|_| "Fila de miniaturas indisponível".to_string())?;
        if let Some(existing) = requests.iter_mut().find(|(_, queued, _)| queued == &asset) {
            existing.2 = existing.2.max(priority);
        } else if priority >= 150 {
            requests.push_front((cfg, asset, priority));
        } else {
            requests.push_back((cfg, asset, priority));
        }
        drop(requests);
        if self
            .inner
            .thumbnail_dispatcher_active
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Ok(());
        }
        let manager = self.clone();
        std::thread::Builder::new()
            .name("lumina-thumbnail-dispatcher".into())
            .spawn(move || loop {
                let request = manager
                    .inner
                    .thumbnail_requests
                    .lock()
                    .ok()
                    .and_then(|mut queue| queue.pop_front());
                let Some((cfg, asset, priority)) = request else {
                    manager
                        .inner
                        .thumbnail_dispatcher_active
                        .store(false, Ordering::Release);
                    let pending = manager
                        .inner
                        .thumbnail_requests
                        .lock()
                        .map(|queue| !queue.is_empty())
                        .unwrap_or(false);
                    if pending
                        && manager
                            .inner
                            .thumbnail_dispatcher_active
                            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                            .is_ok()
                    {
                        continue;
                    }
                    break;
                };
                if matches!(
                    crate::media::enqueue_thumbnail(&cfg, &asset, priority),
                    Ok(true)
                ) {
                    let _ = manager.start_thumbnail_worker(cfg);
                }
            })
            .map_err(|error| {
                self.inner
                    .thumbnail_dispatcher_active
                    .store(false, Ordering::Release);
                error.to_string()
            })?;
        Ok(())
    }
    fn start_thumbnail_worker(&self, cfg: LibraryConfig) -> Result<(), String> {
        let activity = self
            .inner
            .active
            .lock()
            .map_err(|_| "Gerenciador indisponível")?;
        if activity.as_deref() == Some(MAINTENANCE) {
            return Ok(());
        }
        if self
            .inner
            .thumbnail_worker_active
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Ok(());
        }
        let manager = self.clone();
        std::thread::Builder::new()
            .name("lumina-thumbnail-worker".into())
            .spawn(move || {
                let token = manager.inner.background_cancel.clone();
                loop {
                    if token.is_cancelled() {
                        break;
                    }
                    let _ = engine::process_thumbnail_queue(&cfg, "_thumbnail_background", &token);
                    manager.inner.thumbnail_worker_active.store(false, Ordering::Release);
                    let pending=catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite")).ok().and_then(|conn|conn.query_row("SELECT EXISTS(SELECT 1 FROM work_queue WHERE kind='thumbnail' AND state='pending')",[],|row|row.get::<_,bool>(0)).ok()).unwrap_or(false);
                    if pending&&manager.inner.thumbnail_worker_active.compare_exchange(false,true,Ordering::AcqRel,Ordering::Acquire).is_ok(){continue}
                    break
                }
            })
            .map_err(|error| {
                self.inner
                    .thumbnail_worker_active
                    .store(false, Ordering::Release);
                error.to_string()
            })?;
        Ok(())
    }
    pub fn resume_background(&self, cfg: LibraryConfig) -> Result<(), String> {
        let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
            .map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        // A version bump may add recovery strategies without changing the
        // bytes of healthy previews. Keep ready cache entries and retry only
        // failures that the new generator can plausibly recover.
        conn.execute(
            "UPDATE thumbnails SET generator_version=?2,updated_at=?1 WHERE state='ready' AND generator_version<?2",
            params![&now, crate::media::THUMBNAIL_VERSION],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE thumbnails SET generator_version=?2,state='pending',last_error=NULL,updated_at=?1 WHERE state='failed' AND generator_version<?2 AND asset_id IN(SELECT id FROM assets WHERE LOWER(extension) IN('dng','cr2','cr3','nef','arw','raf','rw2','orf','pef','srw','mp4','mov','m4v','avi','mkv','webm'))",
            params![&now, crate::media::THUMBNAIL_VERSION],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE work_queue SET state='pending',attempts=0,last_error=NULL,updated_at=?1 WHERE kind='thumbnail' AND state='failed' AND asset_id IN(SELECT asset_id FROM thumbnails WHERE generator_version=?2 AND state='pending')",
            params![&now, crate::media::THUMBNAIL_VERSION],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE work_queue SET state='pending',updated_at=?1 WHERE kind='thumbnail' AND state='processing'",
            [&now],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE work_queue SET state='completed',last_error=NULL,updated_at=?1 WHERE kind='thumbnail' AND EXISTS(SELECT 1 FROM thumbnails t WHERE t.asset_id=work_queue.asset_id AND t.state='ready' AND t.generator_version=?2)",
            params![&now, crate::media::THUMBNAIL_VERSION],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM work_queue WHERE kind='thumbnail' AND id NOT IN(SELECT MIN(id) FROM work_queue WHERE kind='thumbnail' GROUP BY asset_id)",
            [],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE work_queue SET state='pending',updated_at=?1 WHERE kind='thumbnail' AND state<>'failed' AND NOT EXISTS(SELECT 1 FROM thumbnails t WHERE t.asset_id=work_queue.asset_id AND t.state IN('ready','failed') AND t.generator_version=?2)",
            params![&now, crate::media::THUMBNAIL_VERSION],
        )
        .map_err(|e| e.to_string())?;
        let pending:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM work_queue WHERE kind='thumbnail' AND state='pending')",[],|row|row.get(0)).map_err(|e|e.to_string())?;
        if !pending {
            let limitations: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM work_queue WHERE kind='thumbnail' AND state='failed'",
                    [],
                    |row| row.get(0),
                )
                .unwrap_or(0);
            let note = if limitations > 0 {
                Some(format!(
                    "Processamento concluido com {limitations} arquivos sem preview compativel"
                ))
            } else {
                None
            };
            conn.execute("UPDATE jobs SET state='completed',stage='completed',interruption_reason=?1,finished_at=?2,updated_at=?2 WHERE id='_thumbnail_background'",params![note,&now]).ok();
        }
        drop(conn);
        if pending {
            self.start_thumbnail_worker(cfg)?
        }
        Ok(())
    }
    fn reserve_inner(&self, cfg: Option<&LibraryConfig>, job: &str) -> Result<(), String> {
        let mut active = self
            .inner
            .active
            .lock()
            .map_err(|_| "Gerenciador indisponível")?;
        if let Some(current) = active.as_ref() {
            return Err(format!(
                "O trabalho {current} já está escrevendo nesta biblioteca"
            ));
        }
        if let Some(cfg) = cfg {
            let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
                .map_err(|error| error.to_string())?;
            let now = Utc::now();
            let expires = (now + ChronoDuration::seconds(30)).to_rfc3339();
            let changed = conn
                .execute(
                    "UPDATE jobs SET instance_id=?2,heartbeat_at=?3,lease_expires_at=?4,updated_at=?3 WHERE id=?1 AND (instance_id IS NULL OR instance_id=?2 OR lease_expires_at IS NULL OR lease_expires_at<?3)",
                    params![job,self.inner.instance_id,now.to_rfc3339(),expires],
                )
                .map_err(|error| error.to_string())?;
            if changed != 1 {
                return Err("O trabalho já possui uma execução ativa".into());
            }
        }
        *active = Some(job.into());
        self.inner
            .tokens
            .lock()
            .unwrap()
            .insert(job.into(), CancellationToken::default());
        crate::diagnostics::append(
            "job_reserved",
            &format!("job={}", &job[..job.len().min(12)]),
        );
        Ok(())
    }
    #[cfg(test)]
    fn reserve(&self, job: &str) -> Result<(), String> {
        self.reserve_inner(None, job)
    }
    fn reserve_durable(&self, cfg: &LibraryConfig, job: &str) -> Result<(), String> {
        *self
            .inner
            .library
            .lock()
            .map_err(|_| "Biblioteca indisponível".to_string())? = Some(cfg.clone());
        self.reserve_inner(Some(cfg), job)
    }
    fn release(&self, job: &str) {
        // Keep the worker visible as active until every durable lease/catalog
        // handle owned by its release path has been closed. Publishing idle
        // first creates a real race on Windows: shutdown/tests can act on the
        // catalog while this function still holds it open.
        self.inner.tokens.lock().unwrap().remove(job);
        let cfg = self.inner.library.lock().ok().and_then(|cfg| cfg.clone());
        if let Some(cfg) = cfg.as_ref() {
            if let Ok(conn) =
                catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
            {
                let _ = conn.execute(
                    "UPDATE jobs SET instance_id=NULL,lease_expires_at=NULL,heartbeat_at=?3 WHERE id=?1 AND instance_id=?2",
                    params![job,self.inner.instance_id,Utc::now().to_rfc3339()],
                );
            }
        }
        let next = (!self.inner.shutting_down.load(Ordering::Acquire))
            .then_some(())
            .and_then(|_| cfg.clone())
            .and_then(|cfg| {
            let path = Path::new(&cfg.master_path).join(".lumina/catalog.sqlite");
            catalog::open(&path).ok().and_then(|conn| {
                conn.query_row(
                    "SELECT id,source_path,COALESCE((SELECT name FROM sources WHERE id=jobs.source_id),'Fonte'),stage,COALESCE(job_kind,'import') FROM jobs WHERE state='queued' OR (state='protection_pending' AND EXISTS(SELECT 1 FROM work_queue q WHERE q.job_id=jobs.id AND q.kind='backup' AND q.state='pending')) ORDER BY CASE state WHEN 'queued' THEN 0 ELSE 1 END,created_at,id LIMIT 1",
                    [],
                    |row| Ok(PendingWork { cfg: cfg.clone(), job: row.get(0)?, path: row.get(1)?, name: row.get(2)?, stage: row.get(3)?, kind: row.get(4)? }),
                ).ok()
            })
        });
        {
            let mut active = self.inner.active.lock().unwrap();
            if active.as_deref() == Some(job) {
                *active = None
            }
        }
        self.inner.active_changed.notify_all();
        crate::diagnostics::append(
            "job_released",
            &format!("job={}", &job[..job.len().min(12)]),
        );
        if let Some(next) = next {
            let job = next.job.clone();
            let result = if next.stage == "discovery" {
                self.reserve_durable(&next.cfg, &job).and_then(|_| {
                    self.spawn_analysis(PendingAnalysis {
                        cfg: next.cfg.clone(),
                        path: next.path,
                        name: next.name,
                        job: job.clone(),
                    })
                })
            } else if next.kind == "source_sync" {
                self.spawn_source_sync(next.cfg.clone(), job.clone())
            } else if next.stage == "technical_enrichment" {
                self.spawn_format_enrichment(next.cfg.clone(), job.clone())
            } else if matches!(
                next.stage.as_str(),
                "ready" | "batch_pending" | "copying" | "completed"
            ) {
                self.start_consolidation(next.cfg.clone(), job.clone())
            } else if matches!(
                next.stage.as_str(),
                "protection_pending" | "backup" | "backup_space_check" | "backup_error"
            ) {
                self.start_protection(next.cfg.clone(), job.clone())
            } else if matches!(next.stage.as_str(), "verification" | "verification_error") {
                self.spawn_verification(next.cfg.clone(), job.clone())
            } else {
                Ok(())
            };
            if let Err(error) = result {
                self.mark_failed(&next.cfg, &job, &error);
                self.release(&job);
            }
        }
    }
    fn mark_failed(&self, cfg: &LibraryConfig, job: &str, error: &str) {
        crate::diagnostics::append(
            "job_failed",
            &format!(
                "job={} error={}",
                &job[..job.len().min(12)],
                crate::process::sanitize(error)
            ),
        );
        if let Ok(conn) = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        {
            let now = Utc::now().to_rfc3339();
            let _ = conn.execute("UPDATE jobs SET state=CASE WHEN state IN('backup_error','waiting_backup_space') THEN state ELSE 'failed' END,interruption_reason=?2,finished_at=?3,updated_at=?3 WHERE id=?1", params![job,error,now]);
        }
    }
    fn mark_canceled(&self, cfg: &LibraryConfig, job: &str) {
        if let Ok(conn) = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
        {
            let now = Utc::now().to_rfc3339();
            let stage: String = conn
                .query_row("SELECT stage FROM jobs WHERE id=?1", [job], |r| r.get(0))
                .unwrap_or_default();
            if matches!(stage.as_str(), "backup" | "backup_space_check") {
                let _=conn.execute("UPDATE work_queue SET state='pending',updated_at=?2 WHERE job_id=?1 AND kind='backup' AND state='processing'",params![job,now]);
                let _=conn.execute("UPDATE jobs SET state='protection_pending',stage='protection_pending',interruption_reason='Proteção interrompida pelo usuário',current_file=NULL,updated_at=?2 WHERE id=?1",params![job,now]);
                return;
            }
            if stage == "technical_enrichment" {
                let _=conn.execute("UPDATE work_queue SET state='pending',updated_at=?2 WHERE job_id=?1 AND kind='technical_metadata' AND state='processing'",params![job,now]);
            }
            let _ = conn.execute("UPDATE job_items SET state='queued',current_stage='validation',updated_at=?2 WHERE job_id=?1 AND state='processing'", params![job,now]);
            let _ = conn.execute("UPDATE jobs SET state='canceled',interruption_reason='Cancelado pelo usuário',current_file=NULL,finished_at=?2,updated_at=?2 WHERE id=?1", params![job,now]);
            let _ = conn.execute("INSERT INTO events(job_id,at,path,state,details)VALUES(?1,?2,'','canceled','Cancelamento concluído com segurança')", params![job,now]);
        }
    }
    fn spawn_analysis(&self, pending: PendingAnalysis) -> Result<(), String> {
        let cancel = self.token(&pending.job)?;
        let manager = self.clone();
        std::thread::Builder::new()
            .name(format!("lumina-analysis-{}", pending.job))
            .spawn(move || {
                let _guard =
                    WorkerGuard::new(manager.clone(), pending.cfg.clone(), pending.job.clone());
                let result = engine::analyze_with_job_cancel(
                    &pending.cfg,
                    &pending.path,
                    &pending.name,
                    Some(&pending.job),
                    &cancel,
                );
                if let Err(error) = result {
                    if error == "JOB_CANCELED" {
                        manager.mark_canceled(&pending.cfg, &pending.job);
                    } else {
                        manager.mark_failed(&pending.cfg, &pending.job, &error);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    fn token(&self, job: &str) -> Result<CancellationToken, String> {
        self.inner
            .tokens
            .lock()
            .map_err(|_| "Gerenciador indisponível".to_string())?
            .get(job)
            .cloned()
            .ok_or_else(|| "Token de cancelamento do trabalho não encontrado".to_string())
    }
    pub fn cancel(&self, job: &str) {
        if let Ok(tokens) = self.inner.tokens.lock() {
            if let Some(token) = tokens.get(job) {
                token.cancel();
            }
        }
    }
    pub fn shutdown(&self, timeout: Duration) -> bool {
        self.inner.shutting_down.store(true, Ordering::Release);
        self.inner.background_cancel.cancel();
        if let Ok(mut queue) = self.inner.thumbnail_requests.lock() {
            queue.clear();
        }
        if let Ok(tokens) = self.inner.tokens.lock() {
            for token in tokens.values() {
                token.cancel();
            }
        }
        let deadline = Instant::now() + timeout;
        let mut active = self
            .inner
            .active
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        while active.is_some() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                crate::diagnostics::append("shutdown_timeout", "active_job_did_not_stop");
                return false;
            }
            active = self
                .inner
                .active_changed
                .wait_timeout(active, remaining.min(Duration::from_millis(100)))
                .unwrap_or_else(|error| error.into_inner())
                .0;
        }
        true
    }
    pub fn start_analysis(
        &self,
        cfg: LibraryConfig,
        path: String,
        name: String,
    ) -> Result<String, String> {
        let _submission = self.begin_submission()?;
        *self
            .inner
            .library
            .lock()
            .map_err(|_| "Biblioteca indisponível")? = Some(cfg.clone());
        let job = engine::queue_analysis(&cfg, &path, &name)?;
        let pending = PendingAnalysis {
            cfg,
            path,
            name,
            job: job.clone(),
        };
        if self.reserve_durable(&pending.cfg, &job).is_ok() {
            self.spawn_analysis(pending)?;
        }
        // O catálogo mantém o job em queued até o slot ficar livre.
        Ok(job)
    }
    pub fn start_source_sync(
        &self,
        cfg: LibraryConfig,
        source_id: String,
    ) -> Result<String, String> {
        let _submission = self.begin_submission()?;
        if self.has_active() {
            return Err("Aguarde o trabalho atual terminar antes de sincronizar".into());
        }
        let job = crate::sync::queue(&cfg, &source_id)?;
        self.spawn_source_sync(cfg, job.clone())?;
        Ok(job)
    }
    fn spawn_source_sync(&self, cfg: LibraryConfig, job: String) -> Result<(), String> {
        self.reserve_durable(&cfg, &job)?;
        let cancel = self.token(&job)?;
        let manager = self.clone();
        let worker = job.clone();
        std::thread::Builder::new()
            .name(format!("lumina-source-sync-{job}"))
            .spawn(move || {
                let _guard = WorkerGuard::new(manager.clone(), cfg.clone(), worker.clone());
                if let Err(error) = crate::sync::run(&cfg, &worker, &cancel) {
                    if error == "JOB_CANCELED" {
                        manager.mark_canceled(&cfg, &worker);
                    } else {
                        if let Ok(conn) = catalog::open(
                            &Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"),
                        ) {
                            let _ = conn.execute("UPDATE source_sync_settings SET last_state='failed',last_error=?2 WHERE source_id=(SELECT source_id FROM jobs WHERE id=?1)",params![worker,error]);
                        }
                        manager.mark_failed(&cfg, &worker, &error);
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(())
    }
    pub fn start_consolidation(&self, cfg: LibraryConfig, job: String) -> Result<(), String> {
        let _submission = self.begin_submission()?;
        *self
            .inner
            .library
            .lock()
            .map_err(|_| "Biblioteca indisponível")? = Some(cfg.clone());
        if self.has_active() {
            let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
                .map_err(|error| error.to_string())?;
            let state = conn
                .query_row("SELECT state FROM jobs WHERE id=?1", [&job], |row| {
                    row.get::<_, String>(0)
                })
                .map_err(|error| error.to_string())?;
            if state == "consolidating" {
                return Ok(());
            }
            conn.execute("UPDATE jobs SET state='queued',interruption_reason='Consolidação aguardando o trabalho atual',updated_at=?2 WHERE id=?1",params![job,Utc::now().to_rfc3339()]).map_err(|error|error.to_string())?;
            crate::diagnostics::append(
                "consolidation_queued",
                &format!("job={}", &job[..job.len().min(12)]),
            );
            return Ok(());
        }
        self.reserve_durable(&cfg, &job)?;
        let cancel = self.token(&job)?;
        let manager = self.clone();
        let worker_job = job.clone();
        std::thread::Builder::new().name(format!("lumina-consolidation-{job}")).spawn(move||{let _guard=WorkerGuard::new(manager.clone(),cfg.clone(),worker_job.clone());if let Err(error)=engine::consolidate_cancel(&cfg,&worker_job,&cancel){if error=="JOB_CANCELED"{manager.mark_canceled(&cfg,&worker_job)}else if let Ok(conn)=catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite")){let _=conn.execute("UPDATE jobs SET state='failed',interruption_reason=?2,updated_at=?3 WHERE id=?1",params![worker_job,error,Utc::now().to_rfc3339()]);}}else{let _=engine::process_thumbnail_queue(&cfg,&worker_job,&cancel);}}).map_err(|e|e.to_string())?;
        Ok(())
    }
    pub fn start_protection(&self, cfg: LibraryConfig, job: String) -> Result<(), String> {
        let _submission = self.begin_submission()?;
        *self
            .inner
            .library
            .lock()
            .map_err(|_| "Biblioteca indisponível")? = Some(cfg.clone());
        if self.has_active() {
            let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
                .map_err(|error| error.to_string())?;
            conn.execute("UPDATE jobs SET state='queued',interruption_reason='Proteção aguardando o trabalho atual',updated_at=?2 WHERE id=?1",params![job,Utc::now().to_rfc3339()]).map_err(|error|error.to_string())?;
            crate::diagnostics::append(
                "protection_queued",
                &format!("job={}", &job[..job.len().min(12)]),
            );
            return Ok(());
        }
        self.reserve_durable(&cfg, &job)?;
        let cancel = self.token(&job)?;
        let manager = self.clone();
        let worker = job.clone();
        std::thread::Builder::new()
            .name(format!("lumina-protection-{job}"))
            .spawn(move || {
                let _guard = WorkerGuard::new(manager.clone(), cfg.clone(), worker.clone());
                if let Err(error) = engine::protect_job(&cfg, &worker, &cancel) {
                    if error == "JOB_CANCELED" {
                        manager.mark_canceled(&cfg, &worker)
                    } else {
                        manager.mark_failed(&cfg, &worker, &error)
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    fn spawn_verification(&self, cfg: LibraryConfig, job: String) -> Result<(), String> {
        self.reserve_durable(&cfg, &job)?;
        let cancel = self.token(&job)?;
        let manager = self.clone();
        let worker = job.clone();
        std::thread::Builder::new()
            .name(format!("lumina-verification-{job}"))
            .spawn(move || {
                let _guard = WorkerGuard::new(manager.clone(), cfg.clone(), worker.clone());
                if let Err(error) = engine::verify_job(&cfg, &worker, &cancel) {
                    if error == "JOB_CANCELED" {
                        manager.mark_canceled(&cfg, &worker)
                    } else {
                        manager.mark_failed(&cfg, &worker, &error)
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    pub fn start_verification(&self, cfg: LibraryConfig) -> Result<String, String> {
        let _submission = self.begin_submission()?;
        let job = engine::queue_verification(&cfg)?;
        if self.has_active() {
            return Ok(job);
        }
        self.spawn_verification(cfg, job.clone())?;
        Ok(job)
    }
    fn spawn_format_enrichment(&self, cfg: LibraryConfig, job: String) -> Result<(), String> {
        self.reserve_durable(&cfg, &job)?;
        let cancel = self.token(&job)?;
        let manager = self.clone();
        let worker = job.clone();
        std::thread::Builder::new()
            .name(format!("lumina-format-enrichment-{job}"))
            .spawn(move || {
                let _guard = WorkerGuard::new(manager.clone(), cfg.clone(), worker.clone());
                if let Err(error) = engine::enrich_formats_job(&cfg, &worker, &cancel) {
                    if error == "JOB_CANCELED" {
                        manager.mark_canceled(&cfg, &worker)
                    } else {
                        manager.mark_failed(&cfg, &worker, &error)
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(())
    }
    pub fn start_format_enrichment(&self, cfg: LibraryConfig) -> Result<String, String> {
        let _submission = self.begin_submission()?;
        let job = engine::queue_format_enrichment(&cfg)?;
        if self.has_active() {
            return Ok(job);
        }
        self.spawn_format_enrichment(cfg, job.clone())?;
        Ok(job)
    }
    pub fn has_active(&self) -> bool {
        self.inner
            .active
            .lock()
            .map(|x| x.is_some())
            .unwrap_or(true)
    }
    fn begin_submission(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        let guard = self
            .inner
            .submissions
            .lock()
            .map_err(|_| "Gerenciador indisponível")?;
        if self
            .inner
            .active
            .lock()
            .map_err(|_| "Gerenciador indisponível")?
            .as_deref()
            == Some(MAINTENANCE)
        {
            return Err(
                "Aguarde a migração do acervo terminar antes de iniciar outro trabalho".into(),
            );
        }
        Ok(guard)
    }
    pub fn reserve_maintenance(&self) -> Result<MaintenanceGuard, String> {
        let _submission = self
            .inner
            .submissions
            .lock()
            .map_err(|_| "Gerenciador indisponível")?;
        let mut active = self
            .inner
            .active
            .lock()
            .map_err(|_| "Gerenciador indisponível")?;
        if active.is_some()
            || self.inner.thumbnail_worker_active.load(Ordering::Acquire)
            || self
                .inner
                .thumbnail_dispatcher_active
                .load(Ordering::Acquire)
        {
            return Err(
                "Aguarde os trabalhos e previews terminarem antes de migrar o acervo".into(),
            );
        }
        *active = Some(MAINTENANCE.into());
        Ok(MaintenanceGuard(self.clone()))
    }
    /// Keeps durable work moving even if a worker exits between releasing its
    /// lease and dispatching the next catalog item. The database remains the
    /// source of truth; this thread owns no second job queue.
    pub fn start_watchdog(&self, cfg: LibraryConfig) -> Result<(), String> {
        *self
            .inner
            .library
            .lock()
            .map_err(|_| "Biblioteca indisponível".to_string())? = Some(cfg.clone());
        if self.inner.watchdog_active.swap(true, Ordering::AcqRel) {
            return Ok(());
        }
        let manager = self.clone();
        std::thread::Builder::new().name("lumina-job-watchdog".into()).spawn(move||{
            while !manager.inner.shutting_down.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_secs(5));
                if manager.has_active(){continue}
                let Some(cfg)=manager.inner.library.lock().ok().and_then(|value|value.clone()) else {continue};
                let candidate=catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite")).ok().and_then(|conn|{
                    let now=Utc::now().to_rfc3339();
                    let _=conn.execute("UPDATE work_queue SET state='pending',updated_at=?1 WHERE state='processing' AND job_id IN(SELECT id FROM jobs WHERE lease_expires_at IS NOT NULL AND lease_expires_at<?1)",[&now]);
                    let _=conn.execute("UPDATE jobs SET instance_id=NULL,lease_expires_at=NULL,state=CASE WHEN stage IN('backup','backup_space_check') THEN 'protection_pending' ELSE 'interrupted' END,updated_at=?1 WHERE lease_expires_at IS NOT NULL AND lease_expires_at<?1",[&now]);
                    conn.query_row("SELECT id FROM jobs WHERE source_path NOT LIKE 'lumina://%' AND ((state='queued' AND EXISTS(SELECT 1 FROM work_queue q WHERE q.job_id=jobs.id AND q.state='pending')) OR (state='protection_pending' AND EXISTS(SELECT 1 FROM work_queue q WHERE q.job_id=jobs.id AND q.kind='backup' AND q.state='pending'))) ORDER BY CASE state WHEN 'queued' THEN 0 ELSE 1 END,created_at,id LIMIT 1",[],|row|row.get::<_,String>(0)).ok()
                });
                if let Some(job)=candidate {
                    crate::diagnostics::append("watchdog_dispatch",&format!("job={}",&job[..job.len().min(12)]));
                    if let Err(error)=manager.resume(cfg.clone(),job.clone()){
                        crate::diagnostics::append("watchdog_dispatch_failed",&format!("job={} error={}",&job[..job.len().min(12)],crate::process::sanitize(&error)));
                    }
                }
            }
        }).map_err(|error|{self.inner.watchdog_active.store(false,Ordering::Release);error.to_string()})?;
        Ok(())
    }
    pub fn resume(&self, cfg: LibraryConfig, job: String) -> Result<(), String> {
        let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
            .map_err(|e| e.to_string())?;
        let (source,name,stage,kind):(String,String,String,String)=conn.query_row("SELECT j.source_path,s.name,j.stage,COALESCE(j.job_kind,'import') FROM jobs j JOIN sources s ON s.id=j.source_id WHERE j.id=?1",[&job],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|e|e.to_string())?;
        drop(conn);
        if kind == "source_sync" {
            return self.spawn_source_sync(cfg, job);
        }
        if stage == "thumbnail" {
            return self.resume_background(cfg);
        }
        if matches!(
            stage.as_str(),
            "ready" | "batch_pending" | "copying" | "completed"
        ) {
            return self.start_consolidation(cfg, job);
        }
        if matches!(
            stage.as_str(),
            "protection_pending" | "backup" | "waiting_backup_space" | "backup_error"
        ) {
            return self.start_protection(cfg, job);
        }
        if matches!(stage.as_str(), "verification" | "verification_error") {
            return self.spawn_verification(cfg, job);
        }
        if stage == "technical_enrichment" {
            return self.spawn_format_enrichment(cfg, job);
        }
        self.reserve_durable(&cfg, &job)?;
        let cancel = self.token(&job)?;
        let manager = self.clone();
        let worker_job = job.clone();
        std::thread::Builder::new().name(format!("lumina-resume-{job}")).spawn(move||{let _guard=WorkerGuard::new(manager.clone(),cfg.clone(),worker_job.clone());if let Err(error)=engine::analyze_with_job_cancel(&cfg,&source,&name,Some(&worker_job),&cancel){if error=="JOB_CANCELED"{manager.mark_canceled(&cfg,&worker_job)}else if let Ok(conn)=catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite")){let _=conn.execute("UPDATE jobs SET state='failed',interruption_reason=?2,updated_at=?3 WHERE id=?1",params![worker_job,error,Utc::now().to_rfc3339()]);}}}).map_err(|e|e.to_string())?;
        Ok(())
    }
    pub fn retry_failed(&self, cfg: &LibraryConfig, job: &str) -> Result<i64, String> {
        let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
            .map_err(|e| e.to_string())?;
        let retry_stage:String=conn.query_row("SELECT CASE WHEN EXISTS(SELECT 1 FROM job_items WHERE job_id=?1 AND state IN('review','failed') AND COALESCE(last_error_kind,'validation') NOT IN('copy','backup')) THEN 'validation' ELSE 'copying' END",[job],|row|row.get(0)).map_err(|e|e.to_string())?;
        let changed=conn.execute("UPDATE job_items SET state='queued',attempts=attempts+1,updated_at=?2 WHERE job_id=?1 AND state IN('review','failed')",params![job,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
        conn.execute("UPDATE jobs SET state='interrupted',stage=?2,interruption_reason='Itens preparados para nova tentativa',updated_at=?3 WHERE id=?1",params![job,retry_stage,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
        Ok(changed as i64)
    }
    pub fn interrupt_running(cfg: &LibraryConfig) -> Result<(), String> {
        let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
            .map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE work_queue SET state='pending',updated_at=?1 WHERE state='processing'",
            [&now],
        )
        .map_err(|e| e.to_string())?;
        conn.execute("UPDATE jobs SET state='interrupted',interruption_reason='Aplicativo encerrado durante o processamento',instance_id=NULL,lease_expires_at=NULL,heartbeat_at=?1,updated_at=?1 WHERE state IN('queued','analyzing','consolidating','protecting','pausing','paused','canceling') AND (source_path NOT LIKE 'lumina://%' OR source_path IN('lumina://verification','lumina://maintenance'))",[now]).map_err(|e|e.to_string())?;
        Ok(())
    }
    pub fn recoverable(cfg: &LibraryConfig) -> Result<Vec<RecoverableJob>, String> {
        let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
            .map_err(|e| e.to_string())?;
        let mut stmt=conn.prepare("SELECT id,source_path,state,stage,interruption_reason,updated_at FROM jobs WHERE state='interrupted' AND source_path NOT LIKE 'lumina://%' ORDER BY updated_at DESC").map_err(|e|e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(RecoverableJob {
                    job_id: r.get(0)?,
                    source_path: r.get(1)?,
                    state: r.get(2)?,
                    stage: r.get(3)?,
                    interruption_reason: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    }
    pub fn discard(cfg: &LibraryConfig, job: &str) -> Result<(), String> {
        let conn = catalog::open(&Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"))
            .map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT temp_path FROM job_items WHERE job_id=?1 AND temp_path IS NOT NULL")
            .map_err(|e| e.to_string())?;
        let paths = stmt
            .query_map([job], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        drop(stmt);
        let owned = Path::new(&cfg.master_path).join(".lumina/temp").join(job);
        for value in paths {
            let path = Path::new(&value);
            if path.starts_with(&owned) && path.is_file() {
                let _ = fs::remove_file(path);
            }
        }
        conn.execute("UPDATE jobs SET state='canceled',interruption_reason='Descartado pelo usuário',finished_at=?2,updated_at=?2 WHERE id=?1",params![job,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
        Ok(())
    }
    pub fn instance_id(&self) -> &str {
        &self.inner.instance_id
    }
}

pub fn emit_progress(app: tauri::AppHandle, cfg: LibraryConfig, job: String) {
    let _ = std::thread::Builder::new()
        .name(format!("lumina-events-{job}"))
        .spawn(move || {
            let mut ticks = 0u8;
            while let Ok(snapshot) = engine::job_progress(&cfg, &job) {
                if ticks == 0 {
                    if let Ok(conn) = catalog::open(
                        &Path::new(&cfg.master_path).join(".lumina/catalog.sqlite"),
                    ) {
                        let now = Utc::now();
                        let _ = conn.execute(
                            "UPDATE jobs SET heartbeat_at=?2,lease_expires_at=?3 WHERE id=?1 AND instance_id IS NOT NULL",
                            params![job,now.to_rfc3339(),(now+ChronoDuration::seconds(30)).to_rfc3339()],
                        );
                    }
                }
                ticks = (ticks + 1) % 10;
                let terminal = matches!(
                    snapshot.state.as_str(),
                    "ready"
                        | "batch_pending"
                        | "protection_pending"
                        | "waiting_space"
                        | "waiting_backup_space"
                        | "completed"
                        | "backup_error"
                        | "failed"
                        | "canceled"
                        | "interrupted"
                );
                let _ = app.emit("job-progress", &snapshot);
                if terminal {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn migration_reservation_excludes_workers_and_releases_on_failure() {
        let manager = super::JobManager::new();
        let permit = manager.reserve_maintenance().unwrap();
        assert!(manager.has_active());
        assert!(manager.reserve("another-job").is_err());
        assert!(manager.begin_submission().is_err());
        drop(permit);
        assert!(!manager.has_active());
        assert!(manager.begin_submission().is_ok());
    }
    use super::*;
    #[test]
    fn discard_removes_only_job_owned_temporaries() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let master = root.join("master");
        let backup = root.join("backup");
        let owned_dir = master.join(".lumina/temp/job");
        fs::create_dir_all(&owned_dir).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let owned = owned_dir.join("1.part");
        let outside = root.join("outside.part");
        fs::write(&owned, b"owned").unwrap();
        fs::write(&outside, b"keep").unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        conn.execute(
            "INSERT INTO sources(id,name,path,volume_label)VALUES('s','s','source','v')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO jobs(id,source_id,source_path,state,created_at,updated_at)VALUES('job','s','source','interrupted',?1,?1)",[Utc::now().to_rfc3339()]).unwrap();
        for (id, path) in [(1, owned.to_string_lossy()), (2, outside.to_string_lossy())] {
            conn.execute("INSERT INTO job_items(id,job_id,source_path,filename,extension,media_type,temp_path,created_at,updated_at)VALUES(?1,'job',?2,'f','jpg','photo',?3,?4,?4)",params![id,format!("source-{id}"),path,Utc::now().to_rfc3339()]).unwrap();
        }
        drop(conn);
        JobManager::discard(&cfg, "job").unwrap();
        assert!(!owned.exists());
        assert!(outside.exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn analysis_queue_configuration_is_kept_without_a_volatile_job_queue() {
        let manager = JobManager::new();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: "master".into(),
            backup_path: "backup".into(),
            created_at: Utc::now().to_rfc3339(),
        };
        *manager.inner.library.lock().unwrap() = Some(cfg);
        assert!(manager.inner.library.lock().unwrap().is_some());
    }

    #[test]
    fn restart_recovers_processing_work_from_the_catalog() {
        let root = std::env::temp_dir().join(format!("lumina-restart-{}", Uuid::new_v4()));
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(master.join(".lumina")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO sources(id,name,path,volume_label)VALUES('s','s','source','v')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO jobs(id,source_id,source_path,state,stage,created_at,updated_at)VALUES('j','s','source','analyzing','validation',?1,?1)",[&now]).unwrap();
        conn.execute("INSERT INTO work_queue(job_id,kind,state,created_at,updated_at)VALUES('j','verification','processing',?1,?1)",[&now]).unwrap();
        conn.execute("INSERT INTO jobs(id,source_id,source_path,state,stage,created_at,updated_at)VALUES('verify','s','lumina://verification','protecting','verification',?1,?1),('protect','s','lumina://maintenance','protecting','backup',?1,?1)",[&now]).unwrap();
        drop(conn);
        JobManager::interrupt_running(&cfg).unwrap();
        assert_eq!(JobManager::recoverable(&cfg).unwrap().len(), 1);
        let states = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        assert_eq!(states.query_row("SELECT COUNT(*) FROM jobs WHERE id IN('verify','protect') AND state='interrupted'",[],|row|row.get::<_,i64>(0)).unwrap(),2);
        drop(states);
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        assert_eq!(
            conn.query_row("SELECT state FROM work_queue WHERE job_id='j'", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap(),
            "pending"
        );
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn interrupted_source_sync_resumes_from_its_durable_job() {
        let root = std::env::temp_dir().join(format!("lumina-sync-resume-{}", Uuid::new_v4()));
        let master = root.join("master");
        let backup = root.join("backup");
        let source = root.join("source");
        fs::create_dir_all(master.join(".lumina")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("photo.jpg"), b"resume").unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        conn.execute("INSERT INTO sources(id,name,path,volume_label,mount_path)VALUES('s','Fonte','key','v',?1)",[source.to_string_lossy().as_ref()]).unwrap();
        drop(conn);
        let job = crate::sync::queue(&cfg, "s").unwrap();
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        conn.execute("UPDATE jobs SET state='interrupted' WHERE id=?1", [&job])
            .unwrap();
        drop(conn);
        let manager = JobManager::new();
        manager.resume(cfg.clone(), job.clone()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
            let state: String = conn
                .query_row("SELECT state FROM jobs WHERE id=?1", [&job], |row| {
                    row.get(0)
                })
                .unwrap();
            drop(conn);
            if state == "completed" {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "sincronização não retomou: {state}"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(source.join("photo.jpg").is_file());
        while manager.has_active() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            !manager.has_active(),
            "worker não liberou o lease apó concluir"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn consolidation_requested_while_a_worker_releases_is_durably_dispatched() {
        let root =
            std::env::temp_dir().join(format!("lumina-consolidation-dispatch-{}", Uuid::new_v4()));
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(&master).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "Teste".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        conn.execute(
            "INSERT INTO sources(id,name,path,volume_label)VALUES('s','Fonte','source','v')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO jobs(id,source_id,source_path,state,stage,created_at,updated_at)VALUES('consolidate','s','source','ready','ready',?1,?1)",[Utc::now().to_rfc3339()]).unwrap();
        drop(conn);
        let manager = JobManager::new();
        manager.reserve("busy").unwrap();
        manager
            .start_consolidation(cfg.clone(), "consolidate".into())
            .unwrap();
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        assert_eq!(
            conn.query_row("SELECT state FROM jobs WHERE id='consolidate'", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap(),
            "queued"
        );
        drop(conn);
        manager.release("busy");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
            let state = conn
                .query_row("SELECT state FROM jobs WHERE id='consolidate'", [], |row| {
                    row.get::<_, String>(0)
                })
                .unwrap();
            drop(conn);
            if state == "protection_pending" && !manager.has_active() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "consolidação permaneceu em {state}"
            );
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        drop(manager);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn thumbnail_maintenance_recovers_silently_and_deduplicates_legacy_work() {
        let root = std::env::temp_dir().join(format!("lumina-thumbs-restart-{}", Uuid::new_v4()));
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(master.join(".lumina/cache/thumbnails")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute("INSERT INTO sources(id,name,path,volume_label)VALUES('s','s','source','v'),('_lumina_maintenance','Manutenção','lumina://maintenance','internal')",[]).unwrap();
        conn.execute("INSERT INTO jobs(id,source_id,source_path,state,stage,created_at,updated_at)VALUES('import','s','source','queued','thumbnail',?1,?1),('_thumbnail_background','_lumina_maintenance','lumina://thumbnails','queued','thumbnail',?1,?1)",[&now]).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('a',?1,'a.jpg','photo','jpg',?2,'file',1,'a.jpg',?2)",params!["a".repeat(64),&now]).unwrap();
        conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,state,updated_at)VALUES('a',?1,'thumb.jpg','ready',?2)",params![crate::media::THUMBNAIL_VERSION,&now]).unwrap();
        conn.execute("INSERT INTO work_queue(job_id,asset_id,kind,state,created_at,updated_at)VALUES('import','a','thumbnail','completed',?1,?1),('_thumbnail_background','a','thumbnail','processing',?1,?1)",[&now]).unwrap();
        drop(conn);

        JobManager::interrupt_running(&cfg).unwrap();
        let recoverable = JobManager::recoverable(&cfg).unwrap();
        assert_eq!(recoverable.len(), 1);
        assert_eq!(recoverable[0].job_id, "import");
        JobManager::new().resume_background(cfg.clone()).unwrap();

        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        assert_eq!(
            conn.query_row(
                "SELECT state FROM jobs WHERE id='_thumbnail_background'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "completed"
        );
        assert_eq!(
            conn.query_row(
                "SELECT COUNT(*) FROM work_queue WHERE asset_id='a' AND kind='thumbnail'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row(
                "SELECT state FROM work_queue WHERE asset_id='a' AND kind='thumbnail'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "completed"
        );
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn thumbnail_maintenance_does_not_retry_permanent_failures_on_restart() {
        let root = std::env::temp_dir().join(format!("lumina-thumbs-failed-{}", Uuid::new_v4()));
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(master.join(".lumina")).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "t".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        let now = Utc::now().to_rfc3339();
        conn.execute("INSERT INTO sources(id,name,path,volume_label)VALUES('_lumina_maintenance','maintenance','lumina://maintenance','internal')",[]).unwrap();
        conn.execute("INSERT INTO jobs(id,source_id,source_path,state,stage,created_at,updated_at)VALUES('_thumbnail_background','_lumina_maintenance','lumina://thumbnails','queued','thumbnail',?1,?1)",[&now]).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('failed',?1,'failed.dng','raw','dng',?2,'file',1,'failed.dng',?2)",params!["f".repeat(64),&now]).unwrap();
        conn.execute("INSERT INTO thumbnails(asset_id,generator_version,path,state,last_error,updated_at)VALUES('failed',?1,'','failed','unsupported',?2)",params![crate::media::THUMBNAIL_VERSION,&now]).unwrap();
        conn.execute("INSERT INTO work_queue(job_id,asset_id,kind,state,attempts,last_error,created_at,updated_at)VALUES('_thumbnail_background','failed','thumbnail','failed',5,'unsupported',?1,?1)",[&now]).unwrap();
        drop(conn);

        JobManager::new().resume_background(cfg.clone()).unwrap();

        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        let state: (String, i64) = conn.query_row("SELECT state,attempts FROM work_queue WHERE asset_id='failed' AND kind='thumbnail'",[],|row|Ok((row.get(0)?,row.get(1)?))).unwrap();
        assert_eq!(state, ("failed".into(), 5));
        drop(conn);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn queued_metadata_work_starts_after_the_current_user_job_finishes() {
        let root =
            std::env::temp_dir().join(format!("lumina-metadata-dispatch-{}", Uuid::new_v4()));
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(&master).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "Teste".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let manager = JobManager::new();
        *manager.inner.library.lock().unwrap() = Some(cfg.clone());
        manager.reserve("busy").unwrap();
        let metadata = manager.start_format_enrichment(cfg.clone()).unwrap();
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        assert_eq!(
            conn.query_row("SELECT state FROM jobs WHERE id=?1", [&metadata], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
            "queued"
        );
        drop(conn);
        manager.release("busy");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
            let state = conn
                .query_row("SELECT state FROM jobs WHERE id=?1", [&metadata], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap();
            drop(conn);
            if state == "completed" && !manager.has_active() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "metadados permaneceram em {state}"
            );
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        drop(manager);
        std::thread::sleep(std::time::Duration::from_millis(50));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn protection_requested_during_another_job_is_dispatched_after_it() {
        let root =
            std::env::temp_dir().join(format!("lumina-protection-dispatch-{}", Uuid::new_v4()));
        let master = root.join("master");
        let backup = root.join("backup");
        fs::create_dir_all(&master).unwrap();
        fs::create_dir_all(&backup).unwrap();
        let cfg = LibraryConfig {
            id: "l".into(),
            name: "Teste".into(),
            master_path: master.to_string_lossy().into(),
            backup_path: backup.to_string_lossy().into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        conn.execute(
            "INSERT INTO sources(id,name,path,volume_label)VALUES('s','Fonte','source','v')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO jobs(id,source_id,source_path,state,stage,created_at,updated_at)VALUES('protect','s','source','protection_pending','protection_pending',?1,?1)",[Utc::now().to_rfc3339()]).unwrap();
        drop(conn);
        let manager = JobManager::new();
        manager.reserve("busy").unwrap();
        manager
            .start_protection(cfg.clone(), "protect".into())
            .unwrap();
        let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
        assert_eq!(
            conn.query_row("SELECT state FROM jobs WHERE id='protect'", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap(),
            "queued"
        );
        drop(conn);
        manager.release("busy");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let conn = catalog::open(&master.join(".lumina/catalog.sqlite")).unwrap();
            let state = conn
                .query_row("SELECT state FROM jobs WHERE id='protect'", [], |row| {
                    row.get::<_, String>(0)
                })
                .unwrap();
            drop(conn);
            if state == "completed" && !manager.has_active() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "proteção permaneceu em {state}"
            );
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        drop(manager);
        std::thread::sleep(std::time::Duration::from_millis(50));
        fs::remove_dir_all(root).unwrap();
    }
}
