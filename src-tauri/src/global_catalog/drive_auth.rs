//! Native desktop OAuth: system browser, PKCE, one loopback lease and DPAPI.
//! No tokens, callback URLs or authorization codes cross the frontend bridge.
use super::drive_setup::{Client, Setup};
use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::blocking::{Client as HttpClient, Response};
use reqwest::{redirect::Policy, Url};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::Instant,
};

pub(super) const SCOPE: &str = "https://www.googleapis.com/auth/drive.file";
pub(super) struct Attempt {
    pub id: String,
    pub cancel: CancellationToken,
}
pub(super) struct Runtime {
    pub attempt: Option<Attempt>,
    pub state: String,
    pub last_error: Option<String>,
    pub reauth_required: bool,
}
impl Default for Runtime {
    fn default() -> Self {
        Self {
            attempt: None,
            state: "idle".into(),
            last_error: None,
            reauth_required: false,
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Account {
    pub id: String,
    pub name: String,
    pub total: Option<u64>,
    pub used: Option<u64>,
    pub checked_at: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInfo {
    pub name: String,
    pub total: Option<u64>,
    pub used: Option<u64>,
    pub available: Option<u64>,
    pub checked_at: String,
}
impl Account {
    pub(super) fn info(&self) -> AccountInfo {
        AccountInfo {
            name: self.name.clone(),
            total: self.total,
            used: self.used,
            available: self.total.zip(self.used).map(|(t, u)| t.saturating_sub(u)),
            checked_at: self.checked_at.clone(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Session {
    pub client_id: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    pub account: Account,
    #[serde(default)]
    pub invalidated: bool,
}
#[derive(Deserialize)]
pub(super) struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
    token_type: String,
    scope: Option<String>,
}
pub(super) struct ApiError {
    pub message: String,
    pub reauth: bool,
}
impl From<ApiError> for String {
    fn from(e: ApiError) -> Self {
        e.message
    }
}
pub(super) struct Http {
    pub client: HttpClient,
    pub api: String,
    pub upload: String,
    token: String,
    about: String,
}
impl Http {
    #[cfg(test)]
    pub(super) fn for_test(base: &str) -> Self {
        Self {
            client: HttpClient::builder()
                .no_proxy()
                .redirect(Policy::none())
                .timeout(Duration::from_secs(3))
                .build()
                .unwrap(),
            api: base.into(),
            upload: format!("{base}/upload"),
            token: format!("{base}/token"),
            about: format!("{base}/about"),
        }
    }
    pub fn new() -> Result<Self> {
        let client = HttpClient::builder()
            .tls_backend_native()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(45))
            .user_agent("Lumina/0.30 desktop")
            .build()
            .map_err(|_| "Não foi possível iniciar a conexão segura com o Google.")?;
        Ok(Self {
            client,
            api: "https://www.googleapis.com/drive/v3".into(),
            upload: "https://www.googleapis.com/upload/drive/v3/files".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            about: "https://www.googleapis.com/drive/v3/about".into(),
        })
    }
    pub fn json<T: serde::de::DeserializeOwned>(
        response: Response,
    ) -> std::result::Result<T, ApiError> {
        let status = response.status().as_u16();
        let mut bytes = Vec::new();
        response
            .take(2 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| ApiError {
                message: "A resposta do Google foi interrompida. Tente novamente.".into(),
                reauth: false,
            })?;
        if bytes.len() > 2 * 1024 * 1024 {
            return Err(ApiError {
                message: "A resposta do Google excedeu o limite esperado.".into(),
                reauth: false,
            });
        }
        if !(200..300).contains(&status) {
            let code = serde_json::from_slice::<serde_json::Value>(&bytes)
                .ok()
                .and_then(|v| v.get("error").and_then(|v| v.as_str()).map(str::to_owned));
            let reauth = status == 401 || code.as_deref() == Some("invalid_grant");
            let message = if reauth {
                "O acesso ao Google expirou ou foi revogado. Conecte a conta novamente."
            } else if status == 429 || status >= 500 {
                "O Google está temporariamente indisponível ou limitou as requisições. Retome mais tarde."
            } else if code.as_deref() == Some("invalid_client") {
                "O Google recusou a credencial do aplicativo. Confira o cliente desktop no Google Cloud."
            } else if status == 403 {
                "O Google recusou a operação. Confira as permissões da conta, a API habilitada e o espaço disponível."
            } else {
                "A operação não foi aceita pelo Google. Confira a configuração e tente novamente."
            };
            return Err(ApiError {
                message: message.into(),
                reauth,
            });
        }
        serde_json::from_slice(&bytes).map_err(|_| ApiError {
            message: "O Google retornou uma resposta em formato inesperado.".into(),
            reauth: false,
        })
    }
    pub fn send(
        request: reqwest::blocking::RequestBuilder,
    ) -> std::result::Result<Response, ApiError> {
        // reqwest errors may contain a capability URL. Never stringify them.
        request.send().map_err(|_| ApiError {
            message: "Não foi possível concluir a conexão com o Google. Confira a internet e tente novamente.".into(),
            reauth: false,
        })
    }
    fn exchange(
        &self,
        client: &Client,
        fields: &[(&str, &str)],
    ) -> std::result::Result<Tokens, ApiError> {
        let mut body = vec![
            ("client_id", client.client_id.as_str()),
            ("client_secret", client.client_secret.as_str()),
        ];
        body.extend_from_slice(fields);
        Self::json(Self::send(
            self.client
                .post(&self.token)
                .timeout(Duration::from_secs(20))
                .form(&body),
        )?)
    }
    pub fn account(&self, token: &str) -> std::result::Result<Account, ApiError> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawUser {
            permission_id: String,
            display_name: Option<String>,
        }
        #[derive(Deserialize)]
        struct RawQuota {
            limit: Option<String>,
            usage: Option<String>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct About {
            user: RawUser,
            storage_quota: Option<RawQuota>,
        }
        let about: About = Self::json(Self::send(
            self.client
                .get(&self.about)
                .query(&[(
                    "fields",
                    "user(permissionId,displayName),storageQuota(limit,usage)",
                )])
                .bearer_auth(token),
        )?)?;
        if about.user.permission_id.is_empty() || about.user.permission_id.len() > 256 {
            return Err(ApiError {
                message: "Não foi possível identificar a conta do Drive.".into(),
                reauth: false,
            });
        }
        let parse = |v: Option<String>| {
            v.map(|s| s.parse::<u64>())
                .transpose()
                .map_err(|_| ApiError {
                    message: "A cota informada pelo Drive é inválida.".into(),
                    reauth: false,
                })
        };
        let (total, used) = if let Some(q) = about.storage_quota {
            (parse(q.limit)?, parse(q.usage)?)
        } else {
            (None, None)
        };
        Ok(Account {
            id: about.user.permission_id,
            name: about
                .user
                .display_name
                .unwrap_or_else(|| "Conta Google".into())
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect(),
            total,
            used,
            checked_at: now(),
        })
    }
}
fn valid_secret(s: &str) -> bool {
    !s.is_empty() && s.len() <= 8192 && !s.chars().any(char::is_control)
}
fn token_session(
    tokens: Tokens,
    client: &Client,
    previous: Option<&Session>,
    account: Account,
) -> Result<Session> {
    if !tokens.token_type.eq_ignore_ascii_case("bearer")
        || !valid_secret(&tokens.access_token)
        || !(1..=86400).contains(&tokens.expires_in)
    {
        return Err("O Google retornou uma autorização inválida.".into());
    }
    if tokens
        .scope
        .as_ref()
        .is_some_and(|s| !s.split_whitespace().any(|s| s == SCOPE))
        || (previous.is_none() && tokens.scope.is_none())
    {
        return Err("O acesso aos arquivos do Lumina no Drive não foi autorizado.".into());
    }
    let refresh_token = tokens
        .refresh_token
        .or_else(|| previous.map(|s| s.refresh_token.clone()))
        .ok_or(
            "O Google não forneceu acesso renovável. Conecte novamente e confirme o consentimento.",
        )?;
    if !valid_secret(&refresh_token) {
        return Err("O Google retornou uma autorização renovável inválida.".into());
    }
    Ok(Session {
        client_id: client.client_id.clone(),
        access_token: tokens.access_token,
        refresh_token,
        expires_at: Utc::now().timestamp() + tokens.expires_in,
        account,
        invalidated: false,
    })
}
fn verifier() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}
fn challenge(value: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(value.as_bytes()))
}
fn authorization_url(client: &Client, redirect: &str, state: &str, verifier: &str) -> Result<Url> {
    let mut url = Url::parse("https://accounts.google.com/o/oauth2/v2/auth")
        .map_err(|_| "Endereço de autorização inválido.")?;
    url.query_pairs_mut().extend_pairs([
        ("client_id", client.client_id.as_str()),
        ("redirect_uri", redirect),
        ("response_type", "code"),
        ("scope", SCOPE),
        ("state", state),
        ("code_challenge", challenge(verifier).as_str()),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent select_account"),
    ]);
    Ok(url)
}
#[cfg(windows)]
fn launch_browser(url: &Url) -> Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    if url.scheme() != "https"
        || url.host_str() != Some("accounts.google.com")
        || url.path() != "/o/oauth2/v2/auth"
    {
        return Err("Endereço de autorização não permitido.".into());
    }
    let operation: Vec<u16> = "open\0".encode_utf16().collect();
    let value: Vec<u16> = url.as_str().encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            value.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if result as isize <= 32 {
        Err("Não foi possível abrir o navegador padrão. Confira a configuração do Windows.".into())
    } else {
        Ok(())
    }
}
#[cfg(not(windows))]
fn launch_browser(_url: &Url) -> Result<()> {
    Err("A autorização desta versão requer Windows.".into())
}

enum Callback {
    Ignore,
    Code(String),
    Denied,
}
fn parse_callback(request: &str, port: u16, state: &str) -> Callback {
    let mut lines = request.split("\r\n");
    let Some(first) = lines.next() else {
        return Callback::Ignore;
    };
    let parts = first.split(' ').collect::<Vec<_>>();
    if parts.len() != 3 || parts[0] != "GET" || !matches!(parts[2], "HTTP/1.1" | "HTTP/1.0") {
        return Callback::Ignore;
    }
    let hosts = lines
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_once(':'))
        .filter(|(k, _)| k.eq_ignore_ascii_case("host"))
        .map(|(_, v)| v.trim())
        .collect::<Vec<_>>();
    if hosts != [format!("127.0.0.1:{port}")] {
        return Callback::Ignore;
    }
    if !parts[1].starts_with("/oauth/callback?") {
        return Callback::Ignore;
    }
    let Ok(url) = Url::parse(&format!("http://127.0.0.1:{port}{}", parts[1])) else {
        return Callback::Ignore;
    };
    let pairs = url.query_pairs().collect::<Vec<_>>();
    let get = |name: &str| {
        let matches = pairs.iter().filter(|(k, _)| k == name).collect::<Vec<_>>();
        if matches.len() == 1 {
            Some(matches[0].1.as_ref())
        } else {
            None
        }
    };
    if get("state") != Some(state) {
        return Callback::Ignore;
    }
    if get("error").is_some() {
        return Callback::Denied;
    }
    match get("code") {
        Some(code) if valid_secret(code) => Callback::Code(code.to_owned()),
        _ => Callback::Ignore,
    }
}
fn read_callback(stream: &mut TcpStream, cancel: &CancellationToken) -> Option<String> {
    // Windows can inherit the listener's nonblocking mode. Apply bounded
    // blocking reads so a fragmented callback neither spins nor gets dropped.
    stream.set_nonblocking(false).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .ok()?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 1024];
    while bytes.len() <= 8192 && Instant::now() < deadline && !cancel.is_cancelled() {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                bytes.extend_from_slice(&chunk[..n]);
                if bytes.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) => {}
            Err(_) => return None,
        }
    }
    if bytes.len() > 8192 || !bytes.ends_with(b"\r\n\r\n") {
        return None;
    }
    String::from_utf8(bytes).ok()
}
fn reply(stream: &mut TcpStream, accepted: bool) {
    let (status, body) = if accepted {
        (
            "200 OK",
            "Autorizacao recebida. Volte ao Lumina para acompanhar a conexao.",
        )
    } else {
        (
            "400 Bad Request",
            "Esta resposta de autorizacao nao pertence a uma conexao ativa do Lumina.",
        )
    };
    let response=format!("HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\nConnection: close\r\n\r\n{body}",body.len());
    let _ = stream.write_all(response.as_bytes());
}
fn wait_callback(
    listener: &TcpListener,
    state: &str,
    cancel: &CancellationToken,
    timeout: Duration,
) -> Result<String> {
    let deadline = Instant::now() + timeout;
    let port = listener
        .local_addr()
        .map_err(|_| "Não foi possível consultar a porta da conexão.")?
        .port();
    loop {
        if cancel.is_cancelled() {
            return Err("A conexão com o Google foi cancelada.".into());
        }
        if Instant::now() >= deadline {
            return Err(
                "O tempo para autorizar a conta terminou. Inicie a conexão novamente.".into(),
            );
        }
        match listener.accept() {
            Ok((mut stream, peer)) => {
                if !peer.ip().is_loopback() {
                    continue;
                }
                let result = read_callback(&mut stream, cancel)
                    .map(|r| parse_callback(&r, port, state))
                    .unwrap_or(Callback::Ignore);
                reply(&mut stream, !matches!(result, Callback::Ignore));
                match result{Callback::Code(code)=>return Ok(code),Callback::Denied=>return Err("A autorização não foi concedida no Google. Conecte novamente quando desejar.".into()),Callback::Ignore=>{}}
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(_) => return Err("Não foi possível receber a autorização do navegador.".into()),
        }
    }
}
pub(super) struct Login {
    id: String,
    listener: TcpListener,
    state: String,
    verifier: String,
    redirect: String,
    client: Client,
    cancel: CancellationToken,
}
impl Workspace {
    pub(super) fn begin_drive_login(&self) -> Result<Login> {
        self.open()?;
        let _gate = self.drive_token_gate.lock().map_err(err)?;
        let mut runtime = self.drive_auth.lock().map_err(err)?;
        if self.stopping.load(Ordering::Acquire) {
            return Err(
                "O Lumina está encerrando. Conecte a conta após abrir o aplicativo novamente."
                    .into(),
            );
        }
        if runtime.attempt.is_some() {
            return Err("Já existe uma conexão aguardando autorização no navegador.".into());
        }
        if self
            .read_drive_secret::<Session>("drive-session.dpapi")?
            .is_some_and(|s| !s.invalidated)
        {
            return Err("Desconecte a conta atual antes de iniciar outra autorização.".into());
        }
        let client = self
            .read_drive_secret::<Client>("drive-client.dpapi")?
            .ok_or("Importe a credencial desktop do aplicativo antes de conectar a conta.")?;
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .map_err(|_| "Não foi possível abrir a porta local para a autorização Google.")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "Não foi possível preparar a autorização Google.")?;
        let redirect = format!(
            "http://127.0.0.1:{}/oauth/callback",
            listener.local_addr().map_err(err)?.port()
        );
        let id = Uuid::new_v4().to_string();
        let cancel = CancellationToken::default();
        runtime.attempt = Some(Attempt {
            id: id.clone(),
            cancel: cancel.clone(),
        });
        runtime.state = "waiting".into();
        runtime.last_error = None;
        Ok(Login {
            id,
            listener,
            state: verifier(),
            verifier: verifier(),
            redirect,
            client,
            cancel,
        })
    }
    pub(super) fn execute_drive_login(&self, login: Login) {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let url = authorization_url(
                &login.client,
                &login.redirect,
                &login.state,
                &login.verifier,
            )?;
            launch_browser(&url)?;
            let code = wait_callback(
                &login.listener,
                &login.state,
                &login.cancel,
                Duration::from_secs(600),
            )?;
            {
                let mut state = self.drive_auth.lock().map_err(err)?;
                if state.attempt.as_ref().is_some_and(|a| a.id == login.id) {
                    state.state = "checking".into();
                }
            }
            let http = Http::new()?;
            let tokens = http
                .exchange(
                    &login.client,
                    &[
                        ("grant_type", "authorization_code"),
                        ("code", &code),
                        ("redirect_uri", &login.redirect),
                        ("code_verifier", &login.verifier),
                    ],
                )
                .map_err(String::from)?;
            let account = http.account(&tokens.access_token).map_err(String::from)?;
            let session = token_session(tokens, &login.client, None, account)?;
            let _gate = self.drive_token_gate.lock().map_err(err)?;
            let mut state = self.drive_auth.lock().map_err(err)?;
            if login.cancel.is_cancelled()
                || !state.attempt.as_ref().is_some_and(|a| a.id == login.id)
            {
                return Err("A conexão com o Google foi cancelada.".into());
            }
            self.write_drive_secret("drive-session.dpapi", &session)?;
            state.reauth_required = false;
            Ok(())
        }))
        .unwrap_or_else(|_| {
            Err("A conexão foi interrompida. Inicie a autorização novamente.".into())
        });
        if let Ok(mut state) = self.drive_auth.lock() {
            if state.attempt.as_ref().is_some_and(|a| a.id == login.id) {
                state.attempt = None;
                match result {
                    Ok(()) => {
                        state.state = "connected".into();
                        state.last_error = None;
                    }
                    Err(error) => {
                        state.state = if login.cancel.is_cancelled() {
                            "cancelled".into()
                        } else {
                            "failed".into()
                        };
                        state.last_error = Some(error);
                    }
                }
            }
        }
    }
    pub fn cancel_drive_login(&self) -> Result<()> {
        let mut runtime = self.drive_auth.lock().map_err(err)?;
        if let Some(a) = &runtime.attempt {
            a.cancel.cancel();
            runtime.state = "cancelling".into();
        }
        Ok(())
    }
    pub(super) fn drive_access(&self, http: &Http) -> Result<Session> {
        self.open()?;
        let _gate = self.drive_token_gate.lock().map_err(err)?;
        let client = self
            .read_drive_secret::<Client>("drive-client.dpapi")?
            .ok_or("Configure o aplicativo e conecte a conta Google.")?;
        let mut session = self
            .read_drive_secret::<Session>("drive-session.dpapi")?
            .ok_or("Conecte a conta Google antes de usar o Drive.")?;
        if session.invalidated || session.client_id != client.client_id {
            return Err("Conecte a conta Google novamente para autorizar o acesso.".into());
        }
        if session.expires_at <= Utc::now().timestamp() + 60 {
            let tokens = http.exchange(
                &client,
                &[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &session.refresh_token),
                ],
            );
            match tokens {
                Ok(tokens) => {
                    session =
                        token_session(tokens, &client, Some(&session), session.account.clone())?;
                    self.write_drive_secret("drive-session.dpapi", &session)?;
                }
                Err(error) => {
                    if error.reauth {
                        session.invalidated = true;
                        self.write_drive_secret("drive-session.dpapi", &session)?;
                        let mut runtime = self.drive_auth.lock().map_err(err)?;
                        runtime.reauth_required = true;
                        runtime.state = "failed".into();
                        runtime.last_error = Some(error.message.clone());
                    }
                    return Err(error.message);
                }
            }
        }
        Ok(session)
    }
    pub fn refresh_drive_account(&self) -> Result<Setup> {
        let http = Http::new()?;
        self.refresh_drive_with(&http)?;
        self.drive_setup()
    }
    pub(super) fn refresh_drive_with(&self, http: &Http) -> Result<()> {
        let session = self.drive_access(http)?;
        let account = http
            .account(&session.access_token)
            .map_err(|e| self.drive_error(&session, e))?;
        if account.id != session.account.id {
            return Err("A conta retornada pelo Drive não corresponde à conta conectada. Conecte novamente.".into());
        }
        let _gate = self.drive_token_gate.lock().map_err(err)?;
        if let Some(mut current) = self.read_drive_secret::<Session>("drive-session.dpapi")? {
            if current.account.id == account.id
                && current.client_id == session.client_id
                && !current.invalidated
            {
                current.account = account;
                self.write_drive_secret("drive-session.dpapi", &current)?;
            }
        }
        Ok(())
    }
    pub(super) fn drive_error(&self, session: &Session, error: ApiError) -> String {
        if error.reauth {
            if let Ok(_gate) = self.drive_token_gate.lock() {
                if let Ok(Some(mut current)) =
                    self.read_drive_secret::<Session>("drive-session.dpapi")
                {
                    if current.access_token == session.access_token
                        && current.account.id == session.account.id
                    {
                        current.invalidated = true;
                        let _ = self.write_drive_secret("drive-session.dpapi", &current);
                        if let Ok(mut runtime) = self.drive_auth.lock() {
                            runtime.reauth_required = true;
                            runtime.state = "failed".into();
                            runtime.last_error = Some(error.message.clone());
                        }
                    }
                }
            }
        }
        error.message
    }
    pub fn disconnect_drive(&self) -> Result<Setup> {
        self.open()?;
        let _gate = self.drive_token_gate.lock().map_err(err)?;
        let mut runtime = self.drive_auth.lock().map_err(err)?;
        if let Some(attempt) = &runtime.attempt {
            attempt.cancel.cancel();
        }
        *runtime = Runtime::default();
        let directory = self.root.join("credentials");
        if directory.exists() {
            canonical_root(&directory)?;
            let path = directory.join("drive-session.dpapi");
            if path.exists() {
                let meta = fs::symlink_metadata(&path).map_err(err)?;
                if is_link(&meta) || !meta.is_file() {
                    return Err("A sessão protegida não é um arquivo válido.".into());
                }
                fs::remove_file(path).map_err(err)?;
            }
        }
        drop(runtime);
        drop(_gate);
        self.drive_setup()
    }
}
#[tauri::command]
pub async fn connect_global_drive(state: tauri::State<'_, Shared>) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || {
        let login = w.begin_drive_login()?;
        tauri::async_runtime::spawn_blocking(move || w.execute_drive_login(login));
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn cancel_global_drive_login(state: tauri::State<'_, Shared>) -> Result<()> {
    let w = state.inner().clone();
    blocking(move || w.cancel_drive_login()).await
}
#[tauri::command]
pub async fn refresh_global_drive_account(state: tauri::State<'_, Shared>) -> Result<Setup> {
    let w = state.inner().clone();
    blocking(move || w.refresh_drive_account()).await
}
#[tauri::command]
pub async fn disconnect_global_drive(state: tauri::State<'_, Shared>) -> Result<Setup> {
    let w = state.inner().clone();
    blocking(move || w.disconnect_drive()).await
}

#[cfg(test)]
#[path = "drive_auth_tests.rs"]
mod tests;
