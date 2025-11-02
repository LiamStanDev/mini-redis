use crate::error::{RedisError, Result};
use crate::protocol::Resp;
use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader, BufWriter};
use tokio::net::{tcp, TcpStream};
use tracing::debug;

const BUFFER_SIZE: usize = 4096;

pub struct Connection {
    reader: BufReader<tcp::OwnedReadHalf>,
    writer: BufWriter<tcp::OwnedWriteHalf>,
    buffer: BytesMut,
}

impl Connection {
    pub fn new(stream: TcpStream) -> Connection {
        let (read_helf, write_helf) = stream.into_split();
        Connection {
            reader: BufReader::new(read_helf),
            writer: BufWriter::new(write_helf),
            buffer: BytesMut::with_capacity(BUFFER_SIZE),
        }
    }

    /// 從 TCP stream 讀取一個完整的 RESP 命令
    /// 返回 None 表示連接已經關閉 (EOF)
    pub async fn read_frame(&mut self) -> Result<Option<Resp>> {
        loop {
            if let Some(frame) = self.try_parse_frame()? {
                return Ok(Some(frame));
            }

            // 空間不足，擴充緩衝區
            if self.buffer.capacity() - self.buffer.len() < BUFFER_SIZE {
                self.buffer.reserve(BUFFER_SIZE);
            }

            let n = self.reader.read_buf(&mut self.buffer).await?;

            if n == 0 {
                if self.buffer.is_empty() {
                    return Ok(None);
                } else {
                    return Err(RedisError::ConnectionClosed);
                }
            }
        }
    }

    fn try_parse_frame(&mut self) -> Result<Option<Resp>> {
        if self.buffer.is_empty() {
            return Ok(None);
        }

        match Resp::try_parse(&self.buffer)? {
            Some((frame, consumed)) => {
                let drained = self.buffer.split_to(consumed);
                debug!("--> {:?}", String::from_utf8_lossy(&drained));
                Ok(Some(frame))
            }
            None => Ok(None),
        }
    }

    pub async fn write_frame(&mut self, frame: &Resp) -> Result<()> {
        let bytes = frame.get_bytes();
        self.writer.write_all(&bytes).await?;
        self.writer.flush().await?;
        debug!("<-- {:?}", String::from_utf8_lossy(&bytes));
        Ok(())
    }

    pub async fn write_error(&mut self, msg: &str) -> Result<()> {
        let error = format!("-ERR {}\r\n", msg);
        self.writer.write_all(error.as_bytes()).await?;
        self.writer.flush().await?;
        Ok(())
    }
}
