pub type Result<T> = std::result::Result<T, RedisError>;

#[derive(thiserror::Error, Debug)]
pub enum RedisError {
    // === 客戶端錯誤（返回給用戶）===
    #[error("unknown command '{0}'")]
    UnknownCommand(String),

    #[error("wrong number of arguments for '{0}'")]
    WrongArgCount(String),

    #[error("invalid command: {0}")]
    InvalidCommand(String),

    #[error("protocol error: {0}")]
    ProtocolError(String),

    #[error("parse error")]
    ParseError,

    // === 服務器內部錯誤（記錄日誌）===
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Connection closed")]
    ConnectionClosed,
}
