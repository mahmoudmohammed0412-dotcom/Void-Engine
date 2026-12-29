//! Games for several computers. One player hosts and the others join, and scripts send texts.

mod frame;
#[allow(clippy::module_inception)]
mod network;
mod peer;
#[cfg(test)]
mod tests;

pub use network::{Network, NetworkEvent, NetworkState};
