//! Turning a password into something to store. PBKDF2-HMAC-SHA256 with a per-password salt; the stored text carries its own iteration count, so
//! the count can be raised later and old hashes still verify. In the Worker the work is done by the platform's WebCrypto (native speed); the
//! software version here serves tests and tools.
use crate::{
    config::Config,
    error::{Code, Failure},
};
use fm_identity::{b64, token::constant_time_eq};
use std::{future::Future, pin::Pin};

/// Cloudflare's WebCrypto refuses more iterations than this ("iteration counts above 100000 are not supported"). A local workerd does not, so
/// the limit stands here, where every host meets it.
pub const MAX_ITERATIONS: u32 = 100_000;

pub const HASH_LEN: usize = 32;
pub type Hash = [u8; HASH_LEN];

/// The derivation did not happen. Says nothing about the password: it is neither right nor wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KdfError(pub String);

impl From<KdfError> for Failure {
    fn from(e: KdfError) -> Failure {
        Failure { code: Code::Unavailable, detail: "passwords cannot be checked".into(), cause: Some(format!("kdf: {}", e.0)) }
    }
}

pub type Derived<'a> = Pin<Box<dyn Future<Output = Result<Hash, KdfError>> + 'a>>;

pub trait Kdf {
    fn derive<'a>(&'a self, password: &'a [u8], salt: &'a [u8], iterations: u32) -> Derived<'a>;
}

/// Pure-Rust PBKDF2 (tests, tools, native hosts).
pub struct SoftKdf;

impl Kdf for SoftKdf {
    fn derive<'a>(&'a self, password: &'a [u8], salt: &'a [u8], iterations: u32) -> Derived<'a> {
        Box::pin(async move {
            let mut out: Hash = [0; HASH_LEN];
            pbkdf2::pbkdf2_hmac::<sha2::Sha256>(password, salt, iterations, &mut out);
            Ok(out)
        })
    }
}

const PREFIX: &str = "pbkdf2-sha256";

/// `pbkdf2-sha256$<iterations>$<salt>$<hash>` for a new password.
pub async fn hash_password(kdf: &dyn Kdf, config: &Config, password: &str, salt: &[u8; 16]) -> Result<String, KdfError> {
    let derived = kdf.derive(password.as_bytes(), salt, config.kdf_iterations).await?;
    Ok(format!("{PREFIX}${}${}${}", config.kdf_iterations, b64::encode(salt), b64::encode(&derived)))
}

/// The stored text taken apart: iterations, salt, hash. `None` for an unknown form, a hash of another length, or more iterations than the
/// platform does.
fn parse(stored: &str) -> Option<(u32, Vec<u8>, Hash)> {
    let parts: Vec<&str> = stored.split('$').collect();
    let [PREFIX, iterations, salt, hash] = parts.as_slice() else { return None };
    let iterations = iterations.parse::<u32>().ok().filter(|i| (1..=MAX_ITERATIONS).contains(i))?;
    Some((iterations, b64::decode(salt)?, Hash::try_from(b64::decode(hash)?).ok()?))
}

/// Could any password fit this stored text? One that none can is no way in.
pub fn usable(stored: &str) -> bool {
    parse(stored).is_some()
}

/// Does the password fit the stored text? One that is not `usable` never verifies (but still costs one derivation, so timing says nothing).
pub async fn verify_password(kdf: &dyn Kdf, config: &Config, password: &str, stored: &str) -> Result<bool, KdfError> {
    match parse(stored) {
        Some((iterations, salt, hash)) => Ok(constant_time_eq(&kdf.derive(password.as_bytes(), &salt, iterations).await?, &hash)),
        None => waste_time(kdf, config, password).await.map(|()| false),
    }
}

/// For a handle that does not exist: the same work as a real check, and the same failure.
pub async fn waste_time(kdf: &dyn Kdf, config: &Config, password: &str) -> Result<(), KdfError> {
    kdf.derive(password.as_bytes(), &[0; 16], config.kdf_iterations).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;

    fn config(iterations: &str) -> Config {
        Config::from_vars(&fm_host::platform::vars_from(vec![("KDF_ITERATIONS".into(), iterations.into())]))
    }

    /// A platform that refuses, as Cloudflare does above its limit.
    struct Refusing;

    impl Kdf for Refusing {
        fn derive<'a>(&'a self, _: &'a [u8], _: &'a [u8], _: u32) -> Derived<'a> {
            Box::pin(async { Err(KdfError("refused".into())) })
        }
    }

    #[test]
    fn hash_and_verify() {
        block_on(async {
            let (c, kdf) = (config("1000"), SoftKdf);
            let stored = hash_password(&kdf, &c, "correct horse", &[3; 16]).await.unwrap();
            assert!(stored.starts_with("pbkdf2-sha256$1000$"));
            assert_eq!(verify_password(&kdf, &c, "correct horse", &stored).await, Ok(true));
            assert_eq!(verify_password(&kdf, &c, "correct horsf", &stored).await, Ok(false));
            // a hash made with fewer iterations still verifies after the setting is raised
            let later = Config { kdf_iterations: 5000, ..c.clone() };
            assert_eq!(verify_password(&kdf, &later, "correct horse", &stored).await, Ok(true));
        });
    }

    #[test]
    fn a_failed_derivation_is_no_answer() {
        block_on(async {
            let c = config("1000");
            let stored = hash_password(&SoftKdf, &c, "correct horse", &[3; 16]).await.unwrap();
            assert!(hash_password(&Refusing, &c, "correct horse", &[3; 16]).await.is_err(), "nothing to store");
            for stored in [stored.as_str(), "pbkdf2-sha256$1000$AwMDAwMDAwMDAwMDAwMDAw$", "garbage"] {
                assert!(verify_password(&Refusing, &c, "correct horse", stored).await.is_err(), "{stored}");
            }
            assert!(waste_time(&Refusing, &c, "x").await.is_err(), "an unknown name fails the same way");
        });
    }

    #[test]
    fn a_malformed_hash_never_fits() {
        block_on(async {
            let c = config("1000");
            let good = hash_password(&SoftKdf, &c, "x", &[3; 16]).await.unwrap();
            let short = &good[..good.len() - 2];
            let beyond = Config { kdf_iterations: MAX_ITERATIONS + 1, ..c.clone() };
            let too_many = hash_password(&SoftKdf, &beyond, "x", &[3; 16]).await.unwrap();
            // validly encoded, only not as long as a hash
            let half = format!("{}${}", good.rsplit_once('$').unwrap().0, b64::encode(&[7; 16]));
            assert!(usable(&good));
            for stored in ["", "garbage", "pbkdf2-sha256$0$AA$AA", "pbkdf2-sha256$1000$AwMDAwMDAwMDAwMDAwMDAw$", short, &half, &too_many] {
                assert!(!usable(stored), "{stored}");
                assert_eq!(verify_password(&SoftKdf, &c, "x", stored).await, Ok(false), "{stored}");
            }
        });
    }

    #[test]
    fn no_setting_asks_for_more_than_the_platform_does() {
        assert_eq!(config("").kdf_iterations, MAX_ITERATIONS);
        assert_eq!(config("310000").kdf_iterations, MAX_ITERATIONS);
        assert_eq!(config("0").kdf_iterations, MAX_ITERATIONS);
        assert_eq!(config("1000").kdf_iterations, 1000);
    }
}
