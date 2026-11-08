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

## What's New in 0.2.0

- **`usb_radio` (`Mt7612uCodec`, `Ar9271Codec`, `UsbTransport` under `--features usb`):** Clean-room `#![forbid(unsafe_code)]` IEEE 802.11 / AWDL bulk URB framing, vendor control sequences (`MT7612U` channel config & `AR9271` firmware download chunks), and optional `nusb` bulk/control I/O verified end-to-end with the 7-layer AirDrop stack (`tests/usb_framing_airdrop.rs`).
- **Golden OWL Wire Vectors & Adversarial Fuzz Suite (`tests/owl_vectors_and_fuzz.rs`):** Deterministic C-`owl` PSF/MIF wire vectors (`tests/vectors/`) and 2,600+ malformed/mutated inputs exercising `owly_awdl`, `Ipv6Packet`, `MdnsMessage`, radiotap parsing, and `UserspaceNode::step`.
- **Cross-Host UDP Radiotap Bridge (`examples/udp_bridge.rs`):** Streams 802.11 Radiotap frames between two hosts over UDP sockets while optionally capturing a live Radiotap PCAP.

## Quick Start

```bash
cargo test --all-features
cargo run --example virtual_airdrop -- --pcap /tmp/awdl.pcap
cargo run --example udp_bridge -- --role rx --bind 0.0.0.0:17777 --peer 192.0.2.2:17777
```

Because `owly-userspace` never touches OS network interfaces, TAP adapters, or raw sockets by default, the full 7-layer stack compiles and passes identically on **Linux**, **macOS**, and **Windows**.

## License

MIT
