#[derive(Debug, PartialEq)]
pub enum Command {
    Ping,
    Echo(String),
}
