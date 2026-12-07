//! Caller side of the control interface, used by pp-cli, tests and bots.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::Value;

use crate::rpc::{Request, Response, RpcError};

/// Failure of a call: either the connection or the method itself.
#[derive(Debug)]
pub enum CallError {
    Io(io::Error),
    Rpc(RpcError),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::Io(err) => write!(f, "connection: {err}"),
            CallError::Rpc(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for CallError {}

impl From<io::Error> for CallError {
    fn from(err: io::Error) -> Self {
        CallError::Io(err)
    }
}

/// A synchronous JSON-RPC client over one line-based connection.
pub struct Client {
    reader: Box<dyn BufRead + Send>,
    writer: Box<dyn Write + Send>,
    child: Option<Child>,
    next_id: u64,
}

impl Client {
    /// Connects to a control port, e.g. `127.0.0.1:7878`.
    pub fn connect(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nodelay(true)?;
        let reader = BufReader::new(stream.try_clone()?);
        Ok(Self {
            reader: Box::new(reader),
            writer: Box::new(stream),
            child: None,
            next_id: 1,
        })
    }

    /// Starts a program (normally `pp-headless`) and talks to it over its stdin/stdout.
    pub fn spawn(mut command: Command) -> io::Result<Self> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let stdin: ChildStdin = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("no stdin"))?;
        let stdout: ChildStdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("no stdout"))?;
        Ok(Self {
            reader: Box::new(BufReader::new(stdout)),
            writer: Box::new(stdin),
            child: Some(child),
            next_id: 1,
        })
    }

    /// Calls a method and waits for its answer.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, CallError> {
        let id = self.next_id;
        self.next_id += 1;
        let mut line =
            serde_json::to_string(&Request::new(id, method, params)).map_err(io::Error::other)?;
        line.push('\n');
        self.writer.write_all(line.as_bytes())?;
        self.writer.flush()?;
        let response = self.read_response()?;
        if response.id != id {
            return Err(CallError::Io(io::Error::other(format!(
                "answer for id {} instead of {id}",
                response.id
            ))));
        }
        response.into_result().map_err(CallError::Rpc)
    }

    fn read_response(&mut self) -> io::Result<Response> {
        let mut line = String::new();
        loop {
            line.clear();
            if self.reader.read_line(&mut line)? == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "connection closed",
                ));
            }
            if !line.trim().is_empty() {
                return serde_json::from_str(&line).map_err(io::Error::other);
            }
        }
    }

    /// Closes stdin of a spawned program and waits for it to exit.
    pub fn close(mut self) -> io::Result<Option<std::process::ExitStatus>> {
        self.writer = Box::new(io::sink());
        match self.child.take() {
            Some(mut child) => child.wait().map(Some),
            None => Ok(None),
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
