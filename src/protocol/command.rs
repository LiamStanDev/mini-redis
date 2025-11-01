#[derive(Debug, PartialEq)]
pub enum Command {
    Ping,
    Echo(String),
    Set(String, String),
    Get(String),
}
