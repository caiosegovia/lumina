use super::*;
use std::sync::{Arc, Mutex as TestMutex};
fn client() -> Client {
    Client {
        client_id: "123456789-application.apps.googleusercontent.com".into(),
        client_secret: "fixture-client-secret".into(),
    }
}
fn account() -> Account {
    Account {
        id: "fixture-account".into(),
        name: "Conta de teste".into(),
        total: Some(400),
        used: Some(185),
        checked_at: now(),
    }
}
fn tokens() -> Tokens {
    Tokens {
        access_token: "fixture-access".into(),
        refresh_token: Some("fixture-refresh".into()),
        expires_in: 3600,
        token_type: "Bearer".into(),
        scope: Some(SCOPE.into()),
    }
}

#[test]
fn pkce_matches_rfc_vector_and_browser_url_requests_only_managed_files() {
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    let v = verifier();
    assert_eq!(v.len(), 64);
    assert_ne!(v, verifier());
    let url = authorization_url(
        &client(),
        "http://127.0.0.1:1234/oauth/callback",
        "fixture-state",
        &v,
    )
    .unwrap();
    let pairs = url
        .query_pairs()
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(url.host_str(), Some("accounts.google.com"));
    assert_eq!(pairs["scope"], SCOPE);
    assert_eq!(pairs["code_challenge_method"], "S256");
    assert_eq!(pairs["state"], "fixture-state");
    assert!(!url.as_str().contains("fixture-client-secret") && !url.as_str().contains(&v));
}
#[test]
fn callback_requires_host_path_state_and_unique_parameters() {
    let make = |query: &str| {
        format!("GET /oauth/callback?{query} HTTP/1.1\r\nHost: 127.0.0.1:1234\r\n\r\n")
    };
    assert!(
        matches!(parse_callback(&make("state=nonce&code=accepted"),1234,"nonce"),Callback::Code(c)if c=="accepted")
    );
    for query in [
        "state=wrong&code=secret",
        "state=nonce&state=nonce&code=secret",
        "state=nonce&code=one&code=two",
        "code=secret",
        "state=nonce&code=%0Ainjected",
    ] {
        assert!(matches!(
            parse_callback(&make(query), 1234, "nonce"),
            Callback::Ignore
        ));
    }
    assert!(matches!(
        parse_callback(&make("state=nonce&error=access_denied"), 1234, "nonce"),
        Callback::Denied
    ));
    assert!(matches!(
        parse_callback(
            &make("state=nonce&code=accepted")
                .replace("Host: 127.0.0.1:1234", "Host: attacker.example"),
            1234,
            "nonce"
        ),
        Callback::Ignore
    ));
    assert!(matches!(
        parse_callback(
            &make("state=nonce&code=accepted").replace("/oauth/callback", "/favicon.ico"),
            1234,
            "nonce"
        ),
        Callback::Ignore
    ));
}
#[test]
fn loopback_ignores_unrelated_requests_accepts_oauth_and_expires_or_cancels() {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let worker = std::thread::spawn(move || {
        wait_callback(
            &listener,
            "nonce",
            &CancellationToken::default(),
            Duration::from_secs(3),
        )
    });
    for query in [
        "state=wrong&code=do-not-reflect",
        "state=nonce&code=accepted",
    ] {
        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        write!(stream, "GET /oauth/callback?{query} HTTP/1.1\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(30));
        write!(stream, "Host: {addr}\r\n\r\n").unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(
            !response.contains("nonce")
                && !response.contains("do-not-reflect")
                && !response.contains("code=accepted")
        );
        assert!(response.contains("Cache-Control: no-store"));
    }
    assert_eq!(worker.join().unwrap().unwrap(), "accepted");
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let token = CancellationToken::default();
    token.cancel();
    assert!(
        wait_callback(&listener, "nonce", &token, Duration::from_secs(1))
            .unwrap_err()
            .contains("cancelada")
    );
    assert!(wait_callback(
        &listener,
        "nonce",
        &CancellationToken::default(),
        Duration::ZERO
    )
    .unwrap_err()
    .contains("tempo"));
}
#[test]
fn grants_must_include_drive_permission_and_refresh_is_retained_when_not_rotated() {
    let session = token_session(tokens(), &client(), None, account()).unwrap();
    let mut refresh = tokens();
    refresh.refresh_token = None;
    refresh.scope = None;
    assert_eq!(
        token_session(refresh, &client(), Some(&session), account())
            .unwrap()
            .refresh_token,
        "fixture-refresh"
    );
    let mut missing = tokens();
    missing.scope = Some("openid email".into());
    assert!(token_session(missing, &client(), None, account()).is_err());
    let mut missing = tokens();
    missing.refresh_token = None;
    assert!(token_session(missing, &client(), None, account()).is_err());
    let mut missing = tokens();
    missing.expires_in = -1;
    assert!(token_session(missing, &client(), None, account()).is_err());
}

// Small local HTTP server exercises real reqwest request/response behavior. It
// cannot be selected by the frontend or production configuration.
pub(super) fn mock_http(
    responses: Vec<(u16, String)>,
) -> (
    Http,
    Arc<TestMutex<Vec<String>>>,
    std::thread::JoinHandle<()>,
) {
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = Arc::new(TestMutex::new(Vec::new()));
    let out = requests.clone();
    let worker = std::thread::spawn(move || {
        for (status, body) in responses {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut buf = [0u8; 2048];
            let mut needed = usize::MAX;
            loop {
                let n = stream.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                bytes.extend_from_slice(&buf[..n]);
                if let Some(i) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&bytes[..i]);
                    let len = head
                        .lines()
                        .find_map(|s| {
                            s.split_once(':')
                                .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                                .map(|(_, v)| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    needed = i + 4 + len;
                }
                if bytes.len() >= needed {
                    break;
                }
            }
            out.lock().unwrap().push(String::from_utf8(bytes).unwrap());
            write!(stream,"HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        }
    });
    let base = format!("http://{addr}");
    let http = Http {
        client: HttpClient::builder()
            .no_proxy()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap(),
        api: base.clone(),
        upload: format!("{base}/upload"),
        token: format!("{base}/token"),
        about: format!("{base}/about"),
    };
    (http, requests, worker)
}
#[test]
fn oauth_transport_sends_form_and_bearer_and_redacts_error_bodies() {
    let (http,requests,worker)=mock_http(vec![(200,serde_json::json!({"access_token":"fixture-access","refresh_token":"fixture-refresh","expires_in":3600,"token_type":"Bearer","scope":SCOPE}).to_string()),(200,serde_json::json!({"user":{"permissionId":"fixture-account","displayName":"Teste"},"storageQuota":{"limit":"400","usage":"185"}}).to_string()),(400,r#"{"error":"invalid_grant","error_description":"private-token-sentinel"}"#.into())]);
    let tokens = http
        .exchange(
            &client(),
            &[
                ("grant_type", "authorization_code"),
                ("code", "fixture-code"),
                ("code_verifier", "fixture-verifier"),
            ],
        )
        .unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!(
        http.account(&tokens.access_token)
            .unwrap_or_else(|e| panic!("{}", e.message))
            .info()
            .available,
        Some(215)
    );
    let error = http
        .exchange(&client(), &[("grant_type", "refresh_token")])
        .err()
        .unwrap();
    assert!(error.reauth);
    assert!(!error.message.contains("private-token-sentinel"));
    worker.join().unwrap();
    let requests = requests.lock().unwrap();
    assert!(
        requests[0].contains("grant_type=authorization_code")
            && requests[0].contains("code_verifier=fixture-verifier")
    );
    assert!(requests[1]
        .to_lowercase()
        .contains("authorization: bearer fixture-access"));
    assert!(!requests[1].contains("access_token="));
}
