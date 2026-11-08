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
| **Transports** | `air::SimAirHub`, `air::udp::UdpRadiotapAir`, `air::usb::discover_dongles` | Simulated RF with packet loss + Radiotap PCAP capture, UDP radiotap bridge, and `nusb` USB dongle discovery (AR9271 / MT7612U) |

## Quick Start

```bash
cargo test --all-features
cargo run --example virtual_airdrop -- --pcap /tmp/awdl.pcap
```

Because `owly-userspace` never touches OS network interfaces, TAP adapters, or raw sockets by default, the full 7-layer stack compiles and passes identically on **Linux**, **macOS**, and **Windows**.

## License

MIT
