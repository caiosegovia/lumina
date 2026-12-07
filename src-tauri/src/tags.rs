use crate::models::BatchResult;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;
use uuid::Uuid;

pub fn apply(
    conn: &mut Connection,
    names: Vec<String>,
    ids: Vec<String>,
) -> Result<BatchResult, String> {
    if names.is_empty() || names.len() > 50 {
        return Err("Selecione entre 1 e 50 tags por ação".into());
    }
    let names = names
        .into_iter()
        .map(|name| {
            let name = name.trim().to_lowercase();
            if name.is_empty() || name.chars().count() > 60 {
                Err("Tag inválida: use de 1 a 60 caracteres".to_string())
            } else {
                Ok(name)
            }
        })
        .collect::<Result<HashSet<_>, _>>()?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut changes = Vec::new();
    let mut affected = HashSet::new();
    for name in names {
        let hierarchy = name
            .split(['>', '/'])
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        let parent_id = if hierarchy.len() > 1 {
            let parent_name = hierarchy[..hierarchy.len() - 1].join(" > ");
            tx.execute(
                "INSERT OR IGNORE INTO tags(id,name)VALUES(?1,?2)",
                params![Uuid::new_v4().to_string(), parent_name],
            )
            .map_err(|e| e.to_string())?;
            tx.query_row("SELECT id FROM tags WHERE name=?1", [parent_name], |row| {
                row.get::<_, String>(0)
            })
            .optional()
            .map_err(|e| e.to_string())?
        } else {
            None
        };
        tx.execute(
            "INSERT OR IGNORE INTO tags(id,name,parent_id)VALUES(?1,?2,?3)",
            params![Uuid::new_v4().to_string(), name, parent_id],
        )
        .map_err(|e| e.to_string())?;
        let tag_id: String = tx
            .query_row("SELECT id FROM tags WHERE name=?1", [&name], |row| {
                row.get(0)
            })
            .map_err(|e| e.to_string())?;
        let mut inserted = Vec::new();
        for asset in &ids {
            let changed=tx.execute("INSERT OR IGNORE INTO asset_tags(asset_id,tag_id)SELECT id,?2 FROM assets WHERE id=?1",params![asset,tag_id]).map_err(|e|e.to_string())?;
            if changed > 0 {
                inserted.push(asset.clone());
                affected.insert(asset.clone());
            }
        }
        if !inserted.is_empty() {
            changes.push(serde_json::json!({"tagId":tag_id,"assetIds":inserted}));
        }
    }
    if !changes.is_empty() {
        let payload = serde_json::json!({"tags":changes}).to_string();
        tx.execute("INSERT INTO catalog_actions(id,kind,payload,undo_payload,state,created_at)VALUES(?1,'tags_batch',?2,?2,'applied',?3)",params![Uuid::new_v4().to_string(),payload,Utc::now().to_rfc3339()]).map_err(|e|e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(BatchResult {
        affected: affected.len() as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_tags_are_one_atomic_undo_and_preserve_existing_associations() {
        let root = std::env::temp_dir().join(Uuid::new_v4().to_string());
        let cfg = crate::models::LibraryConfig {
            id: "l".into(),
            name: "test".into(),
            master_path: root.to_string_lossy().into(),
            backup_path: "backup".into(),
            created_at: Utc::now().to_rfc3339(),
        };
        let mut conn = crate::catalog::open(&root.join(".lumina/catalog.sqlite")).unwrap();
        conn.execute("INSERT INTO assets(id,hash,filename,media_type,extension,captured_at,date_source,bytes,master_path,created_at)VALUES('a','hash','a.jpg','photo','jpg','2020-01-01','file',1,'a','2020-01-01')",[]).unwrap();
        apply(&mut conn, vec!["Existente".into()], vec!["a".into()]).unwrap();
        let result = apply(
            &mut conn,
            vec!["existente".into(), "Família".into(), "Viagem".into()],
            vec!["a".into()],
        )
        .unwrap();
        assert_eq!(result.affected, 1);
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM asset_tags", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            3
        );
        crate::review::undo_last(&cfg).unwrap();
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM asset_tags", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert!(apply(&mut conn, vec!["nova".into(), "".into()], vec!["a".into()]).is_err());
        assert_eq!(
            conn.query_row("SELECT COUNT(*) FROM tags WHERE name='nova'", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        drop(conn);
        std::fs::remove_dir_all(root).unwrap();
    }
}
