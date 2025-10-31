#![allow(unused_imports)]

mod error;
mod protocol;

use protocol::{Command, Resp};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[tokio::main]
async fn main() {
    let listener = TcpListener::bind("127.0.0.1:6379").await.unwrap();

    println!("Redis server listening on 127.0.0.1:6379");

    loop {
        let stream = listener.accept().await;

        tokio::spawn(async move {
            match stream {
                Ok((stream, addr)) => {
                    println!("accepted new connection from {}", addr);
                    if let Err(e) = handle_connection(stream).await {
                        eprintln!("error handling connection: {e}");
                    }
                    println!("closed connection from {}", addr);
                }
                Err(e) => {
                    println!("error accepting connection: {}", e);
                }
            }

            println!("closed connection")
        });
    }
}

async fn handle_connection(mut stream: TcpStream) -> anyhow::Result<()> {
    loop {
        let mut buf = [0; 512];
        let read_len = stream.read(&mut buf).await?;
        if read_len == 0 {
            return Ok(());
        }

        println!("received: {}", String::from_utf8_lossy(&buf[..read_len]));

        let data = Resp::parse(&buf[..read_len]);

        match data.parse_command() {
            Ok(cmd) => match cmd {
                Command::Ping => {
                    let response = b"+PONG\r\n";
                    stream.write_all(response).await?;
                }
                Command::Echo(msg) => {
                    let response = format!("+{}\r\n", msg);
                    stream.write_all(response.as_bytes()).await.unwrap();
                }
            },
            Err(e) => {
                let error_response = format!("-ERR parse error: {}\r\n", e);
                stream.write_all(error_response.as_bytes()).await?;
            }
        }
    }
}
