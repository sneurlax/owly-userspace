use owly_userspace::owly_airdrop::proto::mdns::{BrowseEvent, RECEIVER_FLAGS, SUPPORTS_DVZIP};
use owly_userspace::owly_airdrop::proto::sender::Outcome;
use owly_userspace::owly_awdl::channel::Channel;
use owly_userspace::owly_awdl::{Frame, MacAddr, TxRate};
use owly_userspace::usb_radio::{
    Ar9271Codec, Mt7612uCodec, RadioWire, UsbChipset, select_endpoints,
};
use owly_userspace::{
    DEFAULT_RECEIVER_PORT, UserspaceNode, UserspaceReceiveEvent, default_awdl_config,
};

#[test]
fn mt7612u_endpoint_selection_skips_inband_cmd_ep08() {
    // Exact descriptor order reported by a physical PAU0D (0e8d:7612).
    let eps = [
        (0x84u8, 512usize),
        (0x85, 512),
        (0x08, 512),
        (0x04, 512),
        (0x05, 512),
        (0x06, 512),
        (0x07, 512),
        (0x09, 512),
    ];
    let sel = select_endpoints(UsbChipset::Mt7612u, &eps).expect("MT7612U endpoints");
    assert_eq!(sel.bulk_out_ep, 0x04);
    assert_eq!(sel.bulk_in_ep, 0x84);
    assert_eq!(sel.cmd_out_ep, Some(0x08));
    assert_eq!(sel.cmd_in_ep, Some(0x85));
    assert_eq!(sel.in_max_packet, 512);

    let ar = select_endpoints(UsbChipset::Ar9271, &[(0x01, 512), (0x82, 512)])
        .expect("AR9271 endpoints");
    assert_eq!(ar.bulk_out_ep, 0x01);
    assert_eq!(ar.bulk_in_ep, 0x82);
    assert_eq!(ar.cmd_out_ep, None);
    assert_eq!(ar.cmd_in_ep, None);
}

#[test]
fn codecs_encapsulate_and_decapsulate_rx_with_rssi() {
    let mpdu = vec![
        0xd0, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xaa, 0xbb,
    ];
    let frame = Frame {
        bytes: mpdu.clone(),
        to: MacAddr([0xff; 6]),
        rate: TxRate::BASIC,
        no_ack: true,
    };

    let mt = Mt7612uCodec;
    let mt_tx = mt.encapsulate_tx(&frame);
    assert!(mt_tx.len() >= Mt7612uCodec::TX_DMA_INFO_LEN + Mt7612uCodec::TXWI_LEN + mpdu.len());
    assert_eq!(mt_tx.len() % 4, 0);
    let mt_rx_wire = Mt7612uCodec::encode_rx_packet(&mpdu, -48);
    assert_eq!(
        mt.decapsulate_rx(&mt_rx_wire),
        Some((Some(-48), mpdu.clone()))
    );
    assert!(mt.decapsulate_rx(&[0u8; 8]).is_none());

    let mt_ctrl = Mt7612uCodec::channel_config_transfers(Channel(149)).unwrap();
    assert_eq!(mt_ctrl.len(), 3);

    let ar = Ar9271Codec;
    let ar_tx = ar.encapsulate_tx(&frame);
    assert_eq!(ar_tx[0], Ar9271Codec::EP_MGMT);
    let ar_rx_wire = Ar9271Codec::encode_rx_packet(&mpdu, -53);
    assert_eq!(ar.decapsulate_rx(&ar_rx_wire), Some((Some(-53), mpdu)));
    assert!(ar.decapsulate_rx(&[0u8; 10]).is_none());

    let fw = Ar9271Codec::fw_download_transfers(&vec![0xa5u8; 9000], 0x5010);
    assert_eq!(fw.len(), 4); // 3 chunks + 1 completion ctrl
    assert_eq!(fw.last().unwrap().request, Ar9271Codec::FW_DOWNLOAD_COMP);
}

#[test]
fn full_7_layer_airdrop_runs_over_mt7612u_and_ar9271_usb_framing() {
    run_over_usb_wire(&Mt7612uCodec, Channel(149), |bytes, rssi| {
        Mt7612uCodec::encode_rx_packet(bytes, rssi)
    });
    run_over_usb_wire(&Ar9271Codec, Channel(6), |bytes, rssi| {
        Ar9271Codec::encode_rx_packet(bytes, rssi)
    });
}

fn run_over_usb_wire<W: RadioWire>(codec: &W, channel: Channel, wrap_rx: fn(&[u8], i8) -> Vec<u8>) {
    let mut rx_node = UserspaceNode::new(
        default_awdl_config(
            MacAddr([0x02, 0xaa, 0x00, 0x00, 0x00, 0x01]),
            "usb-rx",
            channel,
        ),
        0,
    );
    let mut tx_node = UserspaceNode::new(
        default_awdl_config(
            MacAddr([0x02, 0xaa, 0x00, 0x00, 0x00, 0x02]),
            "usb-tx",
            channel,
        ),
        0,
    );
    rx_node
        .enable_receiver(
            "USB Radio Rx",
            "02aa00000001",
            "usb-rx",
            DEFAULT_RECEIVER_PORT,
            RECEIVER_FLAGS | SUPPORTS_DVZIP,
            0,
        )
        .unwrap();
    tx_node.enable_browser(0);

    let payload = vec![(
        format!("{}.bin", codec.name()),
        b"Full 7-layer AWDL + AirDrop transferred inside simulated USB bulk URBs".to_vec(),
    )];

    let mut q_to_rx: Vec<Vec<u8>> = Vec::new();
    let mut q_to_tx: Vec<Vec<u8>> = Vec::new();
    let mut now_us = 0u64;
    let mut sent = false;
    let mut received = Vec::new();
    let mut outcome: Option<Outcome> = None;

    for _ in 0..4000 {
        let rx_in: Vec<_> = q_to_rx
            .drain(..)
            .filter_map(|urb| codec.decapsulate_rx(&urb))
            .collect();
        for frame in rx_node.step(now_us, &rx_in) {
            let tx_urb = codec.encapsulate_tx(&frame);
            assert!(tx_urb.len() > frame.bytes.len());
            q_to_tx.push(wrap_rx(&frame.bytes, -42));
        }

        let tx_in: Vec<_> = q_to_tx
            .drain(..)
            .filter_map(|urb| codec.decapsulate_rx(&urb))
            .collect();
        for frame in tx_node.step(now_us, &tx_in) {
            let tx_urb = codec.encapsulate_tx(&frame);
            assert!(tx_urb.len() > frame.bytes.len());
            q_to_rx.push(wrap_rx(&frame.bytes, -42));
        }

        while let Some(ev) = rx_node.poll_receiver_event() {
            match ev {
                UserspaceReceiveEvent::Ask { id, .. } => {
                    assert!(rx_node.accept_ask(id));
                }
                UserspaceReceiveEvent::ReceivedFiles { files, .. } => {
                    received = files;
                }
                UserspaceReceiveEvent::Failed { reason, .. } => {
                    panic!("receiver failed on {}: {reason}", codec.name());
                }
                _ => {}
            }
        }

        if !sent && let Some(BrowseEvent::Found(svc)) = tx_node.poll_browse_event() {
            tx_node
                .start_send_files(svc.addr, svc.port, svc.flags, "USB Sender", &payload)
                .unwrap();
            sent = true;
        }
        if sent && outcome.is_none() {
            outcome = tx_node.take_transfer_outcome();
        }
        if outcome.is_some() && !received.is_empty() {
            break;
        }
        now_us += 2_000;
    }

    assert_eq!(outcome, Some(Outcome::Delivered), "{}", codec.name());
    assert_eq!(received, payload, "{}", codec.name());
}
