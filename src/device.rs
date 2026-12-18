use crate::proto::{Cmd, Family, PID_DONGLE, PID_WIRED, VID};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;

pub struct Device {
    pub node: PathBuf,
    pub family: Family,
}

/// Finds the vendor-page hidraw node (usage page 0xFF00..=0xFFFF) of a BM-2995, preferring the 2.4G receiver.
pub fn find() -> Option<Device> {
    let mut nodes: Vec<_> = fs::read_dir("/sys/class/hidraw").ok()?.flatten().collect();
    nodes.sort_by_key(|e| e.file_name());
    let mut found = Vec::new();
    for e in nodes {
        let dir = e.path().join("device");
        let Ok(uevent) = fs::read_to_string(dir.join("uevent")) else {
            continue;
        };
        let Some(id) = uevent.lines().find_map(|l| l.strip_prefix("HID_ID=")) else {
            continue;
        };
        let mut it = id.split(':').skip(1);
        let vid = it.next().and_then(|s| u16::from_str_radix(s, 16).ok());
        let pid = it.next().and_then(|s| u16::from_str_radix(s, 16).ok());
        let (Some(vid), Some(pid)) = (vid, pid) else {
            continue;
        };
        if vid != VID || ![PID_WIRED, PID_DONGLE].contains(&pid) {
            continue;
        }
        let Ok(desc) = fs::read(dir.join("report_descriptor")) else {
            continue;
        };
        let vendor_page = desc.len() >= 3 && desc[0] == 0x06 && desc[2] == 0xFF;
        if !vendor_page {
            continue;
        }
        found.push(Device {
            node: PathBuf::from("/dev").join(e.file_name()),
            family: Family::from_pid(pid)?,
        });
    }
    // Cable and receiver can both be plugged in; only the receiver's frame format is verified.
    found.into_iter().min_by_key(|d| d.family != Family::Dongle)
}

pub fn send_combo(profile: u8, button: u8, mods: u8, key: u8) -> io::Result<()> {
    send(Cmd::Combo {
        profile,
        button,
        mods,
        key,
    })?;
    (0xF1..=0xF5).try_for_each(|op| send(Cmd::MacroClear(op)))
}

pub fn send(cmd: Cmd) -> io::Result<()> {
    let dev = find().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "BM-2995 not found"))?;
    let mut f = OpenOptions::new().write(true).open(&dev.node)?;
    f.write_all(&cmd.frame(dev.family))
}

#[cfg(test)]
mod hw {
    /// Needs the mouse: `cargo test -- --ignored hw_combo` with BM2995_COMBO="mods,key" (button 4, profile 1).
    #[test]
    #[ignore]
    fn hw_combo() {
        let v = std::env::var("BM2995_COMBO").expect("BM2995_COMBO");
        let (m, k) = v.split_once(',').unwrap();
        super::send_combo(1, 211, m.parse().unwrap(), k.parse().unwrap()).unwrap();
    }
}
