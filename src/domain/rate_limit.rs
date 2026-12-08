//! How often one email address or one client may try to log in, register or
//! ask for a password reset: against password guessing, and against using the
//! site to flood someone's inbox. Counted in Redis, so the limits hold across
//! server processes. Emails are hashed in the Redis keys.

use ring::digest::{digest, SHA256};
use std::time::Duration;

use crate::service::redis::{prefixed_key, RedisCacheDriver};

/// The message shown when a limit is reached.
pub const TOO_MANY_ATTEMPTS: &str = "Too many attempts. Please wait a few minutes and try again.";

/// At most `max` attempts per `window`.
pub struct Limit {
    name: &'static str,
    max: u64,
    window: Duration,
}

const MINUTE: u64 = 60;

/// Logins to one account: room for typos, not for guessing.
pub const LOGIN_PER_EMAIL: Limit = Limit {
    name: "login:email",
    max: 10,
    window: Duration::from_secs(15 * MINUTE),
};
/// Logins from one client, to any accounts.
pub const LOGIN_PER_CLIENT: Limit = Limit {
    name: "login:client",
    max: 30,
    window: Duration::from_secs(15 * MINUTE),
};
/// Accounts made from one client (each sends a verification email).
pub const REGISTER_PER_CLIENT: Limit = Limit {
    name: "register:client",
    max: 10,
    window: Duration::from_secs(60 * MINUTE),
};
/// Password reset emails to one address.
pub const FORGOT_PER_EMAIL: Limit = Limit {
    name: "forgot:email",
    max: 3,
    window: Duration::from_secs(60 * MINUTE),
};
/// Password reset emails asked for by one client.
pub const FORGOT_PER_CLIENT: Limit = Limit {
    name: "forgot:client",
    max: 10,
    window: Duration::from_secs(60 * MINUTE),
};

impl Limit {
    /// Counts an attempt for an email address; false once it is over the
    /// limit.
    pub async fn allows_email(&self, cache: &RedisCacheDriver, email: &str) -> bool {
        let email = email.trim().to_lowercase();
        let hashed = hex::encode(digest(&SHA256, email.as_bytes()));
        self.allows(cache, &hashed).await
    }

    /// Counts an attempt from a client (its IP address, see `ClientIp`);
    /// false once it is over the limit. A client whose address is not known
    /// is not limited.
    pub async fn allows_client(&self, cache: &RedisCacheDriver, ip: Option<&str>) -> bool {
        match ip {
            Some(ip) => self.allows(cache, ip).await,
            None => true,
        }
    }

    async fn allows(&self, cache: &RedisCacheDriver, who: &str) -> bool {
        let key = prefixed_key(format_args!("rate:{}:{who}", self.name));
        cache.count_attempt(&key, self.max, self.window).await
    }
}
