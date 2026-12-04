//! Checks that a webhook really comes from fal before it is trusted.
//!
//! fal signs every webhook with Ed25519 (https://fal.ai/docs/model-endpoints/webhooks).
//! The signed message is the `X-Fal-Webhook-Request-Id`, `X-Fal-Webhook-User-Id`
//! and `X-Fal-Webhook-Timestamp` headers and the hex SHA-256 of the raw body,
//! joined by newlines; `X-Fal-Webhook-Signature` holds the hex signature. The
//! public keys come from fal's JWKS endpoint.

use axum::http::HeaderMap;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::sync::RwLock;

/// fal's public webhook keys.
pub const FAL_JWKS_URL: &str = "https://rest.fal.ai/.well-known/jwks.json";
/// How far the webhook timestamp may be from our clock (fal's recommendation).
const MAX_CLOCK_SKEW_SECONDS: u64 = 300;
/// fal asks to cache the keys for at most this long.
const KEYS_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
/// When a signature matches none of the cached keys, the keys may have been
/// rotated. They are fetched again, but not more often than this, so forged
/// webhooks cannot make us hammer fal.
const REFETCH_AFTER_MISMATCH: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Error)]
pub enum WebhookAuthError {
    #[error("missing or unreadable header {0}")]
    MissingHeader(&'static str),
    #[error("malformed timestamp or signature")]
    Malformed,
    #[error("timestamp is more than {MAX_CLOCK_SKEW_SECONDS} seconds away from now")]
    Stale,
    #[error("signature does not match any of fal's keys")]
    BadSignature,
    #[error("could not load fal's public keys: {0}")]
    Keys(String),
}

#[derive(Clone)]
pub struct FalWebhookVerifier {
    http: reqwest::Client,
    jwks_url: String,
    keys: Arc<RwLock<Option<CachedKeys>>>,
}

struct CachedKeys {
    keys: Vec<Vec<u8>>,
    fetched: Instant,
}

impl std::fmt::Debug for FalWebhookVerifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FalWebhookVerifier")
            .field("jwks_url", &self.jwks_url)
            .finish_non_exhaustive()
    }
}

impl FalWebhookVerifier {
    pub fn new(http: reqwest::Client, jwks_url: String) -> Self {
        Self {
            http,
            jwks_url,
            keys: Arc::new(RwLock::new(None)),
        }
    }

    /// Accepts the webhook only if fal signed exactly these headers and body.
    pub async fn verify(&self, headers: &HeaderMap, body: &[u8]) -> Result<(), WebhookAuthError> {
        self.verify_at(headers, body, unix_now()).await
    }

    async fn verify_at(
        &self,
        headers: &HeaderMap,
        body: &[u8],
        now: u64,
    ) -> Result<(), WebhookAuthError> {
        let header = |name: &'static str| {
            headers
                .get(name)
                .and_then(|value| value.to_str().ok())
                .ok_or(WebhookAuthError::MissingHeader(name))
        };
        let request_id = header("x-fal-webhook-request-id")?;
        let user_id = header("x-fal-webhook-user-id")?;
        let timestamp = header("x-fal-webhook-timestamp")?;
        let signature = hex::decode(header("x-fal-webhook-signature")?)
            .map_err(|_| WebhookAuthError::Malformed)?;
        let sent_at: u64 = timestamp.parse().map_err(|_| WebhookAuthError::Malformed)?;
        if now.abs_diff(sent_at) > MAX_CLOCK_SKEW_SECONDS {
            return Err(WebhookAuthError::Stale);
        }

        let message = format!(
            "{request_id}\n{user_id}\n{timestamp}\n{}",
            hex::encode(Sha256::digest(body))
        );
        if signed_by_any(&self.keys(false).await?, &message, &signature) {
            return Ok(());
        }
        if signed_by_any(&self.keys(true).await?, &message, &signature) {
            return Ok(());
        }
        Err(WebhookAuthError::BadSignature)
    }

    /// The cached keys; fetched when there are none, when they are older than
    /// a day, or (with `after_mismatch`) when they have not been fetched for a
    /// few minutes. A failed fetch keeps using the old keys if there are any.
    async fn keys(&self, after_mismatch: bool) -> Result<Vec<Vec<u8>>, WebhookAuthError> {
        let refresh_after = if after_mismatch {
            REFETCH_AFTER_MISMATCH
        } else {
            KEYS_MAX_AGE
        };
        if let Some(cached) = self.keys.read().await.as_ref() {
            if cached.fetched.elapsed() < refresh_after {
                return Ok(cached.keys.clone());
            }
        }
        let mut cache = self.keys.write().await;
        if let Some(cached) = cache.as_ref() {
            if cached.fetched.elapsed() < refresh_after {
                return Ok(cached.keys.clone());
            }
        }
        match self.fetch_keys().await {
            Ok(keys) => {
                *cache = Some(CachedKeys {
                    keys: keys.clone(),
                    fetched: Instant::now(),
                });
                Ok(keys)
            }
            Err(err) => match cache.as_ref() {
                Some(stale) => {
                    tracing::warn!(error = %err, "using cached fal webhook keys; refresh failed");
                    Ok(stale.keys.clone())
                }
                None => Err(err),
            },
        }
    }

    async fn fetch_keys(&self) -> Result<Vec<Vec<u8>>, WebhookAuthError> {
        let jwks: Jwks = self
            .http
            .get(&self.jwks_url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|err| WebhookAuthError::Keys(err.to_string()))?
            .json()
            .await
            .map_err(|err| WebhookAuthError::Keys(err.to_string()))?;
        let keys = jwks.public_keys();
        if keys.is_empty() {
            return Err(WebhookAuthError::Keys("no Ed25519 keys in the JWKS".into()));
        }
        Ok(keys)
    }
}

#[derive(Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Deserialize)]
struct Jwk {
    x: Option<String>,
}

impl Jwks {
    /// The 32-byte Ed25519 public keys (each `x`, base64url with or without padding).
    fn public_keys(&self) -> Vec<Vec<u8>> {
        self.keys
            .iter()
            .filter_map(|key| key.x.as_deref())
            .filter_map(|x| {
                URL_SAFE_NO_PAD
                    .decode(x)
                    .or_else(|_| URL_SAFE.decode(x))
                    .ok()
            })
            .filter(|key| key.len() == 32)
            .collect()
    }
}

fn signed_by_any(keys: &[Vec<u8>], message: &str, signature: &[u8]) -> bool {
    keys.iter().any(|key| {
        UnparsedPublicKey::new(&ED25519, key)
            .verify(message.as_bytes(), signature)
            .is_ok()
    })
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    struct Signer(Ed25519KeyPair);

    impl Signer {
        fn new() -> Self {
            let pkcs8 = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
            Self(Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap())
        }
        fn public_key(&self) -> Vec<u8> {
            self.0.public_key().as_ref().to_vec()
        }
        /// fal's headers for `body`, signed at `timestamp`.
        fn headers(&self, body: &[u8], timestamp: u64) -> HeaderMap {
            let message = format!(
                "req-1\nuser-1\n{timestamp}\n{}",
                hex::encode(Sha256::digest(body))
            );
            let signature = hex::encode(self.0.sign(message.as_bytes()));
            let mut headers = HeaderMap::new();
            headers.insert("x-fal-webhook-request-id", "req-1".parse().unwrap());
            headers.insert("x-fal-webhook-user-id", "user-1".parse().unwrap());
            headers.insert(
                "x-fal-webhook-timestamp",
                timestamp.to_string().parse().unwrap(),
            );
            headers.insert("x-fal-webhook-signature", signature.parse().unwrap());
            headers
        }
    }

    fn verifier_with(keys: Vec<Vec<u8>>) -> FalWebhookVerifier {
        let verifier = FalWebhookVerifier::new(reqwest::Client::new(), "http://unused".into());
        *verifier.keys.try_write().unwrap() = Some(CachedKeys {
            keys,
            fetched: Instant::now(),
        });
        verifier
    }

    const NOW: u64 = 1_800_000_000;
    const BODY: &[u8] = br#"{"request_id":"req-1","status":"OK"}"#;

    #[tokio::test]
    async fn accepts_a_webhook_signed_by_fal() {
        let fal = Signer::new();
        let verifier = verifier_with(vec![fal.public_key()]);
        let headers = fal.headers(BODY, NOW);
        assert!(verifier.verify_at(&headers, BODY, NOW + 10).await.is_ok());
    }

    #[tokio::test]
    async fn rejects_a_changed_body_another_key_or_an_old_timestamp() {
        let fal = Signer::new();
        let verifier = verifier_with(vec![fal.public_key()]);

        let headers = fal.headers(BODY, NOW);
        let changed = br#"{"request_id":"req-1","status":"ERROR"}"#;
        assert!(matches!(
            verifier.verify_at(&headers, changed, NOW).await,
            Err(WebhookAuthError::BadSignature)
        ));

        let forged = Signer::new().headers(BODY, NOW);
        assert!(matches!(
            verifier.verify_at(&forged, BODY, NOW).await,
            Err(WebhookAuthError::BadSignature)
        ));

        assert!(matches!(
            verifier.verify_at(&headers, BODY, NOW + 301).await,
            Err(WebhookAuthError::Stale)
        ));
    }

    #[tokio::test]
    async fn rejects_missing_or_malformed_headers() {
        let fal = Signer::new();
        let verifier = verifier_with(vec![fal.public_key()]);

        let mut headers = fal.headers(BODY, NOW);
        headers.remove("x-fal-webhook-signature");
        assert!(matches!(
            verifier.verify_at(&headers, BODY, NOW).await,
            Err(WebhookAuthError::MissingHeader("x-fal-webhook-signature"))
        ));

        let mut headers = fal.headers(BODY, NOW);
        headers.insert("x-fal-webhook-signature", "not-hex".parse().unwrap());
        assert!(matches!(
            verifier.verify_at(&headers, BODY, NOW).await,
            Err(WebhookAuthError::Malformed)
        ));
    }

    #[tokio::test]
    async fn fetches_the_keys_from_the_jwks_url() {
        let fal = Signer::new();
        let x = URL_SAFE_NO_PAD.encode(fal.public_key());
        let jwks = serde_json::json!({ "keys": [
            { "kty": "OKP", "crv": "Ed25519", "x": "not-a-key" },
            { "kty": "OKP", "crv": "Ed25519", "x": x },
        ]});
        let app = axum::Router::new().route(
            "/jwks.json",
            axum::routing::get(move || async move { axum::Json(jwks) }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/jwks.json", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let verifier = FalWebhookVerifier::new(client, url);
        let headers = fal.headers(BODY, NOW);
        assert!(verifier.verify_at(&headers, BODY, NOW).await.is_ok());
    }
}
