use crate::error::{RedisError, Result};
use crate::protocol::Command;

#[derive(Debug)]
pub enum Resp {
    SimpleString(String),
    BulkString(String),
    Arrays(Vec<Resp>),
    Null,
}

impl Resp {
    pub fn try_parse(buf: &[u8]) -> crate::Result<Option<(Resp, usize)>> {
        if buf.is_empty() {
            return Ok(None);
        }

        match buf[0] {
            // Simple String
            b'+' => Resp::parse_simple_string(buf),
            // Bulk String
            b'$' => {
                if buf.len() >= 5 && &buf[0..5] == b"$-1\r\n" {
                    return Ok(Some((Resp::Null, 5)));
                }
                Resp::parse_bulk_string(buf)
            }
            // Array
            b'*' => Resp::parse_array(buf),
            _ => Err(RedisError::ProtocolError(format!(
                "unknown type byte: {:?}",
                buf[0]
            ))),
        }
    }

    fn parse_simple_string(buf: &[u8]) -> Result<Option<(Resp, usize)>> {
        for i in 1..buf.len() - 1 {
            if buf[i] == b'\r' && buf[i + 1] == b'\n' {
                let s = String::from_utf8_lossy(&buf[1..i]).to_string();
                return Ok(Some((Resp::SimpleString(s), i + 2)));
            }
        }

        Ok(None)
    }

    fn parse_bulk_string(buf: &[u8]) -> Result<Option<(Resp, usize)>> {
        let mut i = 1;
        while i < buf.len() - 1 {
            if buf[i] == b'\r' && buf[i + 1] == b'\n' {
                break;
            }
            i += 1;
        }
        if i == buf.len() - 1 {
            return Ok(None);
        }

        let len_str = String::from_utf8_lossy(&buf[1..i]);
        let len: usize = len_str.parse().map_err(|_| {
            RedisError::ProtocolError(format!("invalid bulk string length: {}", len_str))
        })?;

        i += 2; // 跳過 \r\n

        // 檢查是否有足夠的數據
        let required = i + len + 2; // 數據 + \r\n
        if buf.len() < required {
            return Ok(None);
        }

        let s = String::from_utf8_lossy(&buf[i..i + len]).to_string();
        Ok(Some((Resp::BulkString(s), required)))
    }

    fn parse_array(buf: &[u8]) -> Result<Option<(Resp, usize)>> {
        let mut i = 1;
        while i < buf.len() - 1 {
            if buf[i] == b'\r' && buf[i + 1] == b'\n' {
                break;
            }
            i += 1;
        }

        if i == buf.len() - 1 {
            return Ok(None);
        }

        let count_str = String::from_utf8_lossy(&buf[1..i]);
        let count: usize = count_str.parse().map_err(|_| {
            RedisError::ProtocolError(format!("invalid array length: {}", count_str))
        })?;

        i += 2;

        let mut elements = Vec::with_capacity(count);

        // 遞迴解析每個元素
        for _ in 0..count {
            match Self::try_parse(&buf[i..])? {
                Some((elem, consumed)) => {
                    elements.push(elem);
                    i += consumed;
                }
                None => {
                    return Ok(None);
                }
            }
        }

        Ok(Some((Resp::Arrays(elements), i)))
    }

    pub fn parse_command(&self) -> Result<Command> {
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
                            return Err(RedisError::WrongArgCount(format!(
                                "ECHO requires one argument"
                            )));
                        }

                        match &arr[1] {
                            Resp::SimpleString(s) | Resp::BulkString(s) => {
                                Ok(Command::Echo(s.clone()))
                            }
                            _ => Err(RedisError::InvalidCommand(
                                "wrong argument type".to_string(),
                            )),
                        }
                    }
                    "SET" => {
                        if arr.len() < 3 {
                            return Err(RedisError::InvalidCommand(
                                "SET command requires two arguments".to_string(),
                            ));
                        }

                        let key = match &arr[1] {
                            Resp::SimpleString(s) | Resp::BulkString(s) => s.clone(),
                            _ => {
                                return Err(RedisError::InvalidCommand(
                                    "command must be a string".to_string(),
                                ))
                            }
                        };

                        let value = match &arr[2] {
                            Resp::SimpleString(s) | Resp::BulkString(s) => s.clone(),
                            _ => {
                                return Err(RedisError::InvalidCommand(
                                    "command must be a string".to_string(),
                                ))
                            }
                        };

                        Ok(Command::Set(key, value))
                    }
                    "GET" => {
                        if arr.len() < 2 {
                            return Err(RedisError::InvalidCommand(
                                "GET command requires one argument".to_string(),
                            ));
                        }

                        let key = match &arr[1] {
                            Resp::SimpleString(s) | Resp::BulkString(s) => s.clone(),
                            _ => {
                                return Err(RedisError::InvalidCommand(
                                    "command must be a string".to_string(),
                                ))
                            }
                        };

                        Ok(Command::Get(key))
                    }
                    _ => Err(RedisError::InvalidCommand(cmd_str.to_string())),
                }
            }
            Resp::SimpleString(s) | Resp::BulkString(s) => match s.to_uppercase().as_str() {
                "PING" => Ok(Command::Ping),
                _ => Err(RedisError::UnknownCommand(s.clone())),
            },
            _ => Err(RedisError::InvalidCommand("wrong command type".to_string())),
        }
    }

    pub fn get_bytes(&self) -> Vec<u8> {
        match self {
            Resp::SimpleString(s) => {
                let mut bytes = Vec::with_capacity(s.len() + 3);
                bytes.push(b'+');
                bytes.extend_from_slice(s.as_bytes());
                bytes.extend_from_slice(b"\r\n");
                bytes
            }
            Resp::BulkString(s) => {
                let len_str = s.len().to_string();
                let mut bytes = Vec::with_capacity(1 + len_str.len() + 2 + s.len() + 2);
                bytes.push(b'$');
                bytes.extend_from_slice(len_str.as_bytes());
                bytes.extend_from_slice(b"\r\n");
                bytes.extend_from_slice(s.as_bytes());
                bytes.extend_from_slice(b"\r\n");
                bytes
            }
            Resp::Arrays(arr) => {
                let count_str = arr.len().to_string();
                let mut bytes = Vec::new();
                bytes.push(b'*');
                bytes.extend_from_slice(count_str.as_bytes());

                for elem in arr {
                    bytes.extend_from_slice(&elem.get_bytes());
                }
                bytes
            }
            Resp::Null => b"$-1\r\n".to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_string() {
        let input = b"+OK\r\n";
        let result = Resp::try_parse(input).unwrap();

        assert!(result.is_some());
        let (resp, consumed) = result.unwrap();

        match resp {
            Resp::SimpleString(s) => assert_eq!(s, "OK"),
            _ => panic!("expected SimpleString"),
        }
        assert_eq!(consumed, 5);
    }

    #[test]
    fn test_parse_bulk_string() {
        let input = b"$5\r\nhello\r\n";
        let result = Resp::try_parse(input).unwrap();

        assert!(result.is_some());
        let (resp, consumed) = result.unwrap();

        match resp {
            Resp::BulkString(s) => assert_eq!(s, "hello"),
            _ => panic!("expected BulkString"),
        }
        assert_eq!(consumed, 11);
    }

    #[test]
    fn test_parse_array() {
        let input = b"*2\r\n$4\r\nECHO\r\n$3\r\nhey\r\n";
        let result = Resp::try_parse(input).unwrap();

        assert!(result.is_some());
        let (resp, consumed) = result.unwrap();

        match resp {
            Resp::Arrays(arr) => {
                assert_eq!(arr.len(), 2);
                match &arr[0] {
                    Resp::BulkString(s) => assert_eq!(s, "ECHO"),
                    _ => panic!("expected BulkString"),
                }
                match &arr[1] {
                    Resp::BulkString(s) => assert_eq!(s, "hey"),
                    _ => panic!("expected BulkString"),
                }
            }
            _ => panic!("expected Arrays"),
        }
        assert_eq!(consumed, 23);
    }

    #[test]
    fn test_parse_incomplete_data() {
        let input = b"$5\r\nhel";
        let result = Resp::try_parse(input).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_parse_invalid_type() {
        let input = b"@invalid\r\n";
        let result = Resp::try_parse(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_null_bulk_string() {
        let input = b"$-1\r\n";
        let result = Resp::try_parse(input).unwrap();
        assert!(matches!(result, Some((Resp::Null, 5))));
    }
}
