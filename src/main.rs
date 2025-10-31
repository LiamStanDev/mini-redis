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

                        println!("received: {}", String::from_utf8_lossy(&buf[..read_len]));

                        let (data, _) = parse_resp(&buf);

                        match data {
                            Resp::Arrays(arr) => {
                                if !arr.is_empty() {
                                    if let Resp::BulkString(cmd) = &arr[0] {
                                        if cmd.to_uppercase() == "PING" {
                                            let response = b"+PONG\r\n";
                                            stream.write_all(response).await.unwrap();
                                        } else if cmd.to_uppercase() == "ECHO" && arr.len() == 2 {
                                            if let Resp::BulkString(msg) = &arr[1] {
                                                let response = format!("+{}\r\n", msg);
                                                stream
                                                    .write_all(response.as_bytes())
                                                    .await
                                                    .unwrap();
                                            } else {
                                                println!("invalid command format");
                                            }
                                        } else {
                                            let response = b"-ERR unknown command\r\n";
                                            stream.write_all(response).await.unwrap();
                                        }
                                    } else {
                                        println!("invalid command format");
                                    }
                                }
                            }
                            _ => {
                                let response = b"+PONG\r\n";
                                stream.write_all(response).await.unwrap();
                            }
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

enum Resp {
    BulkString(String),
    Arrays(Vec<Resp>),
}

fn parse_resp(buf: &[u8]) -> (Resp, usize) {
    if buf[0] == b'$' {
        // Bulk String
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
    } else if buf[0] == b'*' {
        // Array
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
            let (elem, consumed) = parse_resp(&buf[i..]);
            v.push(elem);
            i += consumed;
        }

        (Resp::Arrays(v), i)
    } else {
        panic!("unknown RESP type");
    }
}
