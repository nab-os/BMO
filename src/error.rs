#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("{0}")]
    OllamaError(#[from] ollama_rs::error::OllamaError),
    #[error("{0}")]
    SerdeError(#[from] serde_json::Error),

    #[error("Internal Error: {0}")]
    Internal(String),
}
