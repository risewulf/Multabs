//! The code that locks the window. Only a slow, salted fingerprint of it is kept.

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::{SaltString, rand_core::OsRng}};
use serde::{Deserialize, Serialize};

pub const SHORTEST: usize = 4;
const FREE_TRIES: u32 = 5;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Code {
    print: String,
    /// Wrong codes since the last good one. Kept on disk, so opening the app again does not give new tries.
    #[serde(default)]
    tries: u32,
    /// No try before this time, in seconds since 1970.
    #[serde(default)]
    wait: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer { Right, Wrong, Wait }

impl Code {
    pub fn new(code: &str) -> Option<Self> {
        if code.chars().count() < SHORTEST {
            return None;
        }
        let print = Argon2::default().hash_password(code.as_bytes(), &SaltString::generate(&mut OsRng)).ok()?.to_string();
        Some(Self { print, tries: 0, wait: 0 })
    }

    pub fn check(&mut self, code: &str, now: u64) -> Answer {
        // A clock set back must not lock the user out for long.
        if now < self.wait && self.wait - now <= 600 {
            return Answer::Wait;
        }
        let right = PasswordHash::new(&self.print).is_ok_and(|print| Argon2::default().verify_password(code.as_bytes(), &print).is_ok());
        if right {
            (self.tries, self.wait) = (0, 0);
            return Answer::Right;
        }
        self.tries += 1;
        if self.tries >= FREE_TRIES {
            self.wait = now + u64::from(30 * (self.tries - FREE_TRIES + 1)).min(600);
        }
        Answer::Wrong
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_code_opens_and_guessing_gets_slow() {
        assert!(Code::new("123").is_none());
        let mut code = Code::new("été1").unwrap();
        assert!(!serde_json::to_string(&code).unwrap().contains("été1"));
        assert_eq!(code.check("ete1", 100), Answer::Wrong);
        assert_eq!(code.check("été1", 100), Answer::Right);
        (0..FREE_TRIES).for_each(|_| assert_eq!(code.check("0000", 100), Answer::Wrong));
        assert_eq!(code.check("été1", 129), Answer::Wait);
        assert_eq!(code.check("0000", 130), Answer::Wrong);
        assert_eq!(code.check("été1", 189), Answer::Wait);
        assert_eq!(code.check("été1", 190), Answer::Right);
    }
}
