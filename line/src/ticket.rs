//! What a phone needs to know to call a PC, written so that it fits into the address of a web page.

use base64::engine::general_purpose::URL_SAFE_NO_PAD as TEXT;
use base64::Engine;
use iroh::{EndpointAddr, PublicKey, RelayUrl, TransportAddr};
use std::fmt;
use std::net::SocketAddr;
use std::str::FromStr;

/// The first letter, in case a later ticket says something else.
const KIND: &str = "1";
/// A picture with much in it is hard to scan.
const MOST_ADDRESSES: usize = 2;

/// Where a PC can be found. Its name never changes; the rest is where it was last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place(pub(crate) EndpointAddr);

/// What the picture says: where the PC is, and the code that lets one new phone in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub place: Place,
    pub code: String,
}

impl Place {
    /// The name of the PC on the line.
    pub fn name(&self) -> String {
        self.0.id.to_string()
    }
}

impl fmt::Display for Place {
    /// `name~meeting point~address,address`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let point = self.0.relay_urls().next().map(|u| u.to_string()).unwrap_or_default();
        let point = point.trim_start_matches("https://").trim_end_matches('/');
        // those of the home network come first: outside, the two find each other through the meeting point
        let mut near: Vec<&SocketAddr> = self.0.ip_addrs().filter(|a| a.is_ipv4()).collect();
        near.sort_by_key(|a| !matches!(a, SocketAddr::V4(a) if a.ip().is_private()));
        let near: Vec<String> = near.iter().take(MOST_ADDRESSES).map(|a| a.to_string()).collect();
        write!(f, "{}~{point}~{}", TEXT.encode(self.0.id.as_bytes()), near.join(","))
    }
}

impl FromStr for Place {
    type Err = ();
    fn from_str(text: &str) -> Result<Self, ()> {
        let mut parts = text.split('~');
        let (Some(name), Some(point), Some(near), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return Err(()) };
        let name: [u8; 32] = TEXT.decode(name).map_err(drop)?.try_into().map_err(drop)?;
        let mut place = EndpointAddr::new(PublicKey::from_bytes(&name).map_err(drop)?);
        if !point.is_empty() {
            let full = if point.contains("://") { point.into() } else { format!("https://{point}/") };
            place = place.with_relay_url(full.parse::<RelayUrl>().map_err(drop)?);
        }
        let near = near.split(',').filter(|a| !a.is_empty()).map(|a| a.parse().map(TransportAddr::Ip)).collect::<Result<Vec<_>, _>>().map_err(drop)?;
        Ok(Place(place.with_addrs(near)))
    }
}

impl fmt::Display for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{KIND}~{}~{}", self.code, self.place)
    }
}

impl FromStr for Ticket {
    type Err = ();
    /// Takes the ticket alone, or the whole address of a web page that ends with it.
    fn from_str(text: &str) -> Result<Self, ()> {
        let text = text.trim();
        let text = text.rsplit_once('#').map_or(text, |(_, end)| end);
        let (kind, rest) = text.split_once('~').ok_or(())?;
        let (code, place) = rest.split_once('~').ok_or(())?;
        let plain = !code.is_empty() && code.len() <= 64 && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if kind != KIND || !plain {
            return Err(());
        }
        Ok(Ticket { place: place.parse()?, code: code.into() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::SecretKey;

    fn place() -> EndpointAddr {
        EndpointAddr::new(SecretKey::from_bytes(&[7; 32]).public()).with_relay_url("https://euc1-1.relay.n0.iroh.link./".parse().unwrap())
    }

    #[test]
    fn a_ticket_comes_back_from_an_address() {
        let at = place().with_ip_addr("192.168.1.20:50123".parse().unwrap()).with_ip_addr("10.0.0.4:50123".parse().unwrap());
        let ticket = Ticket { place: Place(at), code: "abc-_9".into() };
        let page = format!("https://github.com/Lino-Roumat/prometheus/releases/latest/download/Prometheus.apk#{ticket}");
        assert_eq!(page.parse::<Ticket>(), Ok(ticket.clone()));
        assert_eq!(format!(" {ticket}\n").parse::<Ticket>(), Ok(ticket));
        let alone = Place(EndpointAddr::new(place().id));
        assert_eq!(alone.to_string().parse::<Place>(), Ok(alone));
    }

    #[test]
    fn the_home_network_goes_first_and_the_rest_stays_short() {
        let many = ["81.2.3.4:1", "[2001:db8::1]:1", "192.168.1.20:1", "172.17.0.1:1"].iter().fold(place(), |p, a| p.with_ip_addr(a.parse().unwrap()));
        let text = Place(many).to_string();
        assert!(text.ends_with("~euc1-1.relay.n0.iroh.link.~172.17.0.1:1,192.168.1.20:1"), "{text}");
    }

    #[test]
    fn other_codes_are_refused() {
        let good = Ticket { place: Place(place()), code: "abc".into() }.to_string();
        for bad in ["", "https://example.com", "WIFI:S:home;T:WPA;P:secret;;", "1~abc", "1~~x~~", "https://example.com/#pair=abc", &good.replacen('1', "2", 1), &good.replace("abc", "a b"), &format!("{good}~more"), &good[..40]] {
            assert_eq!(bad.parse::<Ticket>(), Err(()), "{bad}");
        }
    }
}
