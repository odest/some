//! The networks this device is on, as far as others can be there too.

use std::net::Ipv4Addr;

use if_addrs::get_if_addrs;
use localsend::util::interface::InterfaceFilter;

/// How the names of networks start that nobody nearby is on: a phone's mobile data, a VPN, and what
/// only exists inside the device.
const APART: [&str; 9] = [
    "rmnet", "v4-rmnet", "ccmni", "pdp", "wwan", "clat", "ppp", "tun", "dummy",
];
/// How many networks are asked address by address, as in LocalSend
const ASKED: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Networks {
    /// The addresses of this device, sorted
    pub ours: Vec<Ipv4Addr>,
    /// Its addresses on networks nobody nearby is on
    apart: Vec<String>,
}

impl Networks {
    pub fn now() -> Self {
        let interfaces = get_if_addrs().unwrap_or_else(|error| {
            log::warn!("couldn't list the networks: {error}");
            Vec::new()
        });
        let mut networks = Self::default();
        for interface in interfaces {
            // One that is off can keep the address it had.
            if interface.is_loopback() || !interface.is_oper_up() {
                continue;
            }
            let address = interface.ip();
            if APART.iter().any(|name| interface.name.starts_with(name)) {
                networks.apart.push(address.to_string());
            } else if let std::net::IpAddr::V4(address) = address {
                networks.ours.push(address);
            }
        }
        networks.ours.sort_unstable();
        networks.apart.sort_unstable();
        networks
    }

    pub fn filter(&self) -> InterfaceFilter {
        InterfaceFilter {
            whitelist: None,
            blacklist: Some(self.apart.clone()),
        }
    }

    /// Our addresses, those first that others are most likely to reach: the ones at home or at work,
    /// where a router gives them. What virtual machines are on comes after them.
    pub fn likely_first(&self) -> Vec<Ipv4Addr> {
        let mut ours = self.ours.clone();
        ours.sort_by_key(|address| match address.octets()[0] {
            192 if address.is_private() => 0,
            10 => 1,
            _ if address.is_private() => 2,
            _ => 3,
        });
        ours
    }

    /// Our addresses on the networks that can be asked address by address.
    pub fn to_ask(&self) -> Vec<Ipv4Addr> {
        let mut ours = self.likely_first();
        ours.retain(Ipv4Addr::is_private);
        ours.truncate(ASKED);
        ours
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_is_asked_first_and_the_internet_never() {
        let address = |text: &str| text.parse::<Ipv4Addr>().unwrap();
        let networks = Networks {
            ours: ["8.8.8.8", "10.0.0.2", "172.20.0.1", "192.168.1.5"]
                .map(address)
                .to_vec(),
            apart: Vec::new(),
        };
        let asked = ["192.168.1.5", "10.0.0.2", "172.20.0.1"].map(address);
        assert_eq!(networks.to_ask(), asked);
        assert_eq!(networks.likely_first()[..3], asked);
        assert_eq!(networks.likely_first().len(), 4);
    }
}
