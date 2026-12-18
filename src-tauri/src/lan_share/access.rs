use std::{
    collections::{HashMap, VecDeque},
    net::IpAddr,
    time::{Duration, Instant},
};

use axum::http::StatusCode;
use tokio::sync::Mutex;

const RECENT_CODES: usize = 100;
const PER_IP_LIMIT: u8 = 5;
const GLOBAL_LIMIT: u8 = 10;
const COOLDOWN: Duration = Duration::from_secs(30);

// A reused port must not immediately turn an old link into a different share.
#[derive(Default)]
pub(super) struct RecentCodes(VecDeque<u16>);

impl RecentCodes {
    pub(super) fn generate(&mut self) -> String {
        let mut code = rand::random_range(0..1000);
        while self.0.contains(&code) {
            code = rand::random_range(0..1000);
        }
        if self.0.len() == RECENT_CODES {
            self.0.pop_front();
        }
        self.0.push_back(code);
        format!("{code:03}")
    }
}

pub(super) struct Access {
    code: String,
    attempts: Mutex<Attempts>,
}

impl Access {
    pub(super) fn new(code: String) -> Self {
        Self {
            code,
            attempts: Mutex::default(),
        }
    }

    pub(super) async fn authorize<'a>(
        &self,
        peer: IpAddr,
        path: &'a str,
    ) -> Result<(&'a str, &'a str), StatusCode> {
        let code = path
            .strip_prefix('/')
            .and_then(|p| p.split('/').next())
            .unwrap_or_default();
        if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(StatusCode::NOT_FOUND);
        }
        self.attempts
            .lock()
            .await
            .check(peer, code, &self.code, Instant::now())?;
        Ok(path.split_at(1 + code.len()))
    }
}

#[derive(Default)]
struct Attempts {
    peers: HashMap<IpAddr, Failures>,
    global: Failures,
}

impl Attempts {
    fn check(
        &mut self,
        peer: IpAddr,
        code: &str,
        expected: &str,
        now: Instant,
    ) -> Result<(), StatusCode> {
        // Check both limits before comparing, including for assets, downloads and HEAD requests.
        if self.global.blocked(now) || self.peers.get(&peer).is_some_and(|p| p.blocked(now)) {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        if code == expected {
            self.peers.remove(&peer);
            return Ok(());
        }
        self.peers
            .entry(peer)
            .or_default()
            .record(now, PER_IP_LIMIT);
        self.global.record(now, GLOBAL_LIMIT);
        Err(StatusCode::NOT_FOUND)
    }
}

#[derive(Default)]
struct Failures {
    count: u8,
    blocked_until: Option<Instant>,
}

impl Failures {
    fn blocked(&self, now: Instant) -> bool {
        self.blocked_until.is_some_and(|until| now < until)
    }

    fn record(&mut self, now: Instant, limit: u8) {
        self.count += 1;
        if self.count == limit {
            self.count = 0;
            self.blocked_until = Some(now + COOLDOWN);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldown_is_per_ip_until_the_global_limit_is_hit() {
        let mut attempts = Attempts::default();
        let now = Instant::now();
        let alice = IpAddr::from([192, 168, 1, 2]);
        let bob = IpAddr::from([192, 168, 1, 3]);
        for _ in 0..PER_IP_LIMIT {
            assert_eq!(
                attempts.check(alice, "123", "007", now),
                Err(StatusCode::NOT_FOUND)
            );
        }
        assert_eq!(
            attempts.check(alice, "007", "007", now),
            Err(StatusCode::TOO_MANY_REQUESTS)
        );
        assert!(attempts.check(bob, "007", "007", now).is_ok());
        for _ in PER_IP_LIMIT..GLOBAL_LIMIT {
            assert_eq!(
                attempts.check(bob, "456", "007", now),
                Err(StatusCode::NOT_FOUND)
            );
        }
        let other = IpAddr::from([192, 168, 1, 4]);
        assert_eq!(
            attempts.check(other, "007", "007", now),
            Err(StatusCode::TOO_MANY_REQUESTS)
        );
        assert!(attempts.check(alice, "007", "007", now + COOLDOWN).is_ok());
    }
}
