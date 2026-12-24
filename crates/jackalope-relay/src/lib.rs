//! The client and host ends of the Jackalope relay protocol, shared by the desktop app
//! and the phone companion. `apps/relay/README.md` is the specification;
//! `packages/contracts/test/relay-vectors.json` holds the known answers the tests here
//! reproduce. Keys, tokens, pairing codes and decrypted payloads are never logged.

pub mod client;
pub mod host;
pub mod noise;
pub mod proto;
mod socket;

pub use client::{ClientError, ClientOptions, RelayClient};
pub use host::{host, HostControl, HostOptions, HostReply, HostRequest, HostState, Outcome};
pub use proto::{relay_base, HostKeys, RelayError, RelayOffer, ResponseEnvelope};

#[cfg(test)]
mod vectors;
