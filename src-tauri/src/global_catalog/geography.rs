//! Spatial navigation over the preferred, preserved primary version of each
//! capture. No source-only contents and no remote map/geocoding requests.
use super::*;
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bounds {
    pub south: f64,
    pub north: f64,
    pub west: f64,
    pub east: f64,
}
impl Default for Bounds {
    fn default() -> Self {
        Self {
            south: -90.,
            north: 90.,
            west: -180.,
            east: 180.,
        }
    }
}
impl Bounds {
    pub(super) fn validate(&self) -> Result<()> {
        if ![self.south, self.north, self.west, self.east]
            .iter()
            .all(|v| v.is_finite())
            || self.south < -90.
            || self.north > 90.
            || self.west < -180.
            || self.east > 180.
            || self.south >= self.north
            || self.west >= self.east
        {
            return Err("Área geográfica inválida.".into());
        }
        Ok(())
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cluster {
    pub latitude: f64,
    pub longitude: f64,
    pub captures: i64,
    pub label: String,
    pub bounds: Bounds,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub month: String,
    pub captures: i64,
    pub places: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub located: i64,
    pub unlocated: i64,
    pub clusters: Vec<Cluster>,
    pub periods: Vec<Period>,
}
// The same preferred-version rule as library_item; GPS in a discarded version
// never makes a capture appear in the map. Merge compatible metadata first.
impl Workspace {
    pub fn library_geography(&self, source: Option<&str>, bounds: Bounds) -> Result<Overview> {
        bounds.validate()?;
        let mut conn = self.open()?;
        let tx = conn.transaction().map_err(err)?;
        let preferred = format!("WITH preferred AS({}), located AS(SELECT g.id,s.* FROM preferred g JOIN content_search s ON s.content_id=g.content_id WHERE (?1 IS NULL OR EXISTS(SELECT 1 FROM capture_members scoped JOIN archive_files a ON a.content_id=scoped.content_id JOIN preservation p ON p.content_id=scoped.content_id AND p.value='preserve' JOIN source_files f ON f.content_id=scoped.content_id WHERE scoped.capture_id=g.id AND f.source_id=?1))) ", library_view::PREFERRED_CONTENTS);
        let valid = "latitude BETWEEN -90 AND 90 AND longitude BETWEEN -180 AND 180";
        let (located,unlocated)=tx.query_row(&format!("{preferred} SELECT COALESCE(SUM({valid}),0),COALESCE(SUM(CASE WHEN {valid} THEN 0 ELSE 1 END),0) FROM located"),[source],|r|Ok((r.get(0)?,r.get(1)?))).map_err(err)?;
        let lat_step = ((bounds.north - bounds.south) / 12.).max(0.0001);
        let lon_step = ((bounds.east - bounds.west) / 24.).max(0.0001);
        let clusters = {
            let mut stmt=tx.prepare(&format!("{preferred} SELECT AVG(latitude),AVG(longitude),COUNT(*),CASE WHEN COUNT(DISTINCT NULLIF(city,''))=1 THEN MAX(city) ELSE 'Região com GPS' END,MIN(latitude),MAX(latitude),MIN(longitude),MAX(longitude) FROM located WHERE {valid} AND latitude BETWEEN ?2 AND ?3 AND longitude BETWEEN ?4 AND ?5 GROUP BY CAST((latitude-?2)/?6 AS INTEGER),CAST((longitude-?4)/?7 AS INTEGER) ORDER BY COUNT(*) DESC,AVG(latitude),AVG(longitude) LIMIT 400")).map_err(err)?;
            let rows = stmt
                .query_map(
                    params![
                        source,
                        bounds.south,
                        bounds.north,
                        bounds.west,
                        bounds.east,
                        lat_step,
                        lon_step
                    ],
                    |r| {
                        let south: f64 = r.get(4)?;
                        let north: f64 = r.get(5)?;
                        let west: f64 = r.get(6)?;
                        let east: f64 = r.get(7)?;
                        Ok(Cluster {
                            latitude: r.get(0)?,
                            longitude: r.get(1)?,
                            captures: r.get(2)?,
                            label: r.get(3)?,
                            bounds: Bounds {
                                south: (south - 0.00001).max(-90.),
                                north: (north + 0.00001).min(90.),
                                west: (west - 0.00001).max(-180.),
                                east: (east + 0.00001).min(180.),
                            },
                        })
                    },
                )
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let periods = {
            let mut stmt=tx.prepare(&format!("{preferred} SELECT substr(captured,1,7),COUNT(*),CASE WHEN COUNT(DISTINCT NULLIF(city,''))=1 THEN MAX(city) ELSE NULL END FROM located WHERE captured IS NOT NULL AND {valid} AND latitude BETWEEN ?2 AND ?3 AND longitude BETWEEN ?4 AND ?5 GROUP BY 1 ORDER BY 1 DESC LIMIT 120")).map_err(err)?;
            let rows = stmt
                .query_map(
                    params![source, bounds.south, bounds.north, bounds.west, bounds.east],
                    |r| {
                        Ok(Period {
                            month: r.get(0)?,
                            captures: r.get(1)?,
                            places: r.get(2)?,
                        })
                    },
                )
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        Ok(Overview {
            located,
            unlocated,
            clusters,
            periods,
        })
    }
}
#[tauri::command]
pub async fn global_library_geography(
    source_id: Option<String>,
    bounds: Bounds,
    state: tauri::State<'_, Shared>,
) -> Result<Overview> {
    let w = state.inner().clone();
    blocking(move || w.library_geography(source_id.as_deref(), bounds)).await
}
