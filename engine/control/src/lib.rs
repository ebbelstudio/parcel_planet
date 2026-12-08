//! Control interface of a game (engine crate, no game knowledge): JSON-RPC 2.0, one message per line, over stdin/stdout
//! (`pp-headless`) or a localhost port (`pp-client --control-port`, `pp-headless --control-port`).
//!
//! - [`rpc`]: message types and fixed error codes in `error.data.code`.
//! - [`router`]: method table on a host context.
//! - [`transport`]: stdio and TCP, both feeding one [`transport::Inbox`] on the game thread.
//! - [`events`]: subscriptions for `events.subscribe` and `events.poll`.
//! - [`methods`]: methods that every program mounts the same way (logs, errors, events).
//! - [`client`]: the caller side for pp-cli, tests and bots.

pub mod client;
pub mod events;
pub mod methods;
pub mod router;
pub mod rpc;
pub mod transport;

pub use client::{CallError, Client};
pub use events::EventFeed;
pub use router::Router;
pub use rpc::{Request, Response, RpcError};
pub use transport::Inbox;
