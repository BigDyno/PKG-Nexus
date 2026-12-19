//! One selected package, one LAN receiver, one short-lived HTTP listener.
mod diagnostics;
mod evidence;
pub use evidence::Evidence;
pub mod discovery;
mod package;
pub mod preview;
pub mod queue;
mod rpi;
pub mod scan;
mod server;
mod transfer;
pub use package::{Metadata, Package, PackageRef, check_path, missing_source, pin_local_directory};
pub use rpi::{Capabilities, Detection, Lookup, Profile, Receiver, ReceiverLog, RpiCode, Support};
pub use transfer::{Control, Report, Stage, run, run_controlled};

use if_addrs::IfAddr;
use serde::Serialize;
use std::net::Ipv4Addr;

pub type Result<T> = std::result::Result<T, Fault>;

#[derive(Debug, Copy, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub enum Fault {
    Interface,
    SubnetTooLarge,
    InvalidTitle,
    Unverified,
    NoTitles,
    Address,
    FileType,
    FileAccess,
    Header,
    Changed,
    Limit,
    DrainTimeout,
    Settings,
    QueueStorage,
    Bind,
    Network,
    Timeout,
    Protocol,
    Rejected,
    RejectedCode(RpiCode),
    UnknownSubmission,
    ConsoleError(RpiCode),
    CancelRejected(RpiCode),
    Unsupported,
    ProgressUnavailable,
    Expired,
    Busy,
    NoPackage,
    CancelUnconfirmed,
    Cancelled,
    Internal,
}

#[derive(Clone, Serialize)]
pub struct Adapter {
    pub name: String,
    pub ip: Ipv4Addr,
    mask: Ipv4Addr,
}

pub fn interfaces() -> Result<Vec<Adapter>> {
    let list = if_addrs::get_if_addrs().map_err(|_| Fault::Interface)?;
    Ok(list
        .into_iter()
        .filter_map(|a| match a.addr {
            IfAddr::V4(v) if v.ip.is_private() => Some(Adapter {
                name: a.name,
                ip: v.ip,
                mask: v.netmask,
            }),
            _ => None,
        })
        .collect())
}

impl Adapter {
    fn allows(&self, target: Ipv4Addr) -> bool {
        let mask = u32::from(self.mask);
        let remote = u32::from(target);
        let host = remote & !mask;
        target.is_private()
            && target != self.ip
            && mask != 0
            && remote & mask == u32::from(self.ip) & mask
            && host != 0
            && host != !mask
    }
}

#[cfg(test)]
mod tests;
