//! User-selected resource mode is independent of the catalog generation.
use super::*;
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub resource_profile: String,
}
pub(super) fn load(w: &Workspace) -> Result<Settings> {
    let path = w.root.join("work-settings.json");
    let settings = if path.exists() {
        let meta = fs::symlink_metadata(&path).map_err(err)?;
        if is_link(&meta) || meta.len() > 4096 {
            return Err("Configuração de processamento inválida.".into());
        }
        serde_json::from_slice(&fs::read(path).map_err(err)?).map_err(err)?
    } else {
        Settings {
            resource_profile: "balanced".into(),
        }
    };
    validate(&settings)?;
    Ok(settings)
}
fn validate(s: &Settings) -> Result<()> {
    if !["economy", "balanced", "performance"].contains(&s.resource_profile.as_str()) {
        return Err("Escolha um modo de processamento disponível.".into());
    }
    Ok(())
}
impl Workspace {
    pub fn work_settings(&self) -> Result<Settings> {
        load(self)
    }
    pub fn set_work_settings(&self, settings: Settings) -> Result<Settings> {
        validate(&settings)?;
        let mut owner = self.owner.lock().map_err(err)?;
        self.acquire(&mut owner)?;
        storage::atomic_write(
            &self.root.join("work-settings.json"),
            &serde_json::to_vec_pretty(&settings).map_err(err)?,
        )?;
        crate::resource::set_profile(&settings.resource_profile);
        Ok(settings)
    }
}
#[tauri::command]
pub async fn global_work_settings(state: tauri::State<'_, Shared>) -> Result<Settings> {
    let w = state.inner().clone();
    blocking(move || w.work_settings()).await
}
#[tauri::command]
pub async fn set_global_work_settings(
    settings: Settings,
    state: tauri::State<'_, Shared>,
) -> Result<Settings> {
    let w = state.inner().clone();
    blocking(move || w.set_work_settings(settings)).await
}
