use crate::error::RedisError;
use crate::protocol::Command;
use anyhow::{Error, Result};

#[derive(Debug)]
pub enum Resp {
    SimpleString(String),
    BulkString(String),
    Arrays(Vec<Resp>),
}

impl Resp {
    pub fn parse_command(&self) -> Result<Command, RedisError> {
        match self {
            Resp::Arrays(arr) => {
                let cmd_str = match &arr[0] {
                    Resp::SimpleString(s) | Resp::BulkString(s) => s,
                    _ => {
                        return Err(RedisError::InvalidCommand(
                            "command must be a string".to_string(),
                        ))
                    }
                };

                match cmd_str.to_uppercase().as_str() {
                    "PING" => Ok(Command::Ping),
                    "ECHO" => {
                        if arr.len() < 2 {
                            return Err(RedisError::InvalidCommand(
                                "ECHO command requires an argument".to_string(),
                            ));
                        }

                        match &arr[1] {
                            Resp::SimpleString(s) | Resp::BulkString(s) => {
                                Ok(Command::Echo(s.clone()))
                            }
                            _ => Err(RedisError::InvalidCommand(
                                "command must be a string".to_string(),
                            )),
                        }
                    }
                    _ => Err(RedisError::InvalidCommand(cmd_str.to_string())),
                }
            }
            Resp::SimpleString(s) | Resp::BulkString(s) => match s.to_uppercase().as_str() {
                "PING" => Ok(Command::Ping),
                _ => Err(RedisError::InvalidCommand(s.to_string())),
            },
        }
    }

    pub fn parse(buf: &[u8]) -> Resp {
        let (data, _) = Resp::parse_resp_inner(buf);
        data
    }

    fn parse_resp_inner(buf: &[u8]) -> (Resp, usize) {
        match buf[0] {
            // Simple String
            b'+' => {
                let mut i = 1;

                while i < buf.len() - 1 {
                    if buf[i] == b'\r' && buf[i + 1] == b'\n' {
                        break;
                    }
                    i += 1;
                }

                let data = String::from_utf8_lossy(&buf[1..i]).to_string();
                (Resp::SimpleString(data), i + 2)
            }
            // Bulk String
            b'$' => {
                let mut i = 1;

                while i < buf.len() - 1 {
                    if buf[i] == b'\r' && buf[i + 1] == b'\n' {
                        break;
                    }
                    i += 1;
                }
                let length_str = String::from_utf8_lossy(&buf[1..i]);
                let length: usize = length_str.parse().expect("failed to parse length");

                i += 2; // skip \r\n

                let data = String::from_utf8_lossy(&buf[i..i + length]).into();

                let total_consumed = i + length + 2;

                (Resp::BulkString(data), total_consumed)
            }

            // Array
            b'*' => {
                let mut i = 1;
                while i < buf.len() - 1 {
                    if buf[i] == b'\r' && buf[i + 1] == b'\n' {
                        break;
                    }
                    i += 1;
                }

                let count_str = String::from_utf8_lossy(&buf[1..i]);
                let count: usize = count_str.parse().expect("failed to parse length");

                let mut v = Vec::with_capacity(count);

                i += 2; // skip \r\n

                for _ in 0..count {
                    let (elem, consumed) = Resp::parse_resp_inner(&buf[i..]);
                    v.push(elem);
                    i += consumed;
                }

                (Resp::Arrays(v), i)
            }
            _ => {
                panic!("Parse error")
            }
        }
    }
}
