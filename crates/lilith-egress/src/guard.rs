//! Address guard: refuse every destination that is not plain public unicast.
//! Applied to IP literals before a request and to every DNS answer before connect.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// True when `ip` must never be contacted: private, loopback, link-local, CGNAT,
/// multicast, unspecified, broadcast, reserved, documentation, or a v6 wrapper of v4.
pub fn is_blocked(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => blocked_v4(v4),
        IpAddr::V6(v6) => blocked_v6(v6),
    }
}

fn in_v4(ip: Ipv4Addr, net: [u8; 4], bits: u32) -> bool {
    let mask = if bits == 0 {
        0
    } else {
        u32::MAX << (32 - bits)
    };
    (u32::from(ip) & mask) == (u32::from(Ipv4Addr::from(net)) & mask)
}

fn blocked_v4(ip: Ipv4Addr) -> bool {
    const NETS: &[([u8; 4], u32)] = &[
        ([0, 0, 0, 0], 8),       // "this network", unspecified
        ([10, 0, 0, 0], 8),      // private
        ([100, 64, 0, 0], 10),   // CGNAT
        ([127, 0, 0, 0], 8),     // loopback
        ([169, 254, 0, 0], 16),  // link-local (cloud metadata lives here)
        ([172, 16, 0, 0], 12),   // private
        ([192, 0, 0, 0], 24),    // IETF protocol assignments
        ([192, 0, 2, 0], 24),    // documentation
        ([192, 88, 99, 0], 24),  // 6to4 relay anycast
        ([192, 168, 0, 0], 16),  // private
        ([198, 18, 0, 0], 15),   // benchmarking
        ([198, 51, 100, 0], 24), // documentation
        ([203, 0, 113, 0], 24),  // documentation
        ([224, 0, 0, 0], 4),     // multicast
        ([240, 0, 0, 0], 4),     // reserved + broadcast
    ];
    NETS.iter().any(|&(net, bits)| in_v4(ip, net, bits))
}

fn in_v6(ip: Ipv6Addr, net: [u16; 8], bits: u32) -> bool {
    let mask = if bits == 0 {
        0
    } else {
        u128::MAX << (128 - bits)
    };
    (u128::from(ip) & mask) == (u128::from(Ipv6Addr::from(net)) & mask)
}

fn blocked_v6(ip: Ipv6Addr) -> bool {
    const NETS: &[([u16; 8], u32)] = &[
        ([0, 0, 0, 0, 0, 0, 0, 0], 128),         // unspecified
        ([0, 0, 0, 0, 0, 0, 0, 1], 128),         // loopback
        ([0, 0, 0, 0, 0, 0xffff, 0, 0], 96),     // v4-mapped
        ([0, 0, 0, 0, 0, 0, 0, 0], 96),          // v4-compatible (deprecated)
        ([0, 0, 0, 0, 0xffff, 0, 0, 0], 96),     // v4-translated (SIIT, RFC 2765)
        ([0x64, 0xff9b, 0, 0, 0, 0, 0, 0], 96),  // NAT64 well-known
        ([0x64, 0xff9b, 1, 0, 0, 0, 0, 0], 48),  // NAT64 local-use
        ([0x100, 0, 0, 0, 0, 0, 0, 0], 64),      // discard-only
        ([0x2001, 0, 0, 0, 0, 0, 0, 0], 23),     // IETF protocol assignments (Teredo etc.)
        ([0x2001, 0xdb8, 0, 0, 0, 0, 0, 0], 32), // documentation
        ([0x2002, 0, 0, 0, 0, 0, 0, 0], 16),     // 6to4 wraps arbitrary v4
        ([0x3fff, 0, 0, 0, 0, 0, 0, 0], 20),     // documentation (RFC 9637)
        ([0xfc00, 0, 0, 0, 0, 0, 0, 0], 7),      // unique local
        ([0xfe80, 0, 0, 0, 0, 0, 0, 0], 10),     // link-local
        ([0xfec0, 0, 0, 0, 0, 0, 0, 0], 10),     // site-local (deprecated)
        ([0xff00, 0, 0, 0, 0, 0, 0, 0], 8),      // multicast
    ];
    NETS.iter().any(|&(net, bits)| in_v6(ip, net, bits))
}

#[cfg(test)]
mod tests {
    use super::is_blocked;

    fn b(s: &str) -> bool {
        is_blocked(s.parse().expect("ip"))
    }

    #[test]
    fn private_and_special_ranges_blocked() {
        for s in [
            "127.0.0.1",
            "127.255.0.9",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.255",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::",
            "fc00::1",
            "fd12::1",
            "fe80::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:8.8.8.8",
            "64:ff9b::a00:1",
            "2002:a00:1::",
            "::ffff:0:a00:1",
            "::ffff:0:808:808",
            "3fff::1",
            "3fff:fff:ffff::1",
        ] {
            assert!(b(s), "{s} should be blocked");
        }
    }

    #[test]
    fn public_unicast_allowed() {
        for s in [
            "8.8.8.8",
            "1.1.1.1",
            "172.32.0.1",
            "100.128.0.1",
            "2606:4700::1111",
            "3fff:1000::1",
        ] {
            assert!(!b(s), "{s} should be allowed");
        }
    }
}
