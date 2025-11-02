use crate::error::{RedisError, Result};
use bytes::{BufMut, Bytes, BytesMut};
use memchr::memmem;

#[derive(Debug)]
pub enum Resp {
    SimpleString(Bytes),
    BulkString(Bytes),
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

    pub fn extract_string(&self) -> Result<String> {
        match self {
            Resp::SimpleString(b) | Resp::BulkString(b) => {
                Ok(String::from_utf8_lossy(b).to_string())
            }
            _ => Err(RedisError::ParseError),
        }
    }

    fn parse_simple_string(buf: &[u8]) -> Result<Option<(Resp, usize)>> {
        // for i in 1..buf.len() - 1 {
        //     if buf[i] == b'\r' && buf[i + 1] == b'\n' {
        //         let s = String::from_utf8_lossy(&buf[1..i]).to_string();
        //         return Ok(Some((Resp::SimpleString(s), i + 2)));
        //     }
        // }
        //
        // Ok(None)

        match memmem::find(buf, b"\r\n") {
            Some(pos) if pos > 0 => {
                let bytes = Bytes::copy_from_slice(&buf[1..pos]);
                Ok(Some((Resp::SimpleString(bytes), pos + 2)))
            }
            _ => Ok(None),
        }
    }

    fn parse_bulk_string(buf: &[u8]) -> Result<Option<(Resp, usize)>> {
        let pos = match memmem::find(&buf[1..], b"\r\n") {
            Some(p) => p + 1,
            None => return Ok(None),
        };

        let len_bytes = &buf[1..pos];
        let len_str = str::from_utf8(len_bytes).map_err(|_| {
            RedisError::ProtocolError("invalid UTF-8 in bulk string length".to_string())
        })?;
        let len: usize = len_str.parse().map_err(|_| {
            RedisError::ProtocolError(format!("invalid bulk string length: {}", len_str))
        })?;

        let data_start = pos + 2; // 跳過 \r\n
        let required = data_start + len + 2; // 數據 + \r\n

        // 檢查是否有足夠的數據
        if buf.len() < required {
            return Ok(None);
        }

        let bytes = Bytes::copy_from_slice(&buf[data_start..data_start + len]);
        Ok(Some((Resp::BulkString(bytes), required)))
    }

    fn parse_array(buf: &[u8]) -> Result<Option<(Resp, usize)>> {
        let pos = match memmem::find(&buf[1..], b"\r\n") {
            Some(p) => p + 1,
            None => return Ok(None),
        };

        let count_bytes = &buf[1..pos];
        let count_str = std::str::from_utf8(count_bytes)
            .map_err(|_| RedisError::ProtocolError("invalid UTF-8 in array length".to_string()))?;
        let count: usize = count_str.parse().map_err(|_| {
            RedisError::ProtocolError(format!("invalid array length: {}", count_str))
        })?;

        let mut i = pos + 2; // 跳過 \r\n
        let mut elements = Vec::with_capacity(count);

        // 遞迴解析每個元素
        for _ in 0..count {
            match Self::try_parse(&buf[i..])? {
                Some((elem, consumed)) => {
                    elements.push(elem);
                    i += consumed;
                }
                None => return Ok(None),
            }
        }

        Ok(Some((Resp::Arrays(elements), i)))
    }

    fn serialized_size(&self) -> usize {
        match self {
            Resp::SimpleString(s) => 1 + s.len() + 2,
            Resp::BulkString(s) => {
                let len_digits = count_digits(s.len());
                1 + len_digits + 2 + s.len() + 2
            }
            Resp::Arrays(arr) => {
                let count_digits = count_digits(arr.len());
                let mut size = 1 + count_digits + 2;
                for elem in arr {
                    size += elem.serialized_size();
                }
                size
            }
            Resp::Null => 5,
        }
    }

    pub fn get_bytes(&self) -> Bytes {
        let size = self.serialized_size();
        let mut buf = BytesMut::with_capacity(size);
        self.write_to(&mut buf);
        buf.freeze()
    }

    fn write_to(&self, buf: &mut BytesMut) {
        match self {
            Resp::SimpleString(s) => {
                buf.put_u8(b'+');
                buf.extend_from_slice(s);
                buf.extend_from_slice(b"\r\n");
            }
            Resp::BulkString(s) => {
                buf.put_u8(b'$'); // 使用 put_u8 而非 push
                buf.extend_from_slice(s.len().to_string().as_bytes());
                buf.extend_from_slice(b"\r\n");
                buf.extend_from_slice(s);
                buf.extend_from_slice(b"\r\n");
            }
            Resp::Arrays(arr) => {
                buf.put_u8(b'*'); // 使用 put_u8 而非 push
                buf.extend_from_slice(arr.len().to_string().as_bytes());
                buf.extend_from_slice(b"\r\n");
                for elem in arr {
                    elem.write_to(buf);
                }
            }
            Resp::Null => {
                buf.extend_from_slice(b"$-1\r\n");
            }
        }
    }
}

#[inline]
fn count_digits(mut n: usize) -> usize {
    if n == 0 {
        return 1;
    }
    let mut count = 0;
    while n > 0 {
        n /= 10;
        count += 1;
    }
    count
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
