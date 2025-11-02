use super::Resp;
use crate::error::{RedisError, Result};

#[derive(Debug)]
pub enum Command {
    Ping,
    Echo(String),
    Set(String, String, SetOptions),
    Get(String),
}

#[derive(Debug)]
pub struct SetOptions {
    pub px: Option<u64>,
}

impl Command {
    pub fn from_frame(frame: &Resp) -> Result<Command> {
        match frame {
            Resp::SimpleString(s) | Resp::BulkString(s) => {
                let s_str = String::from_utf8_lossy(s);
                match s_str.to_uppercase().as_str() {
                    "PING" => Ok(Command::Ping),
                    _ => Err(RedisError::UnknownCommand(s_str.to_string())),
                }
            }
            Resp::Arrays(arr) => {
                let cmd_str = match &arr[0] {
                    Resp::SimpleString(s) | Resp::BulkString(s) => s,
                    _ => {
                        return Err(RedisError::InvalidCommand(
                            "command must be a string".to_string(),
                        ))
                    }
                };

                let args = arr.iter().skip(1);
                let cmd_str_string = String::from_utf8_lossy(cmd_str);
                match cmd_str_string.to_uppercase().as_str() {
                    "PING" => Ok(Command::Ping),
                    "ECHO" => Command::parse_echo(args),
                    "GET" => Command::parse_get(args),
                    "SET" => Command::parse_set(args),
                    _ => Err(RedisError::UnknownCommand(cmd_str_string.to_string())),
                }
            }
            _ => Err(RedisError::InvalidCommand("wrong command type".to_string())),
        }
    }

    fn parse_echo<'a>(mut args: impl Iterator<Item = &'a Resp>) -> Result<Command> {
        let msg = args
            .next()
            .ok_or_else(|| RedisError::WrongArgsCount("ECHO requires one argument".to_string()))
            .and_then(|resp| resp.extract_string())?;

        Ok(Command::Echo(msg))
    }

    fn parse_get<'a>(mut args: impl Iterator<Item = &'a Resp>) -> Result<Command> {
        let key = args
            .next()
            .ok_or_else(|| RedisError::WrongArgsCount("GET requires key".to_string()))
            .and_then(|resp| resp.extract_string())?;

        Ok(Command::Get(key))
    }

    fn parse_set<'a>(mut args: impl Iterator<Item = &'a Resp>) -> Result<Command> {
        let key = args
            .next()
            .ok_or_else(|| RedisError::WrongArgsCount("SET requires key".to_string()))
            .and_then(|resp| resp.extract_string())?;

        let value = args
            .next()
            .ok_or_else(|| RedisError::WrongArgsCount("SET requires value".to_string()))
            .and_then(|resp| resp.extract_string())?;

        let mut opts = SetOptions { px: None };

        while let Some(arg) = args.next() {
            match arg.extract_string()?.to_uppercase().as_str() {
                "PX" => {
                    let expiry: u64 = args
                        .next()
                        .ok_or_else(|| {
                            RedisError::WrongArgsCount("PX requires expiry time".to_string())
                        })
                        .and_then(|resp| resp.extract_string())?
                        .parse()
                        .map_err(|_| {
                            RedisError::InvalidCommand("PX expiry must be a number".to_string())
                        })?;

                    opts.px = Some(expiry)
                }
                _ => return Err(RedisError::InvalidCommand("unknown SET option".to_string())),
            }
        }

        Ok(Command::Set(key, value, opts))
    }
}
