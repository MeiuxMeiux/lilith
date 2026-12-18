//! Client addressing. The trusted-proxy rule ([`Proxies`]) lives once, in
//! `lilith_kernel::limits`, shared with the kernel rate limiter; it is re-exported here.

pub use lilith_kernel::limits::Proxies;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The subnet a client belongs to for the subnet bucket: IPv4 /24, IPv6 /48.
pub fn subnet_of(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V4(v4) => IpAddr::V4(Ipv4Addr::from(u32::from(v4) & 0xFFFF_FF00)),
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & !(u128::MAX >> 48))),
    }
}
