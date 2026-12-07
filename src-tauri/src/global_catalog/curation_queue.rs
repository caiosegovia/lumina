//! Bounded, read-only proposal pages. Approval re-derives every effect, verifies
//! replacement primaries, and records one reversible transaction for the batch.
use super::*;
use rusqlite::TransactionBehavior;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Effect {
    pub content: Content,
    pub decision: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub capture_id: i64,
    pub anchor: Content,
    pub reason: String,
    pub explanation: Vec<String>,
    pub cautions: Vec<String>,
    pub versions: usize,
    pub copies: i64,
    pub already_excluded: usize,
    pub effects: Vec<Effect>,
    pub cover: Option<i64>,
    pub requires_visual_confirmation: bool,
    pub signature: String,
    pub next_step: Option<String>,
    pub replacement: Option<Content>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuePage {
    pub revision: i64,
    pub items: Vec<Suggestion>,
    pub next: Option<i64>,
    pub scanned: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub revision: i64,
    pub items: Vec<Suggestion>,
    pub preserve: usize,
    pub retire: usize,
    pub preserve_bytes: i64,
    pub signature: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Approval {
    pub expected_revision: i64,
    pub source_id: Option<String>,
    pub capture_ids: Vec<i64>,
    pub signature: String,
    pub visually_confirmed: bool,
}

fn digest(value: &impl Serialize) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(value).map_err(err)?)
    ))
}
fn in_scope(conn: &Connection, capture: i64, source: Option<&str>) -> Result<bool> {
    conn.query_row("SELECT EXISTS(SELECT 1 FROM capture_members m JOIN source_files f ON f.content_id=m.content_id WHERE m.capture_id=?1 AND f.state='observed' AND (?2 IS NULL OR f.source_id=?2))",params![capture,source],|r|r.get(0)).map_err(err)
}
fn suggestion(conn: &Connection, capture: i64) -> Result<Suggestion> {
    let preferred: i64 = conn
        .query_row(
            "SELECT preferred FROM capture_groups WHERE id=?1",
            [capture],
            |r| r.get(0),
        )
        .map_err(err)?;
    let ids = {
        let mut s=conn.prepare("SELECT content_id FROM capture_members WHERE capture_id=?1 ORDER BY content_id LIMIT 501").map_err(err)?;
        let rows = s
            .query_map([capture], |r| r.get::<_, i64>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows
    };
    if ids.is_empty() || ids.len() > 500 {
        return Err("Atualize as capturas; um grupo excede o limite de revisão.".into());
    }
    let members = ids
        .iter()
        .map(|id| review::content(conn, *id))
        .collect::<Result<Vec<_>>>()?;
    let reports = ids
        .iter()
        .map(|id| version_proposals::report(conn, *id))
        .collect::<Result<Vec<_>>>()?;
    let copies = members.iter().map(|m| m.copies).sum();
    let excluded = members.iter().filter(|m| m.decision == "exclude").count();
    let mut preserve_only = None;
    let mut p = Suggestion {
        capture_id: capture,
        anchor: review::content(conn, preferred)?,
        reason: "uncertain".into(),
        explanation: vec![],
        cautions: vec![],
        versions: members.len(),
        copies,
        already_excluded: excluded,
        effects: vec![],
        cover: None,
        requires_visual_confirmation: false,
        signature: String::new(),
        next_step: None,
        replacement: None,
    };
    let burst: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM burst_members WHERE capture_id=?1)",
            [capture],
            |r| r.get(0),
        )
        .map_err(err)?;
    if burst {
        p.reason = "burst".into();
        p.explanation.push("Esta captura pertence a um burst. As capturas da sequência continuam distintas e são preservadas individualmente.".into());
    } else if members.len() == 1 {
        p.reason = if copies > 1 { "copies" } else { "single" }.into();
        p.explanation.push(if copies>1 {format!("{copies} locais contêm os mesmos bytes, identificados por SHA-256. A centralização precisa de um único arquivo para este conteúdo.")} else {"Não há outras versões vinculadas a esta captura. A sugestão é preservar o arquivo.".into()});
    } else if reports.iter().any(version_proposals::editor)
        || photo_evidence::has_edits(conn, capture)?
    {
        p.reason = "edits".into();
        p.explanation.push("Há identificação de editor ou indícios visuais de recorte/tratamento entre as versões. A sugestão é preservar as versões pendentes para manter original e possíveis edições relevantes.".into());
        p.cautions.push("O nome do editor não comprova uma alteração visível. Confira os recortes e tratamentos quando necessário.".into());
    } else if members.iter().any(|m| m.family.as_deref() == Some("raw")) {
        p.reason = "complementary".into();
        p.explanation.push("Há RAW e outras versões vinculadas à mesma captura. Formatos complementares serão preservados; a semelhança não os torna cópias idênticas.".into());
    } else {
        // Compare the largest eligible photo with one preserved lower-resolution
        // version. No quadratic pair search, automatic linking, or burst merging.
        let largest = members
            .iter()
            .zip(&reports)
            .filter(|(m, _)| m.family.as_deref() == Some("photo") && m.decision != "exclude")
            .filter_map(|(m, r)| {
                Some((
                    m.id,
                    version_proposals::number(r, "width")?
                        * version_proposals::number(r, "height")?,
                ))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|v| v.0);
        if let Some(best) = largest {
            let old = members
                .iter()
                .filter(|m| m.id != best && m.decision != "exclude")
                .min_by_key(|m| (m.id != preferred, m.decision != "preserve", m.id));
            if let Some(old) = old {
                let evidence = version_proposals::assess(conn, old.id, best)?;
                if evidence.preferred == Some(best) {
                    if !evidence.can_replace {
                        p.next_step = evidence.cautions.last().cloned();
                    }
                    p.reason = "resolution".into();
                    p.explanation.extend(evidence.reasons);
                    p.cautions.extend(evidence.cautions);
                    if evidence.can_replace {
                        p.effects.push(Effect {
                            content: review::content(conn, old.id)?,
                            decision: "exclude".into(),
                        });
                        p.cover = Some(best);
                        p.replacement = Some(review::content(conn, best)?);
                        p.requires_visual_confirmation = true;
                    } else {
                        preserve_only = Some(best);
                        p.explanation.push("Primeiro preserve e centralize a versão indicada. As versões menores continuam com suas escolhas; uma substituição será apresentada depois da cópia, para sua conferência visual.".into());
                    }
                }
            }
        }
        if p.reason == "uncertain" {
            p.explanation.push("As versões estão vinculadas, mas os atributos disponíveis não justificam dispensar uma delas. A sugestão conserva as versões pendentes.".into());
            p.cautions.push("Uma alteração de cor, recorte ou conteúdo sem identificação do editor pode ser uma edição relevante. Compare antes de dispensar.".into());
        }
    }
    // Do not combine a retirement with new preservation choices. Centralize new
    // versions first, then compare again; a batch has one unambiguous effect.
    if !p.requires_visual_confirmation {
        for m in &members {
            if m.decision == "pending" && preserve_only.is_none_or(|id| id == m.id) {
                p.effects.push(Effect {
                    content: review::content(conn, m.id)?,
                    decision: "preserve".into(),
                });
            }
        }
    }
    if excluded > 0 {
        p.cautions.push(format!("{excluded} versão(ões) já marcada(s) para não incluir continuará(ão) com essa escolha."));
    }
    if reports
        .iter()
        .any(|r| r.as_ref().is_none_or(|r| r.state != "decoded"))
    {
        p.cautions.push("Há arquivos sem leitura completa confirmada. Preservar não significa declarar o arquivo saudável.".into());
    }
    p.cautions.push("A proposta considera apenas as fontes já analisadas. Nenhum arquivo é copiado ou apagado ao aprovar.".into());
    // Include cached evidence, not only review_clock: metadata extraction can
    // change without a user decision. Approval must reject a changed preview.
    p.signature = digest(&(&p, &members, &reports))?;
    Ok(p)
}
fn preview(conn: &Connection, source: Option<&str>, ids: &[i64]) -> Result<Preview> {
    if ids.is_empty() || ids.len() > 50 {
        return Err("Selecione de 1 a 50 propostas por lote.".into());
    }
    let unique: BTreeSet<_> = ids.iter().copied().collect();
    if unique.len() != ids.len() {
        return Err("Há capturas repetidas no lote.".into());
    }
    let mut p = Preview {
        revision: review::revision(conn)?,
        items: vec![],
        preserve: 0,
        retire: 0,
        preserve_bytes: 0,
        signature: String::new(),
    };
    let mut versions = 0;
    for id in unique {
        if !in_scope(conn, id, source)? {
            return Err(
                "Uma captura não pertence mais à fonte escolhida. Atualize a seleção.".into(),
            );
        }
        let item = suggestion(conn, id)?;
        versions += item.versions;
        if versions > 500 {
            return Err("O lote ultrapassa 500 versões. Reduza a seleção.".into());
        }
        if item.effects.is_empty() {
            return Err(
                "Uma proposta já foi resolvida ou precisa de outra etapa. Atualize a seleção."
                    .into(),
            );
        }
        for effect in &item.effects {
            if effect.decision == "preserve" {
                p.preserve += 1;
                p.preserve_bytes += effect.content.bytes;
            } else {
                p.retire += 1;
            }
        }
        p.items.push(item);
    }
    p.signature = digest(&(source, &p))?;
    Ok(p)
}
impl Workspace {
    pub fn curation_queue(
        &self,
        source: Option<&str>,
        after: i64,
        reason: &str,
    ) -> Result<QueuePage> {
        if ![
            "all",
            "copies",
            "single",
            "edits",
            "complementary",
            "resolution",
            "uncertain",
            "burst",
        ]
        .contains(&reason)
        {
            return Err("Motivo de revisão inválido.".into());
        }
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let ids = {
            let mut s=tx.prepare("SELECT g.id FROM capture_groups g WHERE g.id>?1 AND EXISTS(SELECT 1 FROM capture_members m JOIN source_files f ON f.content_id=m.content_id WHERE m.capture_id=g.id AND f.state='observed' AND (?2 IS NULL OR f.source_id=?2)) ORDER BY g.id LIMIT 51").map_err(err)?;
            let rows = s
                .query_map(params![after, source], |r| r.get::<_, i64>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let next = if ids.len() > 50 { Some(ids[49]) } else { None };
        let scanned = ids.len().min(50);
        let mut items = vec![];
        for id in ids.into_iter().take(50) {
            let p = suggestion(&tx, id)?;
            if reason == "all" || p.reason == reason {
                items.push(p);
            }
        }
        Ok(QueuePage {
            revision: review::revision(&tx)?,
            items,
            next,
            scanned,
        })
    }
    pub fn curation_preview(&self, source: Option<&str>, ids: &[i64]) -> Result<Preview> {
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        preview(&tx, source, ids)
    }
    pub fn approve_curation(&self, approval: Approval) -> Result<i64> {
        {
            let _work = self.work_slot()?;
        }
        let _media = self.media_gate.lock().map_err(err)?;
        let mut conn = self.open()?;
        let p = {
            let tx = conn.transaction().map_err(err)?;
            review::check_revision(&tx, approval.expected_revision)?;
            preview(&tx, approval.source_id.as_deref(), &approval.capture_ids)?
        };
        if p.signature != approval.signature {
            return Err(
                "Os atributos ou a proposta mudaram. Atualize o resumo antes de aprovar.".into(),
            );
        }
        if p.retire > 0 && !approval.visually_confirmed {
            return Err(
                "Confira visualmente todas as substituições selecionadas antes de aprovar o lote."
                    .into(),
            );
        }
        let mut verified = vec![];
        for item in &p.items {
            if let Some(id) = item.cover {
                let c = review::content(&conn, id)?;
                let (path, name) = archive::archive_media(&conn, id)?
                    .ok_or("Conecte o acervo com a versão indicada antes de substituir.")?;
                verified.push((
                    id,
                    media_access::open_media(
                        path,
                        &c.sha256,
                        0,
                        name,
                        &CancellationToken::default(),
                    )?,
                ));
            }
        }
        {
            let _work = self.work_slot()?;
        }
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        review::check_revision(&tx, approval.expected_revision)?;
        let current = preview(&tx, approval.source_id.as_deref(), &approval.capture_ids)?;
        if current.signature != p.signature {
            return Err("A proposta mudou durante a conferência. Revise o lote novamente.".into());
        }
        for (id, file) in &verified {
            if archive::archive_media(&tx, *id)?.is_none_or(|(path, _)| path != file.path) {
                return Err("O local da versão centralizada mudou durante a conferência. Atualize a proposta.".into());
            }
        }
        let mut before = groups::organization_snapshot(&tx, &approval.capture_ids)?;
        for item in &current.items {
            for effect in &item.effects {
                retirements::clear(&tx, effect.content.id)?;
                let old = tx
                    .query_row(
                        "SELECT value FROM preservation WHERE content_id=?1",
                        [effect.content.id],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(err)?;
                before.decisions.push((effect.content.id, old));
                tx.execute("INSERT INTO preservation VALUES(?1,?2) ON CONFLICT(content_id) DO UPDATE SET value=excluded.value",params![effect.content.id,effect.decision]).map_err(err)?;
            }
            if let Some(cover) = item.cover {
                tx.execute(
                    "UPDATE capture_groups SET preferred=?2 WHERE id=?1",
                    params![item.capture_id, cover],
                )
                .map_err(err)?;
            }
        }
        let explanation = serde_json::to_string(&current).map_err(err)?;
        let rev = review::record(
            &tx,
            "curation_batch",
            current.items[0].anchor.id,
            None,
            None,
            Some(&explanation),
        )?;
        groups::save_snapshot(&tx, rev, &before)?;
        for item in &current.items {
            if let Some(preferred) = item.cover {
                for e in &item.effects {
                    if e.decision == "exclude" {
                        retirements::approve(&tx, e.content.id, preferred, rev)?;
                    }
                }
            }
        }
        tx.commit().map_err(err)?;
        drop(verified);
        Ok(rev)
    }
}
#[tauri::command]
pub async fn global_curation_queue(
    source_id: Option<String>,
    after: i64,
    reason: String,
    state: tauri::State<'_, Shared>,
) -> Result<QueuePage> {
    let w = state.inner().clone();
    blocking(move || w.curation_queue(source_id.as_deref(), after, &reason)).await
}
#[tauri::command]
pub async fn preview_global_curation(
    source_id: Option<String>,
    capture_ids: Vec<i64>,
    state: tauri::State<'_, Shared>,
) -> Result<Preview> {
    let w = state.inner().clone();
    blocking(move || w.curation_preview(source_id.as_deref(), &capture_ids)).await
}
#[tauri::command]
pub async fn approve_global_curation(
    approval: Approval,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.approve_curation(approval)).await
}
