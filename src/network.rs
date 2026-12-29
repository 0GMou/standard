//! IP networks.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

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
        // It reaches the machines as it is written, and not all of them would read `+24` or `024`.
        let is_plain = |size: &u32| *size <= width && size.to_string() == prefix;
        let prefix = prefix.parse().ok().filter(is_plain)?;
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

    /// Whether every computer keeps some of its addresses for itself or for a special use.
    pub fn is_reserved(self) -> bool {
        const RESERVED: [&str; 7] = [
            "0.0.0.0/8",
            "127.0.0.0/8",
            "169.254.0.0/16",
            "224.0.0.0/3",
            "::/8",
            "fe80::/10",
            "ff00::/8",
        ];
        let known = RESERVED.iter().filter_map(|text| Network::parse(text));
        known.into_iter().any(|known| self.overlaps(known))
    }

    /// Whether two networks have some address in common.
    pub fn overlaps(self, other: Network) -> bool {
        let prefix = self.prefix.min(other.prefix);
        let start = |network: Network| Network { prefix, ..network }.first();
        self.width == other.width && start(self) == start(other)
    }

    /// Whether a machine can use the address. The first and last of an IPv4 network are reserved.
    pub fn admits(self, address: &str) -> bool {
        bits(address).is_some_and(|(address, width)| {
            width == self.width
                && address > self.address
                && address - self.address <= self.last_host()
        })
    }

    /// Position of an address in the network that has it, among those with this prefix that fit inside.
    pub fn position(self, prefix: u32, address: &str) -> Option<u128> {
        let (address, width) = bits(address)?;
        let network = Network {
            address,
            prefix,
            width,
        };
        self.overlaps(network).then(|| address - network.first())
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

    pub fn prefix(self) -> u32 {
        self.prefix
    }

    /// How many networks with this prefix fit inside.
    pub fn subnets(self, prefix: u32) -> u128 {
        1u128.checked_shl(prefix - self.prefix).unwrap_or(u128::MAX)
    }

    /// One of the networks with this prefix that fit inside, by position from 0.
    pub fn subnet(self, prefix: u32, position: u128) -> Network {
        let offset = position.checked_shl(self.width - prefix).unwrap_or(0);
        Network {
            address: self.address + offset,
            prefix,
            width: self.width,
        }
    }

    /// Address in a position: in `10.1.2.0/24`, position 10 is `10.1.2.10`.
    pub fn address(self, position: u128) -> IpAddr {
        from_bits(self.address + position, self.width)
    }
}

impl fmt::Display for Network {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}/{}", self.address(0), self.prefix)
    }
}

fn from_bits(address: u128, width: u32) -> IpAddr {
    match width {
        32 => Ipv4Addr::from(address as u32).into(),
        _ => Ipv6Addr::from(address).into(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_has_its_position_in_a_part() {
        let pool = Network::parse("10.0.0.0/8").unwrap();
        for (prefix, address, position) in [
            (24, "10.3.2.7", Some(7)),
            (16, "10.3.2.7", Some(519)),
            (24, "11.3.2.7", None),
            (24, "fd00::7", None),
            (24, "seven", None),
        ] {
            assert_eq!(pool.position(prefix, address), position, "{address}");
        }
    }

    #[test]
    fn what_a_lab_cannot_have_is_known() {
        for (text, reserved) in [
            ("10.20.30.0/24", false),
            ("172.31.0.0/16", false),
            ("fd00:1::/64", false),
            ("203.0.113.0/24", false),
            ("8.0.0.0/7", false),
            ("0.0.0.0/0", true),
            ("126.0.0.0/7", true),
            ("168.0.0.0/7", true),
            ("239.1.0.0/16", true),
            ("::/0", true),
            ("::1/128", true),
            ("fe80::/64", true),
        ] {
            let network = Network::parse(text).unwrap();
            assert_eq!(network.is_reserved(), reserved, "{text}");
        }
    }

    #[test]
    fn the_size_of_a_network_is_written_in_one_way() {
        assert!(Network::parse("10.5.0.0/24").is_some());
        for size in ["+24", "024", "24 ", "33", "-1", ""] {
            let text = format!("10.5.0.0/{size}");
            assert!(Network::parse(&text).is_none(), "{text}");
        }
    }

    #[test]
    fn networks_and_addresses_are_found_by_position() {
        let pool = Network::parse("10.0.0.0/8").unwrap();
        assert_eq!(pool.subnets(24), 65_536);
        let network = pool.subnet(24, 258);
        assert_eq!(network.to_string(), "10.1.2.0/24");
        assert_eq!(network.address(10).to_string(), "10.1.2.10");

        let pool = Network::parse("fd00::/8").unwrap();
        let network = pool.subnet(64, 1);
        assert_eq!(network.to_string(), "fd00:0:0:1::/64");
        assert_eq!(network.address(1).to_string(), "fd00:0:0:1::1");
    }
}
