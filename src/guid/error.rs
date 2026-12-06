pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "The operating system gave no random bytes for the GUID ({0}). Call `guid_generate` again."
    )]
    NoRandomBytes(#[source] getrandom::Error),
}
