#[allow(dead_code)]
#[derive(thiserror::Error, Debug)]
pub enum RedisError {
    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Invalid command: {0}")]
    InvalidCommand(String),
}
