//! Attribute evidence supports a human comparison. It never establishes visual
//! equivalence or schedules deletion of the former version.
use super::*;
use crate::source_media::Inspection;
use rusqlite::TransactionBehavior;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attribute {
    key: String,
    label: String,
    left: Option<serde_json::Value>,
    right: Option<serde_json::Value>,
    left_estimated: bool,
    right_estimated: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub revision: i64,
    pub preferred: Option<i64>,
    pub previous: Option<i64>,
    pub can_replace: bool,
    pub reasons: Vec<String>,
    pub cautions: Vec<String>,
    pub attributes: Vec<Attribute>,
    pub visual: Option<photo_evidence::Evidence>,
}
pub(super) fn report(conn: &Connection, id: i64) -> Result<Option<Inspection>> {
    let value: Option<String> = conn
        .query_row(
            "SELECT report_json FROM content_media WHERE content_id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    Ok(value.and_then(|v| serde_json::from_str(&v).ok()))
}
fn field<'a>(report: &'a Option<Inspection>, key: &str) -> Option<&'a crate::source_media::Field> {
    report.as_ref()?.fields.iter().find(|f| f.key == key)
}
pub(super) fn number(report: &Option<Inspection>, key: &str) -> Option<f64> {
    let v = &field(report, key)?.value;
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
}
pub(super) fn editor(report: &Option<Inspection>) -> bool {
    field(report, "software")
        .and_then(|f| f.value.as_str())
        .is_some_and(|s| {
            let s = s.to_lowercase();
            [
                "photoshop",
                "lightroom",
                "darktable",
                "capture one",
                "affinity",
                "gimp",
                "snapseed",
            ]
            .iter()
            .any(|term| s.contains(term))
        })
}
pub(super) fn assess(conn: &Connection, left: i64, right: i64) -> Result<Proposal> {
    assess_inner(conn, left, right, false)
}
pub(super) fn assess_retired(conn: &Connection, left: i64, right: i64) -> Result<Proposal> {
    assess_inner(conn, left, right, true)
}
fn assess_inner(conn: &Connection, left: i64, right: i64, retired: bool) -> Result<Proposal> {
    if left == right {
        return Err("Escolha duas versões diferentes.".into());
    }
    let a = review::content(conn, left)?;
    let b = review::content(conn, right)?;
    let ar = report(conn, left)?;
    let br = report(conn, right)?;
    let mut p=Proposal{revision:review::revision(conn)?,preferred:None,previous:None,can_replace:false,reasons:vec![],cautions:vec!["Mais pixels e mais bytes não comprovam melhor qualidade. Confira nitidez, recorte, cor e conteúdo na comparação.".into()],attributes:vec![],visual:photo_evidence::cached(conn,left,right)?};
    for (key, label) in [
        ("width", "Largura (px)"),
        ("height", "Altura (px)"),
        ("capturedAt", "Data de captura"),
        ("model", "Equipamento"),
        ("software", "Software informado"),
        ("latitude", "Latitude"),
        ("longitude", "Longitude"),
        ("duration", "Duração"),
        ("codec", "Codec"),
    ] {
        let av = field(&ar, key).map(|f| f.value.clone());
        let bv = field(&br, key).map(|f| f.value.clone());
        if av.is_some() || bv.is_some() {
            p.attributes.push(Attribute {
                key: key.into(),
                label: label.into(),
                left: av,
                right: bv,
                left_estimated: field(&ar, key).is_some_and(|f| f.estimated),
                right_estimated: field(&br, key).is_some_and(|f| f.estimated),
            });
        }
    }
    p.attributes.push(Attribute {
        key: "bytes".into(),
        label: "Tamanho (bytes)".into(),
        left: Some(a.bytes.into()),
        right: Some(b.bytes.into()),
        left_estimated: false,
        right_estimated: false,
    });
    if groups::capture_id(conn, left)? != groups::capture_id(conn, right)? {
        p.cautions.push("Confirme primeiro se são versões da mesma captura. Fotos de um burst continuam separadas.".into());
        return Ok(p);
    }
    if super::version_organization::differs(conn, left, right)? {
        p.cautions.push("As versões têm tags ou álbuns diferentes. Preserve a organização específica ou alinhe as associações antes de propor substituição.".into());
        return Ok(p);
    }
    if a.family.as_deref() != Some("photo") || b.family.as_deref() != Some("photo") {
        p.cautions.push("RAW/JPEG são complementares; vídeos e outros formatos precisam de avaliação própria. Preserve as versões relevantes.".into());
        return Ok(p);
    }
    if ar.as_ref().is_none_or(|r| r.state != "decoded")
        || br.as_ref().is_none_or(|r| r.state != "decoded")
    {
        p.cautions.push("A leitura completa das duas imagens ainda não foi confirmada. Confira os arquivos antes de propor uma substituição.".into());
        return Ok(p);
    }
    if editor(&ar) || editor(&br) {
        p.cautions.push("Há metadados de edição. A proposta é preservar original e edição; resolução maior não justifica retirar uma edição relevante.".into());
        return Ok(p);
    }
    if let Some(e) = &p.visual {
        if ["possible_crop", "color_change", "different"].contains(&e.classification.as_str()) {
            p.cautions.push(e.detail.clone());
            return Ok(p);
        }
        p.reasons.push(e.label.clone());
    }
    if let (Some(a), Some(b)) = (field(&ar, "capturedAt"), field(&br, "capturedAt")) {
        if !a.estimated && !b.estimated && a.value != b.value {
            p.cautions.push(
                "As datas de captura diferem. Resolva a diferença antes de substituir uma versão."
                    .into(),
            );
            return Ok(p);
        }
    }
    let (Some(aw), Some(ah), Some(bw), Some(bh)) = (
        number(&ar, "width"),
        number(&ar, "height"),
        number(&br, "width"),
        number(&br, "height"),
    ) else {
        p.cautions.push(
            "Faltam dimensões confiáveis para explicar uma vantagem entre as versões.".into(),
        );
        return Ok(p);
    };
    if ((aw / ah) / (bw / bh) - 1.0).abs() > 0.01 {
        p.cautions.push("As proporções diferem: pode haver um recorte relevante. Preserve as duas até conferir.".into());
        return Ok(p);
    }
    let (preferred, previous, new, old) = if aw >= bw && ah >= bh && (aw > bw || ah > bh) {
        (left, right, &ar, &br)
    } else if bw >= aw && bh >= ah && (bw > aw || bh > ah) {
        (right, left, &br, &ar)
    } else {
        p.cautions.push("As dimensões não apontam uma versão superior. Avalie as diferenças sem dispensar uma delas por tamanho.".into());
        return Ok(p);
    };
    p.preferred = Some(preferred);
    p.previous = Some(previous);
    p.reasons.push(format!(
        "A versão indicada tem mais pixels, mantendo a proporção da outra: {} × {} e {} × {} px.",
        aw as u64, ah as u64, bw as u64, bh as u64
    ));
    p.reasons.push("As versões já estão vinculadas à mesma captura. A equivalência visual precisa da sua confirmação.".into());
    for key in ["capturedAt", "make", "model", "latitude", "longitude"] {
        if let Some(old) = field(old, key).filter(|f| !f.estimated) {
            if field(new, key).is_none_or(|new| new.estimated || new.value != old.value) {
                p.cautions.push("A versão atual tem metadados ausentes ou diferentes na indicada. Preserve ambas até reunir ou resolver essas informações.".into());
                return Ok(p);
            }
        }
    }
    if !retired && review::decision(conn, previous)? == "exclude" {
        p.cautions.push(
            "A outra versão já está marcada para não incluir. Ajuste as escolhas individualmente se quiser reconsiderar."
                .into(),
        );
        return Ok(p);
    }
    let archived: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM archive_files WHERE content_id=?1)",
            [preferred],
            |r| r.get(0),
        )
        .map_err(err)?;
    if !archived || review::decision(conn, preferred)? != "preserve" {
        p.cautions.push("Preserve e centralize a versão indicada primeiro. A outra versão mantém sua escolha até uma nova aprovação.".into());
        return Ok(p);
    }
    p.can_replace = true;
    Ok(p)
}
impl Workspace {
    pub fn version_proposal(&self, left: i64, right: i64) -> Result<Proposal> {
        let cancel = CancellationToken::default();
        self.inspect_content(left, &cancel)?;
        self.inspect_content(right, &cancel)?;
        self.compare_cached_photos(left, right)?;
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        assess(&tx, left, right)
    }
    pub fn replace_version(
        &self,
        expected: i64,
        previous: i64,
        preferred: i64,
        confirmed: bool,
    ) -> Result<i64> {
        {
            let _work = self.work_slot()?;
        }
        if !confirmed {
            return Err("Confirme na comparação que a versão indicada mantém o conteúdo e não dispensa uma edição relevante.".into());
        }
        let _media = self.media_gate.lock().map_err(err)?;
        let mut conn = self.open()?;
        // Verify the registered primary, never a source fallback. Keep its stable
        // read handle through the transaction so Windows cannot replace it.
        let content = review::content(&conn, preferred)?;
        let (path, name) = archive::archive_media(&conn, preferred)?
            .ok_or("Centralize a versão indicada antes de substituir.")?;
        let _verified = media_access::open_media(
            path,
            &content.sha256,
            0,
            name,
            &CancellationToken::default(),
        )?;
        {
            let _work = self.work_slot()?;
        }
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        review::check_revision(&tx, expected)?;
        if archive::archive_media(&tx, preferred)?.is_none_or(|(path, _)| path != _verified.path) {
            return Err(
                "O local da versão centralizada mudou durante a conferência. Atualize a proposta."
                    .into(),
            );
        }
        let p = assess(&tx, previous, preferred)?;
        if !p.can_replace || p.preferred != Some(preferred) || p.previous != Some(previous) {
            return Err("Esta proposta não permite substituir a versão atual. Atualize os atributos e confira os avisos.".into());
        }
        let capture = groups::capture_id(&tx, preferred)?;
        let mut before = groups::organization_snapshot(&tx, &[capture])?;
        for id in [previous, preferred] {
            let old = tx
                .query_row(
                    "SELECT value FROM preservation WHERE content_id=?1",
                    [id],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(err)?;
            before.decisions.push((id, old));
        }
        let previous_decision = review::decision(&tx, previous)?;
        tx.execute(
            "INSERT INTO preservation VALUES(?1,'exclude') ON CONFLICT(content_id) DO UPDATE SET value='exclude'",
            [previous],
        )
        .map_err(err)?;
        tx.execute(
            "UPDATE capture_groups SET preferred=?2 WHERE id=?1",
            params![capture, preferred],
        )
        .map_err(err)?;
        let revision = review::record(
            &tx,
            "version_replacement",
            previous,
            Some(preferred),
            Some(&previous_decision),
            Some("Substituição aprovada após comparação; arquivo anterior mantido no disco"),
        )?;
        groups::save_snapshot(&tx, revision, &before)?;
        retirements::approve(&tx, previous, preferred, revision)?;
        tx.commit().map_err(err)?;
        Ok(revision)
    }
}
#[tauri::command]
pub async fn global_version_proposal(
    left: i64,
    right: i64,
    state: tauri::State<'_, Shared>,
) -> Result<Proposal> {
    let w = state.inner().clone();
    blocking(move || w.version_proposal(left, right)).await
}
#[tauri::command]
pub async fn replace_global_version(
    expected_revision: i64,
    previous: i64,
    preferred: i64,
    confirmed: bool,
    state: tauri::State<'_, Shared>,
) -> Result<i64> {
    let w = state.inner().clone();
    blocking(move || w.replace_version(expected_revision, previous, preferred, confirmed)).await
}
