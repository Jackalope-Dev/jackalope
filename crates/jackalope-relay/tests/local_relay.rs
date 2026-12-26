//! End to end against a running relay Worker. Ignored by default; from the repository root:
//!
//! ```text
//! pnpm --filter @jackalope/relay exec wrangler dev --port 8799
//! cargo test --manifest-path crates/jackalope-relay/Cargo.toml --test local_relay -- --ignored --nocapture
//! ```
//!
//! `RELAY_TEST_URL` names another relay (default `ws://127.0.0.1:8799`).

use jackalope_relay::{
    host, ClientError, ClientOptions, HostKeys, HostOptions, HostReply, HostRequest, HostState,
    Outcome, RelayClient,
};
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};

const CODE: &str = "ABCDEFGHJK";
const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const WAIT: Duration = Duration::from_secs(30);

/// Stands in for the desktop's pair, request and attach routes.
async fn stub(request: HostRequest) -> HostReply {
    let reply = |status: u16, body: Value, outcome| HostReply {
        status,
        body,
        outcome,
    };
    if request.path == "/api/pair" {
        return if request.body["code"] == CODE {
            reply(
                200,
                json!({"id": "device-1", "token": TOKEN, "shortCode": request.short_code}),
                Outcome::Authenticated,
            )
        } else {
            reply(403, json!({"error": "declined"}), Outcome::Rejected)
        };
    }
    if request.token.as_deref() != Some(TOKEN) {
        return reply(401, json!({"error": "unpaired"}), Outcome::Rejected);
    }
    match request.path.as_str() {
        "/api/request" if request.body["action"] == "large" => reply(
            200,
            json!({"text": "y".repeat(1_000_000)}),
            Outcome::Authenticated,
        ),
        "/api/request" => reply(
            200,
            json!({"action": request.body["action"]}),
            Outcome::Authenticated,
        ),
        "/api/attach" => reply(
            200,
            json!({"bytes": request.body["data"].as_str().map_or(0, str::len)}),
            Outcome::Authenticated,
        ),
        _ => reply(404, json!({"error": "not found"}), Outcome::Neutral),
    }
}

async fn connected(state: &mut tokio::sync::watch::Receiver<HostState>) {
    tokio::time::timeout(WAIT, state.wait_for(|state| *state == HostState::Connected))
        .await
        .expect("the host attaches to the relay")
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs a relay: see the module comment"]
async fn pairs_requests_attaches_and_reconnects_through_a_local_relay() {
    let relay = std::env::var("RELAY_TEST_URL").unwrap_or_else(|_| "ws://127.0.0.1:8799".into());
    let keys = Arc::new(HostKeys::generate().unwrap());
    let mut options = HostOptions::new(relay.clone(), keys.clone());
    options.auth_timeout = Duration::from_secs(3);
    let (control, attachment) = host(options, Arc::new(|request| Box::pin(stub(request))));
    tokio::spawn(attachment);
    let mut state = control.subscribe();
    connected(&mut state).await;
    println!("host attached as a new identity");

    let client_options =
        ClientOptions::new(relay.clone(), keys.host_id(), *keys.noise_public_key());
    let client = RelayClient::connect(client_options.clone()).await.unwrap();
    assert_eq!(client.short_code().len(), 6);

    let refused = client
        .request(
            "/api/pair",
            None,
            json!({"code": "WRONG", "name": "Phone"}),
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(refused.status, 403);
    let paired = client
        .request(
            "/api/pair",
            None,
            json!({"code": CODE, "name": "Phone"}),
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(paired.status, 200);
    assert_eq!(paired.body["token"], TOKEN);
    assert_eq!(paired.body["shortCode"], client.short_code());
    println!("paired; both ends derived the same verification code");

    let snapshot = client
        .request(
            "/api/request",
            Some(TOKEN),
            json!({"action": "snapshot"}),
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(
        (snapshot.status, &snapshot.body["action"]),
        (200, &json!("snapshot"))
    );
    println!("request answered: status {}", snapshot.status);

    let photo = "x".repeat(3_800_000);
    let attached = client
        .request(
            "/api/attach",
            Some(TOKEN),
            json!({"action": "attach", "data": photo}),
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(
        (attached.status, &attached.body["bytes"]),
        (200, &json!(3_800_000))
    );
    println!(
        "attach-sized body delivered: {} bytes in {} frames",
        photo.len(),
        photo.len() / 65_513 + 1
    );

    let large = client
        .request(
            "/api/request",
            Some(TOKEN),
            json!({"action": "large"}),
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(large.body["text"].as_str().unwrap().len(), 1_000_000);
    println!("multi-frame response reassembled: 1000000 bytes");

    let (first, second) = tokio::join!(
        client.request("/api/request", Some(TOKEN), json!({"action": "one"}), WAIT),
        client.request("/api/request", Some(TOKEN), json!({"action": "two"}), WAIT),
    );
    assert_eq!(first.unwrap().body["action"], "one");
    assert_eq!(second.unwrap().body["action"], "two");

    let wrong = RelayClient::connect(client_options.clone()).await.unwrap();
    for attempt in 1..=5 {
        let reply = wrong
            .request(
                "/api/request",
                Some("wrong-token"),
                json!({"action": "snapshot"}),
                WAIT,
            )
            .await
            .unwrap();
        assert_eq!(reply.status, 401, "attempt {attempt}");
    }
    let dropped = wrong
        .request(
            "/api/request",
            Some("wrong-token"),
            json!({"action": "snapshot"}),
            WAIT,
        )
        .await
        .err()
        .expect("the host drops a client after repeated refused tokens");
    assert!(
        matches!(dropped, ClientError::Refused | ClientError::NotSent),
        "{dropped:?}"
    );
    println!("wrong token: 401 five times, then the host dropped the client ({dropped:?})");

    let silent = RelayClient::connect(client_options.clone()).await.unwrap();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(
        !silent.is_open(),
        "a client that never authenticates is dropped"
    );
    println!("unauthenticated client dropped at the deadline");

    let mut other = client_options.clone();
    other.host_key = *HostKeys::generate().unwrap().noise_public_key();
    let untrusted = RelayClient::connect(other).await.err().unwrap();
    assert!(
        matches!(untrusted, ClientError::Refused | ClientError::Untrusted),
        "{untrusted:?}"
    );
    println!("a client pinning another host key cannot complete the handshake ({untrusted:?})");

    control.reconnect();
    let offline = client
        .request(
            "/api/request",
            Some(TOKEN),
            json!({"action": "snapshot"}),
            WAIT,
        )
        .await;
    if let Some(error) = offline.as_ref().err() {
        assert!(
            matches!(
                error,
                ClientError::Offline | ClientError::NotSent | ClientError::Closed(_)
            ),
            "{error:?}"
        );
    }
    tokio::time::timeout(WAIT, async {
        while client.is_open() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the old session ends when the host socket drops");
    connected(&mut state).await;
    let again = RelayClient::connect(client_options.clone()).await.unwrap();
    assert_ne!(again.short_code(), "", "a new session has new keys");
    let after = again
        .request(
            "/api/request",
            Some(TOKEN),
            json!({"action": "after"}),
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(after.body["action"], "after");
    println!("host socket dropped; host reattached and a new client session answered");

    control.stop();
    tokio::time::timeout(WAIT, state.wait_for(|state| *state == HostState::Stopped))
        .await
        .unwrap()
        .unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let gone = RelayClient::connect(client_options).await.err().unwrap();
    assert_eq!(gone, ClientError::Offline);
    assert_eq!(
        gone.message(),
        "This computer is offline. Open Jackalope on it and try again."
    );
    println!("host stopped; a client is told the computer is offline");
}
