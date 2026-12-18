//! Wire format of the Redragon BM-2995 config interface (Shinetek, VID 1A2C).
//!
//! Recovered from `DeviceDriver.exe` 1.0.0.2 and checked on a 2.4G dongle (`1a2c:8fff`).
//! Every command is one 64-byte report. The dongle (type 701) prefixes `BB AA 99 88 09`;
//! the wired mouse (type 601) uses `08` (untested on hardware).

pub const VID: u16 = 0x1A2C;
pub const PID_WIRED: u16 = 0x9027;
pub const PID_DONGLE: u16 = 0x8FFF;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Wired,
    Dongle,
}

impl Family {
    pub fn from_pid(pid: u16) -> Option<Self> {
        match pid {
            PID_WIRED => Some(Self::Wired),
            PID_DONGLE => Some(Self::Dongle),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Clone, Copy, Debug)]
pub struct Light {
    /// 0..=6: flowing, neon, horse race, mixed breathing, steady, breathing, off.
    pub mode: u8,
    pub brightness: u8,
    pub speed: u8,
    pub colorful: bool,
    pub direction: u8,
    pub color: Rgb,
}

pub const LIGHT_MODES: [&str; 7] = [
    "Flowing light",
    "Neon",
    "Horse racing",
    "Mixed color breathing",
    "Steady",
    "Breathing",
    "Off",
];

#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    /// Active profile, 1..=3.
    Profile(u8),
    /// Raw code stored by the vendor app; the Hz mapping is not verified.
    ReportRate(u8),
    /// Slot 0-based, indicator color 0..=7, `dpi_step` = dpi/100 - 1.
    Dpi {
        slot: u8,
        color: u8,
        dpi_step: u8,
    },
    Light(Light),
    /// Make `button` send keyboard usage `usage` in `profile`.
    KeyAssign {
        profile: u8,
        button: u8,
        usage: u8,
    },
    /// Shortcut: `mods` bit0 Ctrl, bit1 Shift, bit2 Alt, bit3 Win; `key` is a HID keyboard usage.
    /// Sent as a macro frame (F0) like the vendor "Function Key" type, followed by `MacroClear` for F1..F5.
    Combo {
        profile: u8,
        button: u8,
        mods: u8,
        key: u8,
    },
    /// Zero-filled macro continuation frame (opcode F1..F5) the vendor app sends after F0.
    MacroClear(u8),
    /// Wipes all settings and profiles.
    FactoryReset,
}

pub const BUTTONS: [(&str, u8); 6] = [
    ("1  Left", 208),
    ("2  Right", 209),
    ("3  Middle", 210),
    ("4  Side front", 211),
    ("5  Side back", 212),
    ("6  DPI", 213),
];

impl Cmd {
    fn opcode_and_payload(&self) -> (u8, Vec<u8>) {
        match *self {
            Cmd::Profile(p) => (0xF7, vec![p]),
            Cmd::ReportRate(v) => (0xF8, vec![v]),
            Cmd::Dpi {
                slot,
                color,
                dpi_step,
            } => (0xF9, vec![slot, color, dpi_step]),
            Cmd::Light(l) => (
                0xFC,
                vec![
                    l.mode,
                    l.brightness,
                    l.speed,
                    l.colorful as u8,
                    l.direction,
                    l.color.0,
                    l.color.1,
                    l.color.2,
                ],
            ),
            Cmd::KeyAssign {
                profile,
                button,
                usage,
            } => (0xF6, vec![profile, button, usage]),
            Cmd::Combo {
                profile,
                button,
                mods,
                key,
            } => {
                // Events are (usage, 0x01 down | 0x81 up): modifiers down, key down, key up, modifiers up.
                let held: Vec<u8> = (0..4u8)
                    .filter(|b| mods >> b & 1 == 1)
                    .map(|b| 0xE0 + b)
                    .collect();
                let mut p = vec![profile, button, 0x01, (held.len() as u8 + 1) * 2];
                p.extend(held.iter().flat_map(|&m| [m, 0x01]));
                p.extend([key, 0x01, key, 0x81]);
                p.extend(held.iter().rev().flat_map(|&m| [m, 0x81]));
                (0xF0, p)
            }
            Cmd::MacroClear(op) => (op, vec![]),
            Cmd::FactoryReset => (0xFB, vec![]),
        }
    }

    pub fn frame(&self, family: Family) -> [u8; 64] {
        let (op, payload) = self.opcode_and_payload();
        let mut out = [0u8; 64];
        let head: &[u8] = match family {
            Family::Dongle => &[0xBB, 0xAA, 0x99, 0x88, 0x09],
            Family::Wired => &[0x08],
        };
        out[..head.len()].copy_from_slice(head);
        out[head.len()] = op;
        out[head.len() + 1..head.len() + 1 + payload.len()].copy_from_slice(&payload);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn steady_red_matches_packet_verified_on_dongle() {
        let c = Cmd::Light(Light {
            mode: 4,
            brightness: 5,
            speed: 2,
            colorful: false,
            direction: 0,
            color: Rgb(255, 0, 0),
        });
        assert_eq!(
            hex(&c.frame(Family::Dongle)[..16]),
            "bbaa998809fc0405020000ff00000000"
        );
    }

    #[test]
    fn dpi_frames_for_both_families() {
        let c = Cmd::Dpi {
            slot: 0,
            color: 3,
            dpi_step: 7,
        };
        assert_eq!(hex(&c.frame(Family::Dongle)[..9]), "bbaa998809f9000307");
        assert_eq!(hex(&c.frame(Family::Wired)[..5]), "08f9000307");
    }

    #[test]
    fn combo_matches_vendor_frames() {
        let ctrl_w = Cmd::Combo {
            profile: 1,
            button: 211,
            mods: 1,
            key: 0x1A,
        };
        assert_eq!(
            hex(&ctrl_w.frame(Family::Dongle)[..18]),
            "bbaa998809f001d30104e0011a011a81e081"
        );
        let win_d = Cmd::Combo {
            profile: 1,
            button: 211,
            mods: 8,
            key: 0x07,
        };
        assert_eq!(
            hex(&win_d.frame(Family::Dongle)[..18]),
            "bbaa998809f001d30104e30107010781e381"
        );
    }

    #[test]
    fn key_assign_layout() {
        let c = Cmd::KeyAssign {
            profile: 1,
            button: 211,
            usage: 5,
        };
        assert_eq!(hex(&c.frame(Family::Dongle)[..9]), "bbaa998809f601d305");
    }
}
