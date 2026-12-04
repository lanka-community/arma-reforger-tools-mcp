use std::path::PathBuf;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "The setup cannot find the settings file of Claude Code: CLAUDE_CONFIG_DIR is not \
         set, and the home folder is not known. Set CLAUDE_CONFIG_DIR to the folder of \
         settings.json and run the setup again."
    )]
    NoHome,

    #[error("The setup cannot read {}: {err}. Nothing was written.", .file.display())]
    Read {
        file: PathBuf,
        #[source]
        err: std::io::Error,
    },

    #[error(
        "{} is not valid JSON ({err}). Fix the file, then run the setup again. Nothing \
         was written.",
        .file.display()
    )]
    NotJson {
        file: PathBuf,
        #[source]
        err: serde_json::Error,
    },

    #[error(
        "{} is not a JSON object {{ ... }}. Fix the file, then run the setup again. \
         Nothing was written.",
        .file.display()
    )]
    NotObject { file: PathBuf },

    #[error(
        "\"env\" in {} is not a JSON object {{ ... }}. Fix the file, then run the setup \
         again. Nothing was written.",
        .file.display()
    )]
    EnvNotObject { file: PathBuf },

    #[error("The setup cannot write {}: {err}. The file did not change.", .file.display())]
    Write {
        file: PathBuf,
        #[source]
        err: std::io::Error,
    },

    #[error("The setup cannot use the terminal: {0}")]
    Terminal(#[from] std::io::Error),
}
