//! OAuth desktop application configuration. Account authorization and transfer
//! are separate capabilities: importing a client never claims a cloud copy.
use super::*;

#[derive(Serialize, Deserialize)]
pub(super) struct Client {
    pub(super) client_id: String,
    pub(super) client_secret: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub app_configured: bool,
    pub account_authorized: bool,
    pub auth_state: String,
    pub last_error: Option<String>,
    pub account: Option<super::drive_auth::AccountInfo>,
}

fn parse_client(bytes: &[u8]) -> Result<Client> {
    if bytes.len() > 64 * 1024 {
        return Err("A credencial excede o tamanho esperado.".into());
    }
    let json: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| {
        "Arquivo de credencial inválido. Use o JSON de um aplicativo para computador."
    })?;
    let installed = json
        .get("installed")
        .ok_or("Use uma credencial OAuth do tipo Aplicativo para computador (desktop).")?;
    let id = installed
        .get("client_id")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let secret = installed
        .get("client_secret")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    if !id.ends_with(".apps.googleusercontent.com")
        || id.len() > 256
        || id.len() < 35
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
        || secret.is_empty()
        || secret.len() > 1024
        || secret.chars().any(char::is_control)
    {
        return Err(
            "A credencial desktop não contém os campos esperados. Baixe o JSON no Google Cloud."
                .into(),
        );
    }
    // Use fixed Google endpoints in the future OAuth transport. The imported
    // JSON cannot select arbitrary token/auth URLs.
    Ok(Client {
        client_id: id.into(),
        client_secret: secret.into(),
    })
}
#[cfg(windows)]
pub(super) fn crypt(bytes: &[u8], protect: bool) -> Result<Vec<u8>> {
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    if bytes.is_empty() || bytes.len() > 64 * 1024 {
        return Err("Configuração protegida inválida.".into());
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    // DPAPI binds this data to the current Windows user, without machine-wide
    // flags or interactive prompts. Its allocated result must be LocalFree'd.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(
                "O Windows não conseguiu proteger ou abrir a credencial deste usuário.".into(),
            );
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData as _);
        Ok(result)
    }
}
#[cfg(not(windows))]
pub(super) fn crypt(_bytes: &[u8], _protect: bool) -> Result<Vec<u8>> {
    Err("A proteção de credenciais desta versão requer Windows.".into())
}

impl Workspace {
    pub(super) fn read_drive_secret<T: serde::de::DeserializeOwned>(
        &self,
        name: &str,
    ) -> Result<Option<T>> {
        let directory = self.root.join("credentials");
        let path = directory.join(name);
        if !path.exists() {
            return Ok(None);
        }
        canonical_root(&directory)?;
        let meta = fs::symlink_metadata(&path).map_err(err)?;
        if is_link(&meta) || !meta.is_file() || meta.len() > 64 * 1024 {
            return Err("A configuração protegida do Drive é inválida.".into());
        }
        let plain = crypt(&fs::read(path).map_err(err)?, false)?;
        serde_json::from_slice(&plain)
            .map(Some)
            .map_err(|_| "A configuração protegida do Drive não pôde ser lida.".into())
    }
    pub(super) fn write_drive_secret<T: Serialize>(&self, name: &str, value: &T) -> Result<()> {
        let directory = self.root.join("credentials");
        if !directory.exists() {
            fs::create_dir(&directory).map_err(err)?;
        }
        canonical_root(&directory)?;
        let protected = crypt(&serde_json::to_vec(value).map_err(err)?, true)?;
        storage::atomic_write(&directory.join(name), &protected)
    }
    pub fn drive_setup(&self) -> Result<Setup> {
        self.open()?;
        let _gate = self.drive_token_gate.lock().map_err(err)?;
        let configured = self
            .read_drive_secret::<Client>("drive-client.dpapi")?
            .is_some();
        let session =
            self.read_drive_secret::<super::drive_auth::Session>("drive-session.dpapi")?;
        let runtime = self.drive_auth.lock().map_err(err)?;
        Ok(Setup {
            app_configured: configured,
            account_authorized: configured
                && session.as_ref().is_some_and(|s| !s.invalidated)
                && !runtime.reauth_required,
            auth_state: if runtime.attempt.is_none() && runtime.state == "idle" && session.is_some()
            {
                if session.as_ref().is_some_and(|s| s.invalidated) {
                    "reauthorize".into()
                } else {
                    "connected".into()
                }
            } else {
                runtime.state.clone()
            },
            last_error: runtime.last_error.clone(),
            account: session.map(|s| s.account.info()),
        })
    }
    pub fn import_drive_client(&self, path: &str) -> Result<Setup> {
        self.open()?;
        let path = Path::new(path);
        let meta = fs::symlink_metadata(path).map_err(err)?;
        if is_link(&meta) || !meta.is_file() || meta.len() > 64 * 1024 {
            return Err("Escolha o arquivo JSON de credencial desktop do Google Cloud.".into());
        }
        let client = parse_client(&fs::read(path).map_err(err)?)?;
        {
            let _gate = self.drive_token_gate.lock().map_err(err)?;
            let runtime = self.drive_auth.lock().map_err(err)?;
            if runtime.attempt.is_some() {
                return Err("Cancele a conexão em andamento antes de alterar a credencial.".into());
            }
            if self
                .read_drive_secret::<super::drive_auth::Session>("drive-session.dpapi")?
                .is_some()
            {
                return Err(
                    "Desconecte a conta antes de substituir a credencial do aplicativo.".into(),
                );
            }
            self.write_drive_secret("drive-client.dpapi", &client)?;
        }
        self.drive_setup()
    }
}
#[tauri::command]
pub async fn global_drive_setup(state: tauri::State<'_, Shared>) -> Result<Setup> {
    let w = state.inner().clone();
    blocking(move || w.drive_setup()).await
}
#[tauri::command]
pub async fn import_global_drive_client(
    path: String,
    state: tauri::State<'_, Shared>,
) -> Result<Setup> {
    let w = state.inner().clone();
    blocking(move || w.import_drive_client(&path)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_credentials_are_validated_without_echoing_input() {
        assert!(parse_client(br#"{"web":{"client_id":"sentinel-secret"}}"#)
            .err()
            .unwrap()
            .contains("computador"));
        let error = parse_client(
            br#"{"installed":{"client_id":"sentinel-secret","client_secret":"another-secret"}}"#,
        )
        .err()
        .unwrap();
        assert!(!error.contains("sentinel-secret") && !error.contains("another-secret"));
        assert!(parse_client(br#"{"installed":{"client_id":"1234567890-application.apps.googleusercontent.com","client_secret":"fixture-only"}}"#).is_ok());
    }
    #[cfg(windows)]
    #[test]
    fn windows_credentials_round_trip_and_ciphertext_contains_no_plaintext() {
        let plaintext = b"fixture-only-local-client-secret";
        let cipher = crypt(plaintext, true).unwrap();
        assert!(!cipher.windows(plaintext.len()).any(|v| v == plaintext));
        assert_eq!(crypt(&cipher, false).unwrap(), plaintext);
        assert!(crypt(b"invalid-protected-data", false).is_err());
    }
}
