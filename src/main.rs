#![allow(unused_imports)]

mod connection;
mod error;
mod protocol;
mod storage;

use error::Result;
use protocol::{Command, Resp};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use storage::Storage;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tracing::{debug, error, info};

use crate::connection::Connection;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let listener = TcpListener::bind("127.0.0.1:6379").await.unwrap();

    let storage = Arc::new(Mutex::new(Storage::new()));

    info!("Redis server listening on 127.0.0.1:6379");

    loop {
        let stream = listener.accept().await;

        let storage = Arc::clone(&storage);
        tokio::spawn(async move {
            match stream {
                Ok((stream, addr)) => {
                    debug!("accepted new connection from {}", addr);
                    let conn = Connection::new(stream);
                    if let Err(e) = handle_connection(conn, storage).await {
                        error!("error handling connection: {e}");
                    }
                    debug!("closed connection from {}", addr);
                }
                Err(e) => {
                    error!("error accepting connection: {}", e);
                }
            }
        });
    }
}

async fn handle_connection(mut conn: Connection, storage: Arc<Mutex<Storage>>) -> Result<()> {
    loop {
        let frame = match conn.read_frame().await? {
            Some(frame) => frame,
            None => return Ok(()),
        };

        match Command::from_frame(&frame) {
            Ok(cmd) => match cmd {
                Command::Ping => {
                    conn.write_frame(&Resp::SimpleString("PONG".to_string()))
                        .await?;
                }
                Command::Echo(msg) => {
                    conn.write_frame(&Resp::SimpleString(msg)).await?;
                }
                Command::Set(key, val, opts) => {
                    let mut storage = storage.lock().await;
                    let expiry = opts.px.map(Duration::from_millis);
                    storage.set(&key, &val, expiry);
                    conn.write_frame(&Resp::SimpleString("OK".to_string()))
                        .await?;
                }
                Command::Get(key) => match storage.lock().await.get(&key) {
                    Some(val) => {
                        conn.write_frame(&Resp::BulkString(val.to_string())).await?;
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
