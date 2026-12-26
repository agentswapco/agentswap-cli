// Wallet session for quote requests: a signed sign-in that raises the caller's quote rate limit.
// Exports: MetaSession. Signs in only after a rate-limited answer; a failed sign-in is never an
// error, the caller keeps the answer it already has. Deps: signer, credentials, alloy, tokio.
use crate::signer::Signer;
use alloy::primitives::{Address, B256, U256};
use alloy::sol_types::{SolStruct, eip712_domain};
use eyre::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

/// A token this close to its expiry is replaced instead of sent.
const EXPIRY_MARGIN_SECS: u64 = 60;
/// Wait after a failed sign-in, so a long run does not repeat it on every quote.
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(300);

alloy::sol! {
    /// Grants no spending right: the domain names no contract and no chain.
    struct Session {
        address wallet;
        uint256 issuedAt;
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Token {
    token: String,
    address: Address,
    expires_at: u64,
}

#[derive(Default)]
struct State {
    loaded: bool,
    token: Option<Token>,
    failed_at: Option<Instant>,
}

pub(crate) struct MetaSession {
    signer: Arc<dyn Signer>,
    cache: Option<PathBuf>,
    state: Mutex<State>,
}

impl MetaSession {
    /// `cache` keeps the token between runs; without it every process signs in again.
    pub(crate) fn new(signer: Arc<dyn Signer>, cache: Option<PathBuf>) -> Self {
        Self { signer, cache, state: Mutex::new(State::default()) }
    }

    /// A token that is still valid, from memory or the cache file. Never signs.
    pub(super) async fn current(&self) -> Option<String> {
        let mut state = self.state.lock().await;
        self.load(&mut state);
        state.token.as_ref().map(|token| token.token.clone())
    }

    /// Drops `rejected` after the service refused it, unless another request already replaced it.
    pub(super) async fn forget(&self, rejected: &str) {
        let mut state = self.state.lock().await;
        if state.token.as_ref().is_some_and(|token| token.token == rejected) {
            state.token = None;
        }
    }

    /// Signs in at `url`. Concurrent callers wait here and share the first one's token.
    pub(super) async fn sign_in(&self, http: &reqwest::Client, url: &str) -> Option<String> {
        let mut state = self.state.lock().await;
        self.load(&mut state);
        if let Some(token) = &state.token { return Some(token.token.clone()); }
        if state.failed_at.is_some_and(|at| at.elapsed() < RETRY_AFTER_FAILURE) { return None; }
        match self.request(http, url).await {
            Ok(token) => {
                if let Some(path) = &self.cache {
                    // The token also works from memory, so an unwritable home costs one more sign-in.
                    let _ = serde_json::to_vec(&token).map(|bytes| crate::credentials::write_private(path, &bytes));
                }
                state.failed_at = None;
                state.token = Some(token.clone());
                Some(token.token)
            }
            Err(_) => { state.failed_at = Some(Instant::now()); None }
        }
    }

    fn load(&self, state: &mut State) {
        if !state.loaded {
            state.loaded = true;
            state.token = self.cache.as_ref().and_then(|path| std::fs::read(path).ok())
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        }
        state.token.take_if(|token| !self.usable(token));
    }

    fn usable(&self, token: &Token) -> bool {
        // The token becomes a header value and a file: accept only what a token can be made of.
        let text = &token.token;
        let well_formed = text.len() <= 512 && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        well_formed && token.address == self.signer.address() && token.expires_at > unix_now() + EXPIRY_MARGIN_SECS
    }

    async fn request(&self, http: &reqwest::Client, url: &str) -> Result<Token> {
        let (wallet, issued_at) = (self.signer.address(), unix_now());
        let signature = self.signer.sign_typed_hash(digest(wallet, issued_at)).await?;
        let response = http.post(url).timeout(Duration::from_secs(10)).json(&serde_json::json!({
            "address": wallet, "issuedAt": issued_at,
            "signature": format!("0x{}", hex::encode(signature.as_bytes())),
        })).send().await?;
        ensure!(response.status().is_success(), "sign-in returned HTTP {}", response.status());
        let token: Token = response.json().await?;
        ensure!(self.usable(&token), "sign-in returned an unusable token");
        Ok(token)
    }
}

fn digest(wallet: Address, issued_at: u64) -> B256 {
    let domain = eip712_domain! { name: "AgentSwap meta-api", version: "1", };
    Session { wallet, issuedAt: U256::from(issued_at) }.eip712_signing_hash(&domain)
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
#[path = "meta_session_tests.rs"]
mod tests;
