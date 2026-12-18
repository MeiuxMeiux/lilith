// Allowlisted: the kernel config module may name such variables.
pub fn keyring_backend() -> Option<String> { std::env::var("LILITH_KEYRING_KEY_BACKEND").ok() }
