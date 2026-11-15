# owly-userspace

A pure-Rust (`#![forbid(unsafe_code)]`), zero-kernel-driver, zero-TAP, zero-root **7-layer AWDL + IPv6 (`smoltcp`) + AirDrop** protocol stack built directly on the sans-IO cores of [`owly-awdl`](https://crates.io/crates/owly-awdl) and [`owly-airdrop`](https://crates.io/crates/owly-airdrop).

## Architecture

| Layer | Implementation | Notes |
|---|---|---|
| **1–2 (AWDL)** | `owly_awdl::Node` | PSF/MIF sync, election, channel schedule, data framing, held-SYN buffering |
| **3–4 (IPv6 / TCP / UDP)** | `smoltcp` (`Medium::Ip`, MTU `1450`) | Uses `Ipv6Packet::from_ip` (EUI-64 link-local MAC derivation, no NDP) |
| **4.5 (mDNS)** | `owly_airdrop::proto::mdns` | Responds & browses `_airdrop._tcp` over `smoltcp` UDP `:5353` (`ff02::fb`) |
| **5 (TLS 1.2 / 1.3)** | `rustls` (`ring`) + `owly_airdrop::driver::tls` | Sans-IO TLS pump inside `smoltcp` TCP sockets |
| **6–7 (HTTP / bplist / CPIO)** | `owly_airdrop::proto::{receiver,sender}` | `/Discover`, interactive `/Ask` (`accept_ask`/`decline_ask`), URL shares, Gzip & DVZip uploads |
| **Transports & Framing** | `air::SimAirHub`, `air::udp::UdpRadiotapAir`, `usb_radio` | Simulated RF with packet loss + Radiotap PCAP capture, UDP radiotap bridge (`examples/udp_bridge.rs`), and clean-room `MT7612U`/`AR9271` USB framing + `nusb` transport |

## What's New in 0.3.0

- **Clean-room `MT7612U` (`mt76x2u`) control-plane primitives (`src/usb_radio.rs`):** Aligns USB vendor control codes (`VEND_MULTI_READ = 0x07`, `VEND_MULTI_WRITE = 0x06`, `VEND_WRITE_FCE = 0x42`, `VEND_READ_CFG = 0x47`, `VEND_WRITE_CFG = 0x46`) and register offsets (`0x0000..0x1400`) with real hardware, adds `Mt7612uRomPatch` (30 B header) & `Mt7612uFirmware` (32 B ILM/DLM header) parsers validated against real `mt7662u*.bin` blobs, EP `0x08` MCU command + FCE DMA image-transfer builders, active-monitor MAC/DMA/filter register builders (`active_monitor_init_transfers`), `nusb_transport::{control_in, read_reg_u32, write_reg_u32, load_mt7612u_firmware}`, and `usb_probe --fw-check <rom_patch> <fw>`. The loader transfers firmware images; a complete hardware bring-up still needs the chipset reset, patch-enable, firmware-start, EEPROM, calibration, and MCU channel sequences.

## What's New in 0.2.0

- **`usb_radio` (`Mt7612uCodec`, `Ar9271Codec`, `UsbRadioHandle` under `--features usb`):** Clean-room `#![forbid(unsafe_code)]` IEEE 802.11 / AWDL bulk URB framing, vendor control sequences (`MT7612U` channel config & `AR9271` firmware download chunks), chipset-aware endpoint selection (`select_endpoints` skipping MT7612U's `0x08` inband command endpoint to pick `0x04`/`0x84` data + `0x08`/`0x85` MCU pipes), `examples/usb_probe.rs` hardware probe, and optional `nusb` bulk/control I/O verified end-to-end with the 7-layer AirDrop stack (`tests/usb_framing_airdrop.rs`).
- **Golden OWL Wire Vectors & Adversarial Fuzz Suite (`tests/owl_vectors_and_fuzz.rs`):** Deterministic C-`owl` PSF/MIF wire vectors (`tests/vectors/`) and 2,600+ malformed/mutated inputs exercising `owly_awdl`, `Ipv6Packet`, `MdnsMessage`, radiotap parsing, and `UserspaceNode::step`.
- **Cross-Host UDP Radiotap Bridge (`examples/udp_bridge.rs`):** Streams 802.11 Radiotap frames between two hosts over UDP sockets while optionally capturing a live Radiotap PCAP.

## PAU0D (`MT7612U`, `0e8d:7612`) Hardware Notes

- Prefer a USB 2.0 High-Speed port or set `options mt76_usb disable_usb_sg=1` (on Linux xHCI USB 3.0 hosts where `mt76x2u` otherwise stalls on `MAC RX failed to stop`).
- Physical `0e8d:7612` interfaces expose `0x08` OUT before `0x04` OUT in descriptor order (`0x84` RX data, `0x85` RX cmd, `0x08` TX inband cmd, `0x04`–`0x07`/`0x09` TX WMM queues); `select_endpoints` targets `0x04`/`0x84` for 802.11 data and `0x08`/`0x85` for MCU commands.

## Quick Start

```bash
cargo test --all-features
cargo run --example virtual_airdrop -- --pcap /tmp/awdl.pcap
cargo run --features usb --example usb_probe
cargo run --features usb --example usb_probe -- --fw-check <(zstdcat /lib/firmware/mediatek/mt7662u_rom_patch.bin.zst) <(zstdcat /lib/firmware/mediatek/mt7662u.bin.zst)
cargo run --example udp_bridge -- --role rx --bind 0.0.0.0:17777 --peer 192.0.2.2:17777
```

Because `owly-userspace` never touches OS network interfaces, TAP adapters, or raw sockets by default, the full 7-layer stack compiles and passes identically on **Linux**, **macOS**, and **Windows**.

## License

MIT
