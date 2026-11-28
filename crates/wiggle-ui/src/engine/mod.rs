//! AI engine integration.
//!
//! The agent loop is opencode's, reached over ACP on a pipe. Nothing here
//! listens on a socket.

pub mod acp;
pub mod worker;
