#![allow(unused_imports)]
use std::io::{Read, Write};
use std::net::TcpListener;

fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!");

    // Uncomment the code below to pass the first stage

    let listener = TcpListener::bind("127.0.0.1:6379").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                println!("accepted new connection");
                let mut buf = [0; 512];
                loop {
                    let read_len = stream.read(&mut buf).unwrap();
                    if read_len == 0 {
                        break;
                    }

                    if stream.write_all(b"+PONG\r\n").is_err() {
                        break;
                    }
                }

                println!("closed connection")
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }
}
