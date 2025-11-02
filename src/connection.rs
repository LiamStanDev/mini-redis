use crate::error::{RedisError, Result};
use crate::protocol::Resp;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing::debug;

const BUFFER_SIZE: usize = 4096;

pub struct Connection {
    stream: TcpStream,
    buffer: Vec<u8>,
}

impl Connection {
    pub fn new(stream: TcpStream) -> Connection {
        Connection {
            stream,
            buffer: Vec::with_capacity(BUFFER_SIZE),
        }
    }

    /// 從 TCP stream 讀取一個完整的 RESP 命令
    /// 返回 None 表示連接已經關閉 (EOF)
    pub async fn read_frame(&mut self) -> Result<Option<Resp>> {
        loop {
            if let Some(frame) = self.try_parse_frame()? {
                return Ok(Some(frame));
            }

            // 數據不完整, 讀取更多數據

            let mut tmp_buf = [0u8; BUFFER_SIZE];
            let n = self.stream.read(&mut tmp_buf).await?;
            // 沒有更多數據
            if n == 0 {
                if self.buffer.is_empty() {
                    return Ok(None);
                } else {
                    return Err(RedisError::ConnectionClosed);
                }
            }

            // BUG: Unbounded buffer growth
            self.buffer.extend_from_slice(&tmp_buf[0..n]);
        }
    }

    fn try_parse_frame(&mut self) -> Result<Option<Resp>> {
        if self.buffer.is_empty() {
            return Ok(None);
        }

        match Resp::try_parse(&self.buffer)? {
            Some((frame, consumed)) => {
                let drained = self.buffer.drain(0..consumed);
                debug!("--> {:?}", String::from_utf8_lossy(drained.as_slice()));
                Ok(Some(frame))
            }
            None => Ok(None),
        }
    }

    pub async fn write_frame(&mut self, frame: &Resp) -> Result<()> {
        let bytes = frame.get_bytes();
        self.stream.write_all(&bytes).await?;
        self.stream.flush().await?;
        debug!("<-- {:?}", String::from_utf8_lossy(&bytes));
        Ok(())
    }

    pub async fn write_error(&mut self, msg: &str) -> Result<()> {
        let error = format!("-ERR {}\r\n", msg);
        self.stream.write_all(error.as_bytes()).await?;
        self.stream.flush().await?;
        Ok(())
    }
}
