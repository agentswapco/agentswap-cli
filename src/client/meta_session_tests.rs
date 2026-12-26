// Sign-in on a rate-limited quote: when it signs, what it sends where, and that a failure changes
// nothing for the caller. Uses loopback servers and a throwaway key; the cache is a temporary file.
use super::*;
use crate::client::{Client, meta_tests, test_server::{Request, Server}};
use crate::signer::local::LocalKey;
use alloy::primitives::Signature;
use serde_json::{Value, json};

type Reply = (u16, String, String);
const INVALID: &str = "X-Wallet-Session: invalid\r\n";

fn signer() -> Arc<dyn Signer> {
    Arc::new(LocalKey::from_private_key(&"11".repeat(32)).unwrap())
}

fn cache(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agentswap_session_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("quote-session.json")
}

fn client(legacy: &str, meta: &str, cache: &std::path::Path) -> Client {
    let mut client = meta_tests::client(legacy, meta);
    client.meta_session = Some(Arc::new(MetaSession::new(signer(), Some(cache.into()))));
    client
}

fn quote(chain: u64) -> Value {
    json!({"chain_id":chain,"token_in":Address::repeat_byte(1),"token_out":Address::repeat_byte(3),
        "amount_in":"1000000","taker":Address::repeat_byte(2)})
}

fn token(name: &str, lifetime: u64) -> String {
    json!({"token":name,"address":signer().address(),"expiresAt":unix_now() + lifetime,"limitPerMin":60}).to_string()
}

fn limited() -> Reply { (429, "Retry-After: 30\r\n".into(), r#"{"error":"rate limit exceeded"}"#.into()) }
fn priced() -> Reply { (200, String::new(), meta_tests::best().to_string()) }

/// Quotes are limited unless they carry `accepted`; signing in answers `session`.
fn meta(accepted: &'static str, session: Reply) -> Server {
    Server::start_with(move |request: &Request, _| {
        if request.target == "/auth/wallet-session" { return session.clone(); }
        match request.bearer.as_deref() {
            Some(token) if token == accepted => priced(),
            Some(_) => { let (status, headers, body) = limited(); (status, headers + INVALID, body) }
            None => limited(),
        }
    })
}

fn targets(server: &Server) -> Vec<String> {
    server.requests.lock().unwrap().iter().map(|request| request.target.clone()).collect()
}

#[tokio::test]
async fn a_limited_quote_signs_in_once_and_the_next_run_reuses_the_token() {
    let path = cache("reuse");
    let server = meta("v1.good", (200, String::new(), token("v1.good", 3600)));
    let first = client("http://127.0.0.1:1", &server.url, &path);
    first.quote(&quote(56)).await.unwrap();
    first.quote(&quote(56)).await.unwrap();
    assert_eq!(targets(&server), ["/quote", "/auth/wallet-session", "/quote", "/quote"]);
    client("http://127.0.0.1:1", &server.url, &path).quote(&quote(56)).await.unwrap();
    assert_eq!(targets(&server).len(), 5, "a new process sends the cached token at once");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let seen = server.requests.lock().unwrap();
    let sent: Value = serde_json::from_str(&seen[1].body).unwrap();
    let signature = hex::decode(sent["signature"].as_str().unwrap().trim_start_matches("0x")).unwrap();
    let recovered = Signature::try_from(signature.as_slice()).unwrap()
        .recover_address_from_prehash(&digest(signer().address(), sent["issuedAt"].as_u64().unwrap())).unwrap();
    assert_eq!(json!(recovered), sent["address"]);
    assert!(seen.iter().all(|request| !request.keyed), "the API key never reaches this service");
    assert_eq!(seen[0].user_agent, concat!("agentswap-cli/", env!("CARGO_PKG_VERSION")));
}

#[tokio::test]
async fn a_quote_within_the_limit_never_signs_in() {
    let server = Server::start(vec![priced()]);
    client("http://127.0.0.1:1", &server.url, &cache("unlimited")).quote(&quote(56)).await.unwrap();
    assert_eq!(targets(&server), ["/quote"]);
}

#[tokio::test]
async fn a_refused_token_is_replaced_once() {
    let path = cache("refused");
    crate::credentials::write_private(&path, token("v1.old", 3600).as_bytes()).unwrap();
    let server = meta("v1.new", (200, String::new(), token("v1.new", 3600)));
    client("http://127.0.0.1:1", &server.url, &path).quote(&quote(56)).await.unwrap();
    assert_eq!(targets(&server), ["/quote", "/auth/wallet-session", "/quote"]);
}

#[tokio::test]
async fn an_unusable_cached_token_is_not_sent() {
    let foreign = token("v1.other", 3600).replace(&json!(signer().address()).to_string(), &json!(Address::repeat_byte(5)).to_string());
    for cached in [token("v1.old", 30), foreign, token("v1.a\nb", 3600), "not json".into()] {
        let path = cache("stale");
        crate::credentials::write_private(&path, cached.as_bytes()).unwrap();
        let server = Server::start(vec![priced()]);
        client("http://127.0.0.1:1", &server.url, &path).quote(&quote(56)).await.unwrap();
        assert!(server.requests.lock().unwrap()[0].bearer.is_none(), "{cached}");
    }
}

#[tokio::test]
async fn a_failed_sign_in_returns_the_rate_limit_and_is_not_repeated() {
    let bad_token = json!({"token":"v1.a\r\nx: y","address":signer().address(),"expiresAt":unix_now() + 3600}).to_string();
    for session in [(404, String::new(), "{}".into()), (200, String::new(), "{}".into()), (200, String::new(), token("v1.x", 5)), (200, String::new(), bad_token)] {
        let server = meta("v1.good", session);
        let client = client("http://127.0.0.1:1", &server.url, &cache("failed"));
        for _ in 0..2 {
            let error = client.quote(&quote(56)).await.unwrap_err().to_string();
            assert!(error.starts_with("HTTP 429 Too Many Requests"), "{error}");
        }
        assert_eq!(targets(&server), ["/quote", "/auth/wallet-session", "/quote"]);
    }
}

#[tokio::test]
async fn a_signed_in_client_that_is_still_limited_does_not_sign_again() {
    let path = cache("spent");
    crate::credentials::write_private(&path, token("v1.good", 3600).as_bytes()).unwrap();
    let server = Server::start(vec![limited()]);
    assert!(client("http://127.0.0.1:1", &server.url, &path).quote(&quote(56)).await.is_err());
    assert_eq!(targets(&server), ["/quote"]);
}

#[tokio::test]
async fn concurrent_limited_quotes_share_one_sign_in() {
    let server = meta("v1.good", (200, String::new(), token("v1.good", 3600)));
    let client = client("http://127.0.0.1:1", &server.url, &cache("concurrent"));
    let body = quote(56);
    let (a, b, c) = tokio::join!(client.quote(&body), client.quote(&body), client.quote(&body));
    assert!(a.is_ok() && b.is_ok() && c.is_ok());
    assert_eq!(targets(&server).iter().filter(|target| *target == "/auth/wallet-session").count(), 1);
}

#[tokio::test]
async fn the_token_goes_only_to_the_quote_service_that_issued_it() {
    let path = cache("scope");
    crate::credentials::write_private(&path, token("v1.good", 3600).as_bytes()).unwrap();
    let other = Server::start(vec![(200, String::new(), json!({"output":"42"}).to_string())]);
    let client = client(&other.url, "http://127.0.0.1:1", &path);
    client.quote(&quote(8453)).await.unwrap();
    client.health().await.unwrap();
    assert!(other.requests.lock().unwrap().iter().all(|request| request.bearer.is_none()));
}

#[tokio::test]
async fn a_client_that_must_not_sign_stays_rate_limited() {
    let server = meta("v1.good", (200, String::new(), token("v1.good", 3600)));
    let client = client("http://127.0.0.1:1", &server.url, &cache("preview")).without_signing();
    assert!(client.quote(&quote(56)).await.is_err());
    assert_eq!(targets(&server), ["/quote"]);
}
