//! Reproduces every known answer in `packages/contracts/test/relay-vectors.json`.

use crate::{noise, proto::*};
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!(
        "../../../packages/contracts/test/relay-vectors.json"
    ))
    .unwrap()
}
fn unhex(value: &Value) -> Vec<u8> {
    let text = value.as_str().unwrap();
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn keys(v: &Value) -> HostKeys {
    HostKeys::from_private(
        &unhex(&v["input"]["host"]["signingPrivateKey"]),
        &unhex(&v["input"]["host"]["noisePrivateKey"]),
    )
    .unwrap()
}

#[test]
fn host_identity_and_authentication() {
    let v = vectors();
    let keys = keys(&v);
    let expected = &v["expected"];
    assert_eq!(
        hex(keys.signing_public_key()),
        expected["host"]["signingPublicKey"]
    );
    assert_eq!(
        hex(keys.noise_public_key()),
        expected["host"]["noisePublicKey"]
    );
    assert_eq!(keys.host_id(), expected["host"]["hostId"]);
    assert!(is_host_id(keys.host_id()));
    let frame = keys
        .auth_frame(&unhex(&v["input"]["attach"]["nonce"]))
        .unwrap();
    assert_eq!(hex(&frame), expected["attach"]["authFrame"]);
    let request = &v["input"]["request"];
    assert_eq!(
        keys.sign_request(
            request["method"].as_str().unwrap(),
            request["url"].as_str().unwrap(),
            request["body"].as_str().unwrap().as_bytes(),
            request["timestamp"].as_u64().unwrap(),
        )
        .unwrap(),
        expected["request"]["authorization"]
    );
    assert_eq!(
        format!("{keys:?}"),
        format!("HostKeys {{ host_id: {:?}, .. }}", keys.host_id())
    );
    let restored = HostKeys::from_stored(&keys.to_stored()).unwrap();
    assert_eq!(restored.host_id(), keys.host_id());
    assert_eq!(restored.noise_public_key(), keys.noise_public_key());
    assert!(HostKeys::from_stored(b"{}").is_err());
}

#[test]
fn snow_reproduces_the_noise_vector() {
    let v = vectors();
    let n = &v["noise"];
    assert_eq!(n["protocol_name"], NOISE_PROTOCOL);
    let params: snow::params::NoiseParams = NOISE_PROTOCOL.parse().unwrap();
    let (prologue, remote, init_e, resp_s, resp_e) = (
        unhex(&n["init_prologue"]),
        unhex(&n["init_remote_static"]),
        unhex(&n["init_ephemeral"]),
        unhex(&n["resp_static"]),
        unhex(&n["resp_ephemeral"]),
    );
    let mut initiator = snow::Builder::new(params.clone())
        .remote_public_key(&remote)
        .unwrap()
        .prologue(&prologue)
        .unwrap()
        .fixed_ephemeral_key_for_testing_only(&init_e)
        .build_initiator()
        .unwrap();
    let mut responder = snow::Builder::new(params)
        .local_private_key(&resp_s)
        .unwrap()
        .prologue(&prologue)
        .unwrap()
        .fixed_ephemeral_key_for_testing_only(&resp_e)
        .build_responder()
        .unwrap();
    let messages = n["messages"].as_array().unwrap();
    let mut wire = vec![0; 65535];
    let mut plain = vec![0; 65535];
    for (index, message) in messages.iter().take(2).enumerate() {
        let (from, to) = if index == 0 {
            (&mut initiator, &mut responder)
        } else {
            (&mut responder, &mut initiator)
        };
        let payload = unhex(&message["payload"]);
        let written = from.write_message(&payload, &mut wire).unwrap();
        assert_eq!(
            hex(&wire[..written]),
            message["ciphertext"],
            "handshake {index}"
        );
        let read = to.read_message(&wire[..written], &mut plain).unwrap();
        assert_eq!(&plain[..read], payload);
    }
    assert_eq!(hex(initiator.get_handshake_hash()), n["handshake_hash"]);
    assert_eq!(hex(responder.get_handshake_hash()), n["handshake_hash"]);
    let mut initiator = initiator.into_transport_mode().unwrap();
    let mut responder = responder.into_transport_mode().unwrap();
    for (index, message) in messages.iter().enumerate().skip(2) {
        let (from, to) = if index % 2 == 0 {
            (&mut initiator, &mut responder)
        } else {
            (&mut responder, &mut initiator)
        };
        let payload = unhex(&message["payload"]);
        let written = from.write_message(&payload, &mut wire).unwrap();
        assert_eq!(
            hex(&wire[..written]),
            message["ciphertext"],
            "transport {index}"
        );
        let read = to.read_message(&wire[..written], &mut plain).unwrap();
        assert_eq!(&plain[..read], payload);
    }
}

#[test]
fn channel_handshake_transport_and_framing() {
    let v = vectors();
    let keys = keys(&v);
    let input = &v["input"]["channel"];
    let expected = &v["expected"]["channel"];
    assert_eq!(hex(&prologue(keys.host_id())), expected["prologue"]);
    let (initiator, message1) = noise::Initiator::start_with(
        keys.host_id(),
        keys.noise_public_key(),
        Some(&unhex(&input["clientEphemeral"])),
    )
    .unwrap();
    assert_eq!(hex(&message1), expected["message1"]);
    let (message2, mut host) = noise::respond_with(
        keys.host_id(),
        keys.noise_private_key(),
        &message1,
        Some(&unhex(&input["hostEphemeral"])),
    )
    .unwrap();
    assert_eq!(hex(&message2), expected["message2"]);
    let mut client = initiator.finish(&message2).unwrap();
    assert_eq!(hex(client.handshake_hash()), expected["handshakeHash"]);
    assert_eq!(hex(host.handshake_hash()), expected["handshakeHash"]);
    assert_eq!(client.short_code(), expected["shortCode"]);
    assert_eq!(host.short_code(), expected["shortCode"]);

    let request: RequestEnvelope = serde_json::from_value(input["request"].clone()).unwrap();
    let frames = message_frames(channel::REQUEST, 1, &request).unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(hex(&frames[0]), expected["requestFrame"]);
    let sealed = client.encrypt(&frames[0]).unwrap();
    assert_eq!(hex(&sealed), expected["requestCiphertext"]);
    let opened = decode_channel_frame(&host.decrypt(&sealed).unwrap()).unwrap();
    assert_eq!(
        (opened.kind, opened.stream, opened.fin),
        (channel::REQUEST, 1, true)
    );

    let response: ResponseEnvelope = serde_json::from_value(input["response"].clone()).unwrap();
    let frames = message_frames(channel::RESPONSE, 1, &response).unwrap();
    assert_eq!(hex(&frames[0]), expected["responseFrame"]);
    let sealed = host.encrypt(&frames[0]).unwrap();
    assert_eq!(hex(&sealed), expected["responseCiphertext"]);
    let opened = decode_channel_frame(&client.decrypt(&sealed).unwrap()).unwrap();
    let mut assembler = Assembler::default();
    let whole = assembler.push(opened).unwrap().unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&whole).unwrap(),
        input["response"]
    );
    // Counters are implicit: a repeated message no longer decrypts.
    assert!(client.decrypt(&sealed).is_err());
}

#[test]
fn a_handshake_for_another_host_or_key_fails() {
    let v = vectors();
    let keys = keys(&v);
    let (_, message1) =
        noise::Initiator::start("AAAAAAAAAAAAAAAAAAAAAA", keys.noise_public_key()).unwrap();
    assert!(noise::respond(keys.host_id(), keys.noise_private_key(), &message1).is_err());
    let other = HostKeys::generate().unwrap();
    let (_, message1) = noise::Initiator::start(keys.host_id(), other.noise_public_key()).unwrap();
    assert!(noise::respond(keys.host_id(), keys.noise_private_key(), &message1).is_err());
    let (initiator, message1) =
        noise::Initiator::start(keys.host_id(), keys.noise_public_key()).unwrap();
    let (mut message2, _) =
        noise::respond(keys.host_id(), keys.noise_private_key(), &message1).unwrap();
    *message2.last_mut().unwrap() ^= 1;
    assert!(initiator.finish(&message2).is_err());
}

#[test]
fn relay_frames_offer_and_push() {
    let v = vectors();
    let keys = keys(&v);
    let expected = &v["expected"];
    assert_eq!(
        hex(&host_data(0x0102_0304, &[0xaa, 0xbb, 0xcc])),
        expected["relayFrames"]["hostData"]
    );
    assert_eq!(
        hex(&host_close(0x0102_0304, 0x1133)),
        expected["relayFrames"]["hostClose"]
    );
    assert_eq!(
        hex(&client_data(&[0xaa, 0xbb, 0xcc])),
        expected["relayFrames"]["clientData"]
    );

    let input = &v["input"]["offer"];
    let offer = RelayOffer {
        v: 1,
        relay: input["relay"].as_str().unwrap().into(),
        host_id: keys.host_id().into(),
        host_key: to_base64url(keys.noise_public_key()),
        code: input["code"].as_str().map(Into::into),
        name: None,
        direct: None,
        expires_at: input["expiresAt"].as_i64(),
    };
    let encoded = offer.encode().unwrap();
    assert_eq!(encoded, expected["offer"]["encoded"]);
    for text in [
        encoded.clone(),
        format!("p={encoded}"),
        format!("jackalope://pair#p={encoded}"),
        format!("https://example.test/pair?x=1#a=b&p={encoded}"),
    ] {
        assert!(RelayOffer::decode(&text).unwrap() == offer, "{text}");
    }
    assert_eq!(offer.host_key_bytes().unwrap(), *keys.noise_public_key());
    assert!(RelayOffer::decode("p=bm90LWpzb24").is_err());
    let mut plain = offer.clone();
    plain.relay = "ws://relay.example".into();
    assert!(plain.encode().is_err(), "a relay must use wss off loopback");

    let push = &v["input"]["push"];
    let json = br#"{"title":"Review ready","runId":"run-1"}"#;
    let sealed = seal_push(
        &unhex(&push["key"]),
        json,
        unhex(&push["nonce"]).try_into().unwrap(),
    )
    .unwrap();
    assert_eq!(hex(&sealed), expected["push"]["sealed"]);
    assert_eq!(open_push(&unhex(&push["key"]), &sealed).unwrap(), json);
}

#[test]
fn messages_split_and_reassemble_within_limits() {
    let body = Value::String("x".repeat(CHANNEL_MAX_CHUNK * 2 + 10));
    let frames = message_frames(channel::RESPONSE, 3, &body).unwrap();
    assert_eq!(frames.len(), 3);
    let mut assembler = Assembler::default();
    let mut whole = None;
    for frame in &frames {
        assert!(whole.is_none());
        whole = assembler
            .push(decode_channel_frame(frame).unwrap())
            .unwrap();
    }
    assert_eq!(
        serde_json::from_slice::<Value>(&whole.unwrap()).unwrap(),
        body
    );
    assert!(message_frames(
        channel::REQUEST,
        1,
        &Value::String("x".repeat(CHANNEL_MAX_MESSAGE))
    )
    .is_err());
    assert!(
        decode_channel_frame(&[1, 2, 0, 0, 0, 1]).is_err(),
        "unknown flags are refused"
    );
    let mut assembler = Assembler::default();
    for stream in 0..CHANNEL_MAX_STREAMS as u32 {
        let frame = encode_channel_frame(channel::REQUEST, stream * 2 + 1, false, b"{").unwrap();
        assert!(assembler
            .push(decode_channel_frame(&frame).unwrap())
            .unwrap()
            .is_none());
    }
    let extra = encode_channel_frame(channel::REQUEST, 99, false, b"{").unwrap();
    assert!(assembler
        .push(decode_channel_frame(&extra).unwrap())
        .is_err());
}

#[test]
fn the_pacer_waits_once_the_allowance_is_spent() {
    let start = std::time::Instant::now();
    let mut pacer = Pacer::new(600_000, start);
    assert!(pacer.reserve(400_000, start).is_zero());
    assert!(pacer.reserve(50_000, start).is_zero());
    let wait = pacer.reserve(10_000, start);
    assert_eq!(
        wait.as_millis(),
        1000,
        "10,000 bytes over at 10 bytes per millisecond"
    );
    assert!(pacer
        .reserve(1, start + std::time::Duration::from_secs(120))
        .is_zero());
}
