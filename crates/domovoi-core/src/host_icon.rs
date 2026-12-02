//! The icon a host is shown with: a closed set, a guess from what the hub knows, and the
//! owner's override.

use std::fmt;
use std::str::FromStr;

use crate::error::ValidationError;

/// One of the icons a host can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostIcon {
    /// A tower server.
    Server,
    /// A rack server or hypervisor.
    Rack,
    /// A network-attached storage box.
    Nas,
    /// A single-board computer such as a Raspberry Pi.
    Board,
    /// A mini PC.
    MiniPc,
    /// A desktop computer.
    Desktop,
    /// A laptop.
    Laptop,
    /// A GPU or AI server.
    Gpu,
    /// A virtual machine.
    Vm,
    /// A container.
    Container,
    /// A VPS or cloud machine.
    Cloud,
    /// A router.
    Router,
    /// A firewall.
    Firewall,
    /// A media box.
    Media,
}

/// What the hub knows about a host that helps to guess its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IconHint<'a> {
    /// The host kind word: `local`, `remote`, `container_agent` or `external`.
    pub kind: &'a str,
    /// The operating system text, when known.
    pub os: Option<&'a str>,
    /// The CPU architecture, when known.
    pub arch: Option<&'a str>,
    /// Total memory in bytes, when known.
    pub memory_bytes: Option<u64>,
    /// Whether the host has a battery.
    pub has_battery: bool,
}

const SIXTEEN_GIB: u64 = 16 * 1024 * 1024 * 1024;

fn mentions(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| text.contains(word))
}

/// The operating-system rules, in the order they apply.
const OS_RULES: [(&[&str], HostIcon); 5] = [
    (
        &[
            "truenas",
            "unraid",
            "synology",
            "dsm",
            "openmediavault",
            "qnap",
        ],
        HostIcon::Nas,
    ),
    (&["pfsense", "opnsense"], HostIcon::Firewall),
    (&["openwrt", "routeros", "edgeos"], HostIcon::Router),
    (&["proxmox", "esxi"], HostIcon::Rack),
    (&["raspbian", "raspberry"], HostIcon::Board),
];

impl HostIcon {
    /// Every icon, in display order.
    pub const ALL: [HostIcon; 14] = [
        HostIcon::Server,
        HostIcon::Rack,
        HostIcon::Nas,
        HostIcon::Board,
        HostIcon::MiniPc,
        HostIcon::Desktop,
        HostIcon::Laptop,
        HostIcon::Gpu,
        HostIcon::Vm,
        HostIcon::Container,
        HostIcon::Cloud,
        HostIcon::Router,
        HostIcon::Firewall,
        HostIcon::Media,
    ];

    /// The wire name, the same as the serialised form.
    pub const fn as_str(self) -> &'static str {
        match self {
            HostIcon::Server => "server",
            HostIcon::Rack => "rack",
            HostIcon::Nas => "nas",
            HostIcon::Board => "board",
            HostIcon::MiniPc => "mini_pc",
            HostIcon::Desktop => "desktop",
            HostIcon::Laptop => "laptop",
            HostIcon::Gpu => "gpu",
            HostIcon::Vm => "vm",
            HostIcon::Container => "container",
            HostIcon::Cloud => "cloud",
            HostIcon::Router => "router",
            HostIcon::Firewall => "firewall",
            HostIcon::Media => "media",
        }
    }

    /// The icon to show when the owner has not chosen one, from what the hub knows.
    pub fn guess(hint: &IconHint<'_>) -> HostIcon {
        match hint.kind {
            "container_agent" => return HostIcon::Container,
            "external" => return HostIcon::Cloud,
            _ => {}
        }
        if let Some(os) = hint.os {
            for (words, icon) in OS_RULES {
                if mentions(os, words) {
                    return icon;
                }
            }
        }
        let arm = hint.arch.is_some_and(|arch| {
            let arch = arch.to_lowercase();
            arch == "aarch64" || arch.starts_with("arm")
        });
        if arm && hint.memory_bytes.is_some_and(|bytes| bytes <= SIXTEEN_GIB) {
            return HostIcon::Board;
        }
        if hint.has_battery {
            return HostIcon::Laptop;
        }
        HostIcon::Server
    }
}

impl fmt::Display for HostIcon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for HostIcon {
    type Err = ValidationError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        HostIcon::ALL
            .into_iter()
            .find(|icon| icon.as_str() == s)
            .ok_or_else(|| ValidationError::new("icon", format!("unknown host icon `{s}`")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hint(kind: &str) -> IconHint<'_> {
        IconHint {
            kind,
            ..IconHint::default()
        }
    }

    fn os(text: &str) -> IconHint<'_> {
        IconHint {
            os: Some(text),
            ..hint("remote")
        }
    }

    #[test]
    fn a_container_agent_is_a_container() {
        assert_eq!(
            HostIcon::guess(&hint("container_agent")),
            HostIcon::Container
        );
    }

    #[test]
    fn an_external_host_is_a_cloud() {
        assert_eq!(HostIcon::guess(&hint("external")), HostIcon::Cloud);
    }

    #[test]
    fn storage_operating_systems_are_a_nas() {
        for name in [
            "TrueNAS SCALE",
            "Unraid 7",
            "Synology DSM",
            "openmediavault",
            "QNAP QTS",
        ] {
            assert_eq!(HostIcon::guess(&os(name)), HostIcon::Nas, "{name}");
        }
    }

    #[test]
    fn firewall_distributions_are_a_firewall() {
        assert_eq!(HostIcon::guess(&os("OPNsense 25")), HostIcon::Firewall);
        assert_eq!(HostIcon::guess(&os("pfSense")), HostIcon::Firewall);
    }

    #[test]
    fn router_firmware_is_a_router() {
        for name in ["OpenWrt 24", "RouterOS", "EdgeOS"] {
            assert_eq!(HostIcon::guess(&os(name)), HostIcon::Router, "{name}");
        }
    }

    #[test]
    fn hypervisors_are_a_rack() {
        assert_eq!(HostIcon::guess(&os("Proxmox VE 8")), HostIcon::Rack);
        assert_eq!(HostIcon::guess(&os("VMware ESXi")), HostIcon::Rack);
    }

    #[test]
    fn raspberry_pi_systems_are_a_board() {
        assert_eq!(HostIcon::guess(&os("Raspbian 12")), HostIcon::Board);
        assert_eq!(HostIcon::guess(&os("Raspberry Pi OS")), HostIcon::Board);
    }

    #[test]
    fn a_small_arm_machine_is_a_board_and_a_big_one_is_not() {
        let small = IconHint {
            arch: Some("aarch64"),
            memory_bytes: Some(8 * 1024 * 1024 * 1024),
            ..hint("remote")
        };
        assert_eq!(HostIcon::guess(&small), HostIcon::Board);
        let big = IconHint {
            memory_bytes: Some(64 * 1024 * 1024 * 1024),
            ..small
        };
        assert_eq!(HostIcon::guess(&big), HostIcon::Server);
        let unknown = IconHint {
            memory_bytes: None,
            ..small
        };
        assert_eq!(HostIcon::guess(&unknown), HostIcon::Server);
    }

    #[test]
    fn a_battery_makes_a_laptop() {
        let laptop = IconHint {
            has_battery: true,
            ..hint("remote")
        };
        assert_eq!(HostIcon::guess(&laptop), HostIcon::Laptop);
    }

    #[test]
    fn anything_else_is_a_server() {
        assert_eq!(HostIcon::guess(&os("Ubuntu 24.04")), HostIcon::Server);
        assert_eq!(HostIcon::guess(&hint("local")), HostIcon::Server);
    }

    #[test]
    fn rules_apply_in_order() {
        let nas_on_battery = IconHint {
            has_battery: true,
            ..os("Synology DSM")
        };
        assert_eq!(HostIcon::guess(&nas_on_battery), HostIcon::Nas);
    }

    #[test]
    fn names_round_trip_and_unknown_names_are_refused() {
        for icon in HostIcon::ALL {
            assert_eq!(icon.as_str().parse::<HostIcon>().unwrap(), icon);
            assert_eq!(
                serde_json::to_string(&icon).unwrap(),
                format!("\"{}\"", icon.as_str())
            );
        }
        assert!("toaster".parse::<HostIcon>().is_err());
    }
}
