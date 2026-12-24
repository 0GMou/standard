//! IP networks.

use std::net::IpAddr;

#[derive(Clone, Copy, Debug)]
pub struct Network {
    address: u128,
    prefix: u32,
    /// Bits of an address: 32 or 128.
    width: u32,
}

impl Network {
    /// Reads a network such as `10.20.30.0/24`, whose host bits must be zero.
    pub fn parse(text: &str) -> Option<Self> {
        let (address, prefix) = text.split_once('/')?;
        let (address, width) = bits(address)?;
        let prefix = prefix.parse().ok().filter(|prefix| *prefix <= width)?;
        let network = Network {
            address,
            prefix,
            width,
        };
        (network.first() == address).then_some(network)
    }

    fn first(self) -> u128 {
        let host = self.width - self.prefix;
        self.address
            .checked_shr(host)
            .unwrap_or(0)
            .checked_shl(host)
            .unwrap_or(0)
    }

    /// Whether a machine can use the address. The first and last of an IPv4 network are reserved.
    pub fn admits(self, address: &str) -> bool {
        bits(address).is_some_and(|(address, width)| {
            width == self.width
                && address > self.address
                && address - self.address <= self.last_host()
        })
    }

    /// Position of the last address that a machine can use.
    pub fn last_host(self) -> u128 {
        last_host(self.width, self.prefix)
    }

    /// Whether networks with this prefix fit inside.
    pub fn contains_prefix(self, prefix: u32) -> bool {
        (self.prefix..=self.width).contains(&prefix)
    }

    pub fn width(self) -> u32 {
        self.width
    }
}

/// Position of the last usable address in a network with this prefix.
pub fn last_host(width: u32, prefix: u32) -> u128 {
    let size = 1u128
        .checked_shl(width - prefix)
        .map_or(u128::MAX, |n| n - 1);
    if width == 32 {
        size.saturating_sub(1)
    } else {
        size
    }
}

fn bits(address: &str) -> Option<(u128, u32)> {
    match address.parse().ok()? {
        IpAddr::V4(address) => Some((u32::from(address).into(), 32)),
        IpAddr::V6(address) => Some((address.into(), 128)),
    }
}
