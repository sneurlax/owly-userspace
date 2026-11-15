//! Probes attached AR9271 / MT7612U USB Wi-Fi dongles via `nusb` and verifies endpoint selection.

use std::fs;
use std::path::Path;

use owly_userspace::air::usb::{DetectedDongle, SupportedDongle, discover_dongles};
use owly_userspace::usb_radio::nusb_transport::UsbRadioHandle;
use owly_userspace::usb_radio::{UsbChipset, select_endpoints};

fn read_sysfs_bulk_endpoints(dongle: &DetectedDongle) -> Vec<(u8, usize)> {
    let Ok(entries) = fs::read_dir("/sys/bus/usb/devices") else {
        return Vec::new();
    };
    let want_vid = format!("{:04x}", dongle.vendor_id);
    let want_pid = format!("{:04x}", dongle.product_id);

    for entry in entries.flatten() {
        let dev_dir = entry.path();
        let vid = fs::read_to_string(dev_dir.join("idVendor"))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let pid = fs::read_to_string(dev_dir.join("idProduct"))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let devnum: Option<u8> = fs::read_to_string(dev_dir.join("devnum"))
            .ok()
            .and_then(|s| s.trim().parse().ok());
        if vid != want_vid || pid != want_pid || devnum != Some(dongle.device_address) {
            continue;
        }
        let Ok(children) = fs::read_dir(&dev_dir) else {
            continue;
        };
        for child in children.flatten() {
            let p = child.path();
            let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !name.contains(':') {
                continue;
            }
            let eps = read_interface_bulk_endpoints(&p);
            if !eps.is_empty() {
                return eps;
            }
        }
    }
    Vec::new()
}

fn read_interface_bulk_endpoints(intf_dir: &Path) -> Vec<(u8, usize)> {
    let mut eps = Vec::new();
    let Ok(entries) = fs::read_dir(intf_dir) else {
        return eps;
    };
    for entry in entries.flatten() {
        let ep_dir = entry.path();
        let Some(name) = ep_dir.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !name.starts_with("ep_") {
            continue;
        }
        let typ = fs::read_to_string(ep_dir.join("type")).unwrap_or_default();
        if typ.trim() != "Bulk" {
            continue;
        }
        let addr_raw = fs::read_to_string(ep_dir.join("bEndpointAddress")).unwrap_or_default();
        let mps_raw = fs::read_to_string(ep_dir.join("wMaxPacketSize")).unwrap_or_default();
        let Ok(addr) = u8::from_str_radix(addr_raw.trim().trim_start_matches("0x"), 16) else {
            continue;
        };
        let Ok(mps) = usize::from_str_radix(mps_raw.trim().trim_start_matches("0x"), 16) else {
            continue;
        };
        eps.push((addr, mps));
    }
    eps.sort_by_key(|&(addr, _)| addr);
    eps
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dongles = discover_dongles()?;
    if dongles.is_empty() {
        println!("NO_SUPPORTED_DONGLE_FOUND");
        return Ok(());
    }

    for dongle in &dongles {
        let chipset = match dongle.kind {
            SupportedDongle::Ar9271 => UsbChipset::Ar9271,
            SupportedDongle::Mt7612u => UsbChipset::Mt7612u,
        };
        println!(
            "DONGLE kind={} vid_pid={:04x}:{:04x} bus={} dev={} product={:?}",
            dongle.kind.name(),
            dongle.vendor_id,
            dongle.product_id,
            dongle.bus_id,
            dongle.device_address,
            dongle.product
        );

        let sysfs_eps = read_sysfs_bulk_endpoints(dongle);
        if !sysfs_eps.is_empty() {
            println!("  sysfs_bulk_eps={sysfs_eps:02x?}");
            if let Some(sel) = select_endpoints(chipset, &sysfs_eps) {
                println!(
                    "  selected_eps tx=0x{:02x} rx=0x{:02x} cmd_out={:?} cmd_in={:?} in_mps={}",
                    sel.bulk_out_ep,
                    sel.bulk_in_ep,
                    sel.cmd_out_ep.map(|e| format!("0x{e:02x}")),
                    sel.cmd_in_ep.map(|e| format!("0x{e:02x}")),
                    sel.in_max_packet
                );
            }
        }

        match UsbRadioHandle::open(dongle) {
            Ok(handle) => {
                println!(
                    "  nusb_open=OK intf={} tx=0x{:02x} rx=0x{:02x} cmd_out={:?} cmd_in={:?} in_mps={}",
                    handle.interface_number,
                    handle.bulk_out_ep,
                    handle.bulk_in_ep,
                    handle.cmd_out_ep.map(|e| format!("0x{e:02x}")),
                    handle.cmd_in_ep.map(|e| format!("0x{e:02x}")),
                    handle.in_max_packet
                );
            }
            Err(err) => {
                println!("  nusb_open=UNAVAILABLE ({err})");
            }
        }
    }

    Ok(())
}
