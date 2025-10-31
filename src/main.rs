#![allow(unused_imports)]
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let listener = TcpListener::bind("127.0.0.1:6379").await.unwrap();

    loop {
        let stream = listener.accept().await;

        tokio::spawn(async move {
            match stream {
                Ok((mut stream, _)) => {
                    println!("accepted new connection");
                    let mut buf = [0; 512];
                    loop {
                        let read_len = stream.read(&mut buf).await.unwrap();
                        if read_len == 0 {
                            break;
                        }

                        if stream.write_all(b"+PONG\r\n").await.is_err() {
                            println!("write message back occured error");
                        }
                    }
                }
                Err(e) => {
                    println!("error: {e}");
                }
            }

            println!("closed connection")
        });
    }
}
