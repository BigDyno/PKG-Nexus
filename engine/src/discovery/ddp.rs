//! One interface-bound search. Only the UDP source selects a peer.
use super::*;
use std::collections::BTreeMap;
use tokio::net::UdpSocket;

const REQUEST: &[u8] = b"SRCH * HTTP/1.1\ndevice-discovery-protocol-version:00020020\n";
const MAX_BYTES: usize = 2048;
const MAX_PACKETS: usize = 64;
pub(super) const WINDOW: Duration = Duration::from_millis(1000);

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Console {
    pub ip: Ipv4Addr,
    pub availability: &'static str,
    pub hostname: Option<String>,
    pub app: Option<String>,
    #[serde(skip)]
    id: Option<String>,
    #[serde(skip)]
    system: Option<String>,
    title: Option<String>,
}

impl Console {
    pub(super) fn raw_hint(&self) -> bool {
        self.title.as_deref() == Some("ARIR00001")
    }
    pub(super) fn known(&self) -> bool {
        self.raw_hint() || self.title.as_deref() == Some("FLTZ00003")
    }
}

fn unsafe_text(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{061c}' | '\u{200e}'..='\u{200f}' |
            '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

fn parse(ip: Ipv4Addr, bytes: &[u8]) -> Option<Console> {
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let mut lines = std::str::from_utf8(bytes).ok()?.lines();
    let availability = match lines.next()?.to_ascii_lowercase().as_str() {
        "http/1.1 200 ok" => "Awake",
        "http/1.1 620 server standby" | "620 server standby * http/1.1" => "Standby",
        _ => return None,
    };
    let mut headers = BTreeMap::new();
    let mut ended = false;
    for line in lines {
        if line.is_empty() {
            ended = true;
            continue;
        }
        let (key, value) = line.split_once(':')?;
        let value = value.trim_matches(' ');
        if ended
            || headers.len() >= 24
            || key.is_empty()
            || key.len() > 48
            || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || value.is_empty()
            || value.len() > 128
            || value.chars().any(unsafe_text)
            || headers.insert(key.to_ascii_lowercase(), value).is_some()
        {
            return None;
        }
    }
    if headers.get("host-type")? != &"PS4"
        || headers.get("device-discovery-protocol-version")? != &"00020020"
    {
        return None;
    }
    let field = |key: &str| headers.get(key).map(|v| v.to_string());
    let console = Console {
        ip,
        availability,
        hostname: field("host-name"),
        id: field("host-id"),
        system: field("system-version"),
        app: field("running-app-name"),
        title: field("running-app-titleid"),
    };
    if console.hostname.as_ref().is_some_and(|s| s.len() > 64)
        || console
            .id
            .as_ref()
            .is_some_and(|s| s.len() > 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
        || console
            .system
            .as_ref()
            .is_some_and(|s| s.len() > 16 || !s.bytes().all(|b| b.is_ascii_digit()))
        || console.title.as_ref().is_some_and(|s| {
            s.len() > 16 || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return None;
    }
    Some(console)
}

#[derive(Default)]
pub(super) struct Replies(BTreeMap<Ipv4Addr, Option<Console>>);
impl Replies {
    fn accept(
        &mut self,
        ip: Ipv4Addr,
        packet: &[u8],
        endpoints: &[SocketAddrV4],
        stats: &mut Stats,
    ) {
        stats.received += 1;
        if !endpoints.iter().any(|a| *a.ip() == ip) {
            return;
        }
        let Some(console) = parse(ip, packet) else {
            return;
        };
        stats.valid += 1;
        // Never choose between contradictory descriptions at the same address.
        let entry = self.0.entry(ip).or_insert_with(|| {
            stats.unique += 1;
            Some(console.clone())
        });
        if entry.as_ref().is_some_and(|old| old != &console) {
            *entry = None;
            stats.unique -= 1;
            stats.disputed += 1;
        }
    }
    pub(super) fn consoles(self) -> Vec<Console> {
        self.0.into_values().flatten().collect()
    }
}

pub(super) async fn collect(
    local: Ipv4Addr,
    destination: SocketAddrV4,
    endpoints: &[SocketAddrV4],
    stats: &mut Stats,
    replies: &mut Replies,
) -> std::io::Result<()> {
    let socket = UdpSocket::bind((local, 0)).await?;
    socket.set_broadcast(true)?;
    socket.send_to(REQUEST, destination).await?;
    stats.sent += 1;
    // Receive whole datagrams even on Windows (WSAEMSGSIZE on truncation).
    let mut buffer = vec![0; 65535];
    for _ in 0..MAX_PACKETS {
        let (len, source) = socket.recv_from(&mut buffer).await?;
        if let std::net::IpAddr::V4(ip) = source.ip() {
            replies.accept(ip, &buffer[..len], endpoints, stats);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str =
        "HTTP/1.1 200 Ok\nhost-type:PS4\ndevice-discovery-protocol-version:00020020\n";
    const IP: Ipv4Addr = Ipv4Addr::new(192, 168, 42, 10);
    #[test]
    fn captures_and_optional_metadata() {
        for (title, name, known, raw) in [
            ("FLTZ00003", "Remote PKG installer", true, false),
            ("ARIR00001", "Remote PKG Installer", true, true),
            ("CUSA00002", "Synthetic Adventure", false, false),
        ] {
            let packet = format!(
                "{BASE}host-id:ABCDEF123456\nhost-name:Lab PS4\nsystem-version:00001234\nhost-request-port:997\nrunning-app-titleid:{title}\nrunning-app-name:{name}\n"
            );
            let c = parse(IP, packet.replace('\n', "\r\n").as_bytes()).unwrap();
            assert_eq!((c.ip, c.known(), c.raw_hint()), (IP, known, raw));
            assert_eq!(c.system.as_deref(), Some("00001234"));
            assert_eq!(c.app.as_deref(), Some(name));
            assert!(!serde_json::to_string(&c).unwrap().contains("ABCDEF"));
        }
        let bare = parse(IP, BASE.as_bytes()).unwrap();
        assert!(bare.app.is_none() && bare.id.is_none() && !bare.known());
        let idle = parse(
            IP,
            format!("{BASE}host-name:Lab\nhost-id:123456ABCDEF").as_bytes(),
        )
        .unwrap();
        assert_eq!(idle.availability, "Awake");
        assert!(idle.app.is_none());
        assert_eq!(
            parse(IP, BASE.replace("200 Ok", "620 Server Standby").as_bytes())
                .unwrap()
                .availability,
            "Standby"
        );
    }

    #[test]
    fn rejects_ambiguous_or_invalid_fields() {
        for bad in [
            BASE.replace("200 Ok", "200"),
            BASE.replace("200", "404"),
            BASE.replace("PS4", "PS5"),
            BASE.replace("00020020", "00020021"),
            format!("{BASE}Host-Type:PS4"),
            format!("{BASE}host-name:A\nhost-name:B"),
            format!("{BASE}host-id:XYZ"),
            format!("{BASE}system-version:1.0"),
            format!("{BASE}running-app-name:\u{202e}test"),
            format!("{BASE}host-name:x\0"),
            format!("{BASE}host-name:{}", "x".repeat(65)),
            format!("{BASE}\nhost-name:y"),
        ] {
            assert!(parse(IP, bad.as_bytes()).is_none(), "{bad:?}");
        }
        assert!(parse(IP, &[BASE.as_bytes(), b"host-name:\xff"].concat()).is_none());
        assert!(parse(IP, &[BASE.as_bytes(), &[b'\n'; MAX_BYTES]].concat()).is_none());
    }

    #[test]
    fn source_allowlist_duplicates_and_conflicts() {
        let mut stats = Stats::default();
        let mut replies = Replies::default();
        let second = Ipv4Addr::new(192, 168, 42, 11);
        let allowed = [
            SocketAddrV4::new(IP, 12800),
            SocketAddrV4::new(second, 12800),
        ];
        for source in [IP, IP, second, Ipv4Addr::new(192, 168, 43, 10)] {
            replies.accept(source, BASE.as_bytes(), &allowed, &mut stats);
        }
        assert_eq!((stats.received, stats.valid, stats.unique), (4, 3, 2));
        replies.accept(
            IP,
            format!("{BASE}host-name:changed").as_bytes(),
            &allowed,
            &mut stats,
        );
        replies.accept(IP, BASE.as_bytes(), &allowed, &mut stats);
        assert_eq!((stats.unique, stats.disputed), (1, 1));
        assert_eq!(replies.consoles()[0].ip, second);
    }
}
