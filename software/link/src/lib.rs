//! Shared, bounded wire protocols. Socket ownership stays with the platform.
#![no_std]
extern crate alloc;

mod discovery;
pub mod http;
pub mod mqtt;

use alloc::string::String;

#[derive(Default, Clone)]
pub struct Broker {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    /// DER trust anchor, empty only for explicitly selected plaintext networks.
    pub ca: alloc::vec::Vec<u8>,
}
impl Broker {
    pub fn valid(&self) -> bool {
        self.host.len() <= 128
            && self
                .host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
            && self.port != 0
            && self.ca.len() <= 2048
            && self.username.len() <= 80
            && self.password.len() <= 128
            && !self.username.contains('\0')
            && (!self.username.is_empty() || self.password.is_empty())
    }
}
