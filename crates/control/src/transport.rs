//! Transports: newline-delimited JSON over stdin/stdout or a localhost TCP port.
//!
//! The game state lives on one thread. Transports therefore never call handlers themselves:
//! they hand each line to the game thread through a channel ([`Inbox`]) and send the answer
//! back on the connection it came from. The game loop drains the inbox when it suits it
//! (headless: blocking; client: once per frame).

use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use crate::router::Router;

/// One line from a caller, with the way back.
pub struct Message {
    pub line: String,
    reply: Sender<String>,
}

impl Message {
    /// Sends the answer line. A caller that already hung up is ignored.
    pub fn reply(&self, line: String) {
        let _ = self.reply.send(line);
    }
}

/// Lines from all transports, read by the game thread.
pub struct Inbox {
    sender: Option<Sender<Message>>,
    receiver: Receiver<Message>,
}

impl Default for Inbox {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender: Some(sender),
            receiver,
        }
    }
}

impl Inbox {
    pub fn new() -> Self {
        Self::default()
    }

    /// Handles every waiting message without blocking. Returns how many were handled.
    pub fn drain<C>(&self, router: &Router<C>, ctx: &mut C) -> usize {
        let mut handled = 0;
        while let Ok(message) = self.receiver.try_recv() {
            dispatch(router, ctx, message);
            handled += 1;
        }
        handled
    }

    /// Waits up to `timeout` for one message and handles it. Returns `false` on timeout.
    /// Fails when every transport has closed (stdin at end of input, no port open).
    pub fn wait_one<C>(
        &self,
        router: &Router<C>,
        ctx: &mut C,
        timeout: Duration,
    ) -> Result<bool, Closed> {
        match self.receiver.recv_timeout(timeout) {
            Ok(message) => {
                dispatch(router, ctx, message);
                Ok(true)
            }
            Err(RecvTimeoutError::Timeout) => Ok(false),
            Err(RecvTimeoutError::Disconnected) => Err(Closed),
        }
    }

    /// Reads requests from stdin and writes answers to stdout, one JSON value per line.
    /// stdout carries only JSON-RPC; logs go to files and stderr.
    pub fn attach_stdio(&self) {
        self.attach_reader(io::stdin(), io::stdout());
    }

    /// Like [`Inbox::attach_stdio`] for any reader and writer (used by tests).
    pub fn attach_reader<R, W>(&self, reader: R, writer: W)
    where
        R: io::Read + Send + 'static,
        W: Write + Send + 'static,
    {
        spawn_connection(self.sender(), reader, writer, "stdio");
    }

    /// Opens the control port on 127.0.0.1 only. Port 0 picks a free port.
    pub fn listen(&self, port: u16) -> io::Result<SocketAddr> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let addr = listener.local_addr()?;
        let sender = self.sender();
        thread::Builder::new()
            .name("control-accept".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    let Ok(stream) = stream else { continue };
                    if let Err(err) = accept(&sender, stream) {
                        tracing::warn!(system = "rpc", error = %err, "control connection failed");
                    }
                }
            })?;
        tracing::info!(system = "rpc", %addr, "control port open");
        Ok(addr)
    }

    /// Drops the inbox's own sender so that [`Inbox::wait_one`] reports [`Closed`] once all
    /// transports are gone. Call after attaching the transports; attaching afterwards panics.
    pub fn seal(&mut self) {
        self.sender = None;
    }

    fn sender(&self) -> Sender<Message> {
        self.sender
            .clone()
            .expect("transport attached to a sealed inbox")
    }
}

/// All transports have closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closed;

fn dispatch<C>(router: &Router<C>, ctx: &mut C, message: Message) {
    if let Some(answer) = router.handle_line(ctx, &message.line) {
        message.reply(answer);
    }
}

fn accept(sender: &Sender<Message>, stream: TcpStream) -> io::Result<()> {
    let peer = stream.peer_addr()?;
    if !peer.ip().is_loopback() {
        // Cannot happen with a loopback bind, but the rule is enforced here as well.
        tracing::error!(system = "rpc", code = "E-RPC-0006", %peer, "control connection refused");
        return Ok(());
    }
    stream.set_nodelay(true)?;
    let reader = stream.try_clone()?;
    tracing::info!(system = "rpc", %peer, "control client connected");
    spawn_connection(sender.clone(), reader, stream, "tcp");
    Ok(())
}

/// Starts a reader thread (lines in) and a writer thread (answers out) for one connection.
fn spawn_connection<R, W>(sender: Sender<Message>, reader: R, mut writer: W, kind: &'static str)
where
    R: io::Read + Send + 'static,
    W: Write + Send + 'static,
{
    let (reply_tx, reply_rx) = mpsc::channel::<String>();
    let spawned = thread::Builder::new()
        .name(format!("control-{kind}-write"))
        .spawn(move || {
            for line in reply_rx {
                if writer
                    .write_all(line.as_bytes())
                    .and_then(|()| writer.write_all(b"\n"))
                    .and_then(|()| writer.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
    if spawned.is_err() {
        return;
    }
    let _ = thread::Builder::new()
        .name(format!("control-{kind}-read"))
        .spawn(move || {
            for line in BufReader::new(reader).lines() {
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                if sender
                    .send(Message {
                        line,
                        reply: reply_tx.clone(),
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Client;
    use crate::rpc::Request;
    use serde_json::json;
    use std::io::Cursor;
    use std::sync::{Arc, Mutex};

    fn counter_router() -> Router<u64> {
        let mut router = Router::new();
        router.raw("count.inc", "Increment.", |count: &mut u64, _| {
            *count += 1;
            Ok(json!(*count))
        });
        router
    }

    #[derive(Clone, Default)]
    struct SharedBuf(Arc<Mutex<Vec<u8>>>);

    impl Write for SharedBuf {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn stdio_answers_in_order_and_closes() {
        let mut inbox = Inbox::new();
        let mut input = String::new();
        for id in 1..=3 {
            input +=
                &serde_json::to_string(&Request::new(id, "count.inc", serde_json::Value::Null))
                    .unwrap();
            input += "\n";
        }
        let out = SharedBuf::default();
        inbox.attach_reader(Cursor::new(input), out.clone());
        inbox.seal();
        let router = counter_router();
        let mut count = 0;
        while inbox.wait_one(&router, &mut count, Duration::from_secs(5)) != Err(Closed) {}
        assert_eq!(count, 3);
        // The writer thread may still be flushing; wait for all three lines.
        for _ in 0..100 {
            if String::from_utf8(out.0.lock().unwrap().clone())
                .unwrap()
                .lines()
                .count()
                == 3
            {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
        assert_eq!(
            text.lines().last().unwrap(),
            r#"{"jsonrpc":"2.0","result":3,"id":3}"#
        );
    }

    #[test]
    fn tcp_port_serves_several_clients() {
        let inbox = Inbox::new();
        let addr = inbox.listen(0).unwrap();
        assert!(addr.ip().is_loopback());
        let game = thread::spawn(move || {
            let router = counter_router();
            let mut count = 0;
            while count < 4 {
                inbox
                    .wait_one(&router, &mut count, Duration::from_secs(5))
                    .unwrap();
            }
            count
        });
        let mut a = Client::connect(addr).unwrap();
        let mut b = Client::connect(addr).unwrap();
        assert_eq!(a.call("count.inc", json!(null)).unwrap(), 1);
        assert_eq!(b.call("count.inc", json!(null)).unwrap(), 2);
        assert_eq!(a.call("count.inc", json!(null)).unwrap(), 3);
        let err = b.call("nope", json!(null)).unwrap_err();
        assert_eq!(err.to_string(), "E-RPC-0003: unknown method nope");
        assert_eq!(b.call("count.inc", json!(null)).unwrap(), 4);
        assert_eq!(game.join().unwrap(), 4);
    }
}
