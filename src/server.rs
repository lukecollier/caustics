use anyhow::*;
use bytes::{Buf, BufMut, BytesMut};
use futures::future;
use futures::lock::Mutex;
use polling::*;
use smol::future::yield_now;
use smol::io::{AsyncReadExt, AsyncWriteExt};
use smol::{Async, LocalExecutor};
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroUsize;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::RuntimeMetrics;

use stillwater::prelude::*;

#[derive(Clone)]
struct Path {}

#[derive(Clone)]
struct Route {
    path: Path,
}

#[derive(Clone, Default)]
struct Router {
    paths: Vec<Path>,
}

pub struct Server {
    router: Router,
}

#[derive(Clone)]
pub struct ServerEnv {
    events: Arc<Mutex<Events>>,
    poller: Arc<Mutex<Poller>>,
}

impl Server {
    // fn poll_events() -> BoxedEffect<(), anyhow::Error, ServerEnv> {
    //     stillwater::from_async(move |env: &ServerEnv| {
    //         let shutdown = env.shutdown.clone();
    //         let events = env.events.clone();
    //         let poller = env.poller.clone();
    //         async move {
    //             let should_shutdown = shutdown.read().await;
    //             println!("reading");
    //             let mut events = events.lock().await;
    //             events.clear();
    //             let poller = poller.lock().await;
    //             poller.wait(&mut events, Some(Duration::from_secs(1)));
    //             println!("events found / timedout");
    //             return Ok(*should_shutdown);
    //         }
    //     })
    //     .and_then(|shutting_down| {
    //         if shutting_down {
    //             pure(()).boxed()
    //         } else {
    //             Self::poll_events().map(|_| ()).boxed()
    //         }
    //     })
    //     .boxed()
    // }

    pub fn new() -> Result<Self> {
        Ok(Self {
            router: Router::default(),
        })
    }

    fn smol_polling(&self, executor: LocalExecutor<'static>) -> Result<()> {
        let socket =
            std::net::TcpListener::bind(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 8080))?;
        socket.set_nonblocking(true)?;

        let socket_poller: Poller = Poller::new()?;
        let readable: Event = Event::new(0, true, false);
        unsafe {
            socket_poller.add(&socket, readable)?;
        }
        let mut events = Events::with_capacity(NonZeroUsize::new(6000).unwrap());
        let mut connections = HashMap::new();
        let mut next_key = 0;
        let body = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nHello";
        loop {
            println!("connections: {}", connections.len());
            events.clear();
            socket_poller.wait(&mut events, None)?;
            println!("events read: {}", events.len());
            for event in events.iter() {
                if event.key != 0 && event.is_interrupt() {
                    if let Some((_, _, tcp_stream, _)) = connections.remove(&event.key) {
                        socket_poller.delete(&tcp_stream)?;
                    }
                    eprintln!("connection either interrupted or disconnected");
                }
                match event.key {
                    0 => {
                        let (tcp_stream, _addr) = socket.accept()?;
                        tcp_stream.set_nonblocking(true)?;
                        next_key += 1;
                        unsafe {
                            socket_poller.add(&tcp_stream, Event::new(next_key, true, true))?;
                        }
                        let buf = [0u8; 8192];
                        connections.insert(next_key, (buf, 0_usize, tcp_stream, false));

                        socket_poller.modify(&socket, Event::new(0, true, false))?;
                    }
                    key if event.readable => {
                        let Some((buf, start_at, tcp_stream, completed)) =
                            connections.get_mut(&event.key)
                        else {
                            panic!("connection not found");
                        };
                        if *completed {
                            continue;
                        }
                        let mut headers = [httparse::EMPTY_HEADER; 16];
                        let mut request = httparse::Request::new(&mut headers);
                        let read = match tcp_stream.read(&mut buf[*start_at..]) {
                            Result::Ok(result) => result,
                            Result::Err(err) if err.kind() == ErrorKind::ConnectionReset => {
                                if let Some((_, _, tcp_stream, _)) = connections.remove(&event.key)
                                {
                                    socket_poller.delete(&tcp_stream)?;
                                }
                                eprintln!("connection reset");
                                continue;
                            }
                            Result::Err(err) => {
                                panic!("{err:?}");
                            }
                        };
                        if read == 0 {
                            if let Some((_, _, tcp_stream, _)) = connections.remove(&event.key) {
                                socket_poller.delete(&tcp_stream)?;
                            }
                            continue;
                        }
                        let parsed = request.parse(buf)?;
                        match parsed {
                            httparse::Status::Complete(_) => {
                                *completed = true;
                            }
                            httparse::Status::Partial => {}
                        }
                        *start_at += read;
                        socket_poller.modify(&tcp_stream, Event::new(event.key, true, true))?;
                    }
                    key if event.writable => {
                        let Some((buf, start_at, tcp_stream, completed)) =
                            connections.get_mut(&event.key)
                        else {
                            panic!("connection not found");
                        };
                        // if we've finished parsing
                        if *completed {
                            match tcp_stream.write_all(body) {
                                Result::Ok(result) => result,
                                Result::Err(err) if err.kind() == ErrorKind::ConnectionReset => {
                                    if let Some((_, _, tcp_stream, _)) =
                                        connections.remove(&event.key)
                                    {
                                        socket_poller.delete(&tcp_stream)?;
                                    }
                                    eprintln!("connection reset");
                                    continue;
                                }
                                Result::Err(err) => {
                                    panic!("{err:?}");
                                }
                            };
                            *completed = false;
                            *buf = [0u8; 8192];
                            *start_at = 0;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    async fn tokio_poll(&self) -> Result<()> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        println!("You can connect to the server using `nc`:");
        println!(" $ nc 127.0.0.1 8080");

        let socket =
            tokio::net::TcpListener::bind(SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 8080))
                .await?;

        let body = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nHello";
        loop {
            let (mut stream, _socket_addr) = socket.accept().await?;
            let _ = tokio::spawn(async move {
                loop {
                    let mut buf = BytesMut::with_capacity(8192);
                    let rb = stream.read_buf(&mut buf).await?;
                    let mut should_close = rb == 0;
                    let mut headers = [httparse::EMPTY_HEADER; 16];
                    let mut req = httparse::Request::new(&mut headers);
                    let status = req.parse(&buf)?;
                    match status {
                        httparse::Status::Complete(idx) => {
                            if let Some(request_body) = buf.get(idx..buf.len()) {
                                let request_body_str = str::from_utf8(request_body)?;
                                println!("req: {req:?}\nbody: {request_body_str}");
                            } else {
                                println!("{idx}");
                            };
                        }
                        httparse::Status::Partial => {}
                    };

                    for header in req.headers {
                        if header.name == "Connection" && header.value == b"close" {
                            println!("Connection sent close");
                            should_close = true;
                            break;
                        }
                    }

                    stream.write_all(body).await?;
                    if should_close {
                        return Ok(());
                    }
                }
            });
        }
    }

    pub fn run_smol(
        &mut self,
        executor: LocalExecutor<'static>,
    ) -> impl Effect<Output = ExitCode, Error = anyhow::Error, Env = ServerEnv> {
        self.smol_polling(executor).unwrap();
        // do we need an executor or can we wrap everytthing in effect?!??!?!?!?!
        // from_async(move |_: &ServerEnv| async {})
        pure(ExitCode::SUCCESS)
    }

    /// Creates an effect for running the server
    /// todo: wrap everything in our snazzy effect
    pub async fn run(
        &mut self,
    ) -> impl Effect<Output = ExitCode, Error = anyhow::Error, Env = ServerEnv> {
        self.tokio_poll().await.unwrap();
        // do we need an executor or can we wrap everytthing in effect?!??!?!?!?!
        // from_async(move |_: &ServerEnv| async {})
        pure(ExitCode::SUCCESS)
    }

    /// Add's a get request to our server
    pub fn get(&mut self) -> &mut Self {
        self
    }
}
