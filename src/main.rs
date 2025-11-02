mod connection;
mod error;
mod protocol;
mod storage;

use crate::connection::Connection;
use bytes::Bytes;
use error::Result;
use protocol::{Command, Resp};
use std::sync::Arc;
use std::time::Duration;
use storage::Storage;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tracing::{debug, error, info};

const MAX_CONNECTIONS: usize = 128;

static CONN_PERMITS: Semaphore = Semaphore::const_new(MAX_CONNECTIONS);

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let listener = TcpListener::bind("127.0.0.1:6379")
        .await
        .expect("failed to bind to address");

    let storage = Arc::new(Storage::new());

    info!("Redis server listening on 127.0.0.1:6379");

    {
        let storage = Arc::clone(&storage);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            loop {
                interval.tick().await;
                storage.cleanup_expired().await;
            }
        });
    }

    loop {
        let permit = CONN_PERMITS.acquire().await.unwrap();

        let (stream, addr) = match listener.accept().await {
            Ok(connection) => connection,
            Err(e) => {
                error!("error accepting connection: {}", e);
                continue;
            }
        };

        let storage = Arc::clone(&storage);
        tokio::spawn(async move {
            let _permit = permit;
            debug!("accepted new connection from {}", addr);
            let conn = Connection::new(stream);
            if let Err(e) = handle_connection(conn, storage).await {
                error!("error handling connection: {e}");
            }
            debug!("closed connection from {}", addr);
        });
    }
}

async fn handle_connection(mut conn: Connection, storage: Arc<Storage>) -> Result<()> {
    loop {
        let frame = match conn.read_frame().await? {
            Some(frame) => frame,
            None => return Ok(()),
        };

        match Command::from_frame(&frame) {
            Ok(cmd) => match cmd {
                Command::Ping => {
                    conn.write_frame(&Resp::SimpleString(Bytes::from("PONG")))
                        .await?;
                }
                Command::Echo(msg) => {
                    conn.write_frame(&Resp::SimpleString(Bytes::from(msg)))
                        .await?;
                }
                Command::Set(key, val, opts) => {
                    let expiry = opts.px.map(Duration::from_millis);
                    storage.set(&key, &val, expiry).await;
                    conn.write_frame(&Resp::SimpleString(Bytes::from("OK")))
                        .await?;
                }
                Command::Get(key) => match storage.get(&key).await {
                    Some(val) => {
                        conn.write_frame(&Resp::BulkString(Bytes::from(val.to_string())))
                            .await?;
                    }
                    None => {
                        conn.write_frame(&Resp::Null).await?;
                    }
                },
            },
            Err(e) => {
                conn.write_error(&e.to_string()).await?;
            }
        }
    }
}
