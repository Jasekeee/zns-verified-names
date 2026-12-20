//! Offline scenario tests: a chain-derived registry (fixture rows) against the
//! mock resolver in every mode. No network access.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::Duration;

use crate::audit::{audit, compare, EntryStatus};
use crate::local::{LocalRegistry, Record};
use crate::mock::{serve, MockState, Mode};
use crate::networks::TESTNET;
use crate::remote::{RemoteResolver, RemoteSnapshot};
use crate::resolve::{resolve, ResolveError};

const HEIGHT: u32 = 4_762_740;

/// Real testnet registrations (light.zcash.me/zns-testnet, 2026-12-19).
fn fixture() -> Vec<Record> {
    vec![
        Record {
            name: "almatymeetup".into(),
            address: "utest1ht8rwfa5jrac5j3yth40n64wlfhm45xnyxhnfgtxv2a6cz2yd3k0cpsupj83qael3zhm7avqtjcrrxkcm378p6xfd5jqav2hzs9d67sc".into(),
            txid: "97de0167b6a57471a73c8d2330143183e62cd6133d0a29d0d985ebcbb391042a".into(),
            height: 4_756_701,
            last_action: "claim".into(),
            expires_at: "1829098142".into(),
        },
        Record {
            name: "almatyvoter".into(),
            address: "utest1ht8rwfa5jrac5j3yth40n64wlfhm45xnyxhnfgtxv2a6cz2yd3k0cpsupj83qael3zhm7avqtjcrrxkcm378p6xfd5jqav2hzs9d67sc".into(),
            txid: "370fcf05e9994364aef3ea3cf0211c936d7cf41dd0d3c245731562773b23f449".into(),
            height: 4_756_391,
            last_action: "claim".into(),
            expires_at: "1829090634".into(),
        },
        Record {
            name: "astanavoter".into(),
            address: "utest13f9c2252m6mjqc0yc4m4vhtrqupnp2edy9qj37crawasjnwyfumpajup7khnf6ycctqyhfd94vnfwwuht2l2g9hc03wr3l4d8gt3d6nx".into(),
            txid: "8b9138c3f23641279ba4235ffbb61612237d25aa04933df5bd4daec45a099559".into(),
            height: 4_756_439,
            last_action: "claim".into(),
            expires_at: "1829091686".into(),
        },
    ]
}

const OTHER_ADDR: &str = "utest13f9c2252m6mjqc0yc4m4vhtrqupnp2edy9qj37crawasjnwyfumpajup7khnf6ycctqyhfd94vnfwwuht2l2g9hc03wr3l4d8gt3d6nx";

fn local(dir: &tempfile::TempDir) -> LocalRegistry {
    LocalRegistry::with_records_for_test(TESTNET, &dir.path().join("r.sqlite"), &fixture(), HEIGHT)
}

async fn mock(mode: Mode, records: Vec<Record>) -> (RemoteResolver, tokio::task::JoinHandle<()>) {
    let state = MockState {
        records,
        viewing_key: TESTNET.registry_ufvk.to_string(),
        synced_height: u64::from(HEIGHT),
        mode,
    };
    let (addr, h) = serve(state, SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("bind");
    (
        RemoteResolver::new(format!("http://{addr}"), Duration::from_secs(5)),
        h,
    )
}

async fn snap(remote: &RemoteResolver) -> Option<RemoteSnapshot> {
    remote.snapshot().await.ok()
}

fn evil() -> Mode {
    Mode::Evil {
        target: "almatymeetup".into(),
        evil_address: OTHER_ADDR.into(),
    }
}

#[tokio::test]
async fn local_registry_answers_without_any_resolver() {
    let dir = tempfile::tempdir().unwrap();
    let r = resolve(&local(&dir), "AlmatyMeetup.zec", None).expect("verified");
    assert_eq!(r.record.name, "almatymeetup");
    assert_eq!(r.verified_at_height, HEIGHT);
    assert_eq!(r.resolver_agrees, None);
}

#[tokio::test]
async fn honest_resolver_agrees() {
    let dir = tempfile::tempdir().unwrap();
    let (remote, _h) = mock(Mode::Honest, fixture()).await;
    let r = resolve(&local(&dir), "almatymeetup", snap(&remote).await.as_ref()).expect("verified");
    assert_eq!(r.resolver_agrees, Some(true));
    let report = audit(
        &local(&tempfile::tempdir().unwrap()),
        &snap(&remote).await.expect("snapshot"),
    )
    .unwrap();
    assert!(report.is_clean());
    assert_eq!(report.counts(), (3, 0, 0));
}

#[tokio::test]
async fn evil_resolver_is_refused_and_flagged() {
    let dir = tempfile::tempdir().unwrap();
    let reg = local(&dir);
    let (remote, _h) = mock(evil(), fixture()).await;
    match resolve(&reg, "almatymeetup", snap(&remote).await.as_ref()) {
        Err(ResolveError::ResolverDisagrees {
            fields,
            chain,
            resolver,
            ..
        }) => {
            assert_eq!(fields, vec!["address"]);
            assert_eq!(resolver.unwrap().address, OTHER_ADDR);
            assert_ne!(chain.unwrap().address, OTHER_ADDR);
        }
        other => panic!("expected refusal, got {other:?}"),
    }
    // Names the attacker did not touch still verify.
    assert!(resolve(&reg, "astanavoter", snap(&remote).await.as_ref()).is_ok());
    let report = audit(&reg, &snap(&remote).await.expect("snapshot")).unwrap();
    assert!(!report.is_clean());
    assert_eq!(report.counts(), (2, 1, 0));
}

#[tokio::test]
async fn wrong_registry_key_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (remote, _h) = mock(Mode::WrongKey, fixture()).await;
    let err = resolve(&local(&dir), "almatymeetup", snap(&remote).await.as_ref()).unwrap_err();
    assert!(matches!(err, ResolveError::ResolverKeyMismatch { .. }));
    let report = audit(
        &local(&tempfile::tempdir().unwrap()),
        &snap(&remote).await.expect("snapshot"),
    )
    .unwrap();
    assert!(!report.viewing_key_matches_pinned);
    assert!(!report.is_clean());
}

#[tokio::test]
async fn unreachable_resolver_does_not_block_the_chain_answer() {
    let dir = tempfile::tempdir().unwrap();
    let (remote, _h) = mock(Mode::Down, fixture()).await;
    let r =
        resolve(&local(&dir), "almatymeetup", snap(&remote).await.as_ref()).expect("chain answer");
    assert_eq!(r.resolver_agrees, None);
}

#[tokio::test]
async fn resolver_inventing_a_name_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut served = fixture();
    served.push(Record {
        name: "fakebank".into(),
        address: OTHER_ADDR.into(),
        txid: "11".repeat(32),
        height: HEIGHT - 10,
        last_action: "claim".into(),
        expires_at: "none".into(),
    });
    let (remote, _h) = mock(Mode::Honest, served).await;
    let err = resolve(&local(&dir), "fakebank", snap(&remote).await.as_ref()).unwrap_err();
    assert!(
        matches!(err, ResolveError::ResolverDisagrees { ref fields, .. } if fields == &vec!["missing"])
    );
}

#[tokio::test]
async fn resolver_hiding_a_name_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let served: Vec<Record> = fixture()
        .into_iter()
        .filter(|r| r.name != "astanavoter")
        .collect();
    let (remote, _h) = mock(Mode::Honest, served).await;
    let err = resolve(&local(&dir), "astanavoter", snap(&remote).await.as_ref()).unwrap_err();
    assert!(matches!(err, ResolveError::ResolverDisagrees { .. }));
}

#[tokio::test]
async fn unregistered_and_unsynced_are_refusals() {
    let dir = tempfile::tempdir().unwrap();
    let err = resolve(&local(&dir), "nobodyhere", None).unwrap_err();
    assert!(matches!(
        err,
        ResolveError::NotRegistered {
            verified_at_height: HEIGHT,
            ..
        }
    ));

    let fresh = LocalRegistry::open(TESTNET, dir.path().join("fresh.sqlite")).unwrap();
    let err = resolve(&fresh, "almatymeetup", None).unwrap_err();
    assert!(matches!(err, ResolveError::NotSynced));

    let err = resolve(&local(&tempfile::tempdir().unwrap()), "al-ice", None).unwrap_err();
    assert!(matches!(err, ResolveError::InvalidName(_)));
}

#[tokio::test]
async fn a_record_the_two_checks_disagree_on_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let reg = local(&dir);
    let rec = fixture().remove(0);
    reg.mark_disputed_for_test(&rec.name, &rec.txid, rec.height);
    let err = resolve(&reg, &rec.name, None).unwrap_err();
    assert!(matches!(
        err,
        ResolveError::Disputed {
            engine: true,
            zns_verify: false,
            ..
        }
    ));
    // Other names are unaffected.
    assert!(resolve(&reg, "astanavoter", None).is_ok());
    let (checked, disputed) = reg.second_opinion().unwrap();
    assert_eq!((checked, disputed.len()), (1, 1));
}

#[test]
fn records_newer_than_local_sync_are_pending_not_alarms() {
    let chain: BTreeMap<String, Record> =
        fixture().into_iter().map(|r| (r.name.clone(), r)).collect();
    let mut served = chain.clone();
    let mut fresh = served["almatymeetup"].clone();
    fresh.address = OTHER_ADDR.into();
    fresh.height = HEIGHT + 3;
    fresh.last_action = "update".into();
    served.insert(fresh.name.clone(), fresh);
    let entries = compare(&chain, &served, HEIGHT);
    let e = entries.iter().find(|e| e.name == "almatymeetup").unwrap();
    assert!(matches!(e.status, EntryStatus::AheadOfLocalSync { .. }));
    assert!(!e.status.is_alarm());
}

#[test]
fn a_registry_file_for_another_network_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("r.sqlite");
    drop(LocalRegistry::with_records_for_test(
        TESTNET,
        &path,
        &fixture(),
        HEIGHT,
    ));
    assert!(LocalRegistry::open(crate::networks::MAINNET, &path).is_err());
}

#[test]
fn pinned_keys_decode_for_their_networks() {
    use zcash_protocol::consensus::Network;
    for net in [crate::networks::MAINNET, TESTNET] {
        let ufvk = seer_sync::UnifiedFullViewingKey::decode(&net.network, net.registry_ufvk)
            .expect("pinned UFVK decodes");
        assert!(
            ufvk.orchard().is_some(),
            "{} key has an Orchard component",
            net.name
        );
        let _: Network = net.network;
    }
}

/// The transport-agnostic path a wallet uses (its own POST, e.g. over Nym).
#[tokio::test]
async fn snapshot_with_any_transport_and_a_bounded_page_count() {
    use crate::remote::{request_body, snapshot_with, RemoteError, PAGE};
    use serde_json::json;

    let records = fixture();
    let status = json!({"jsonrpc":"2.0","id":1,"result":{
        "synced_height": HEIGHT, "synced": true, "viewing_key": TESTNET.registry_ufvk}});
    let page = |n: usize| {
        let rows: Vec<_> = (0..n)
            .map(|i| {
                let r = &records[i % records.len()];
                json!({"name": format!("{}{i}", r.name), "address": r.address, "txid": r.txid,
                       "height": r.height, "last_action": r.last_action, "expires_at": r.expires_at})
            })
            .collect();
        json!({"jsonrpc":"2.0","id":1,"result": rows})
            .to_string()
            .into_bytes()
    };
    let status_req = request_body("status", None);
    let answer = |full: bool| {
        let status = status.to_string().into_bytes();
        let status_req = status_req.clone();
        move |body: Vec<u8>| {
            let out = if body == status_req {
                status.clone()
            } else {
                page(if full { PAGE } else { 3 })
            };
            async move { Ok::<_, RemoteError>(out) }
        }
    };
    let snap = snapshot_with("mem://resolver", answer(false))
        .await
        .expect("snapshot");
    assert_eq!(snap.records.len(), 3);
    assert_eq!(
        snap.status.viewing_key.as_deref(),
        Some(TESTNET.registry_ufvk)
    );
    // A resolver that always returns a full page is cut off, not followed forever.
    let endless = snapshot_with("mem://resolver", answer(true)).await;
    assert!(matches!(endless, Err(RemoteError::Malformed(_))));
}

#[test]
fn a_snapshot_with_the_wrong_sha256_is_refused_before_use() {
    let dir = tempfile::tempdir().unwrap();
    let snap = dir.path().join("snap.sqlite");
    drop(LocalRegistry::with_records_for_test(
        TESTNET,
        &snap,
        &fixture(),
        HEIGHT,
    ));
    let target = dir.path().join("run.sqlite");
    let err = LocalRegistry::open_from_snapshot(TESTNET, &snap, &"0".repeat(64), &target).err();
    assert!(matches!(
        err,
        Some(crate::local::LocalError::SnapshotHash { .. })
    ));
    assert!(!target.exists(), "nothing installed");

    use sha2::{Digest, Sha256};
    let sha = hex::encode(Sha256::digest(std::fs::read(&snap).unwrap()));
    let (reg, floor) = LocalRegistry::open_from_snapshot(TESTNET, &snap, &sha, &target).unwrap();
    assert_eq!(floor, HEIGHT);
    assert_eq!(reg.all().unwrap().len(), fixture().len());
}

#[tokio::test]
async fn a_lookalike_claimed_earlier_shadows_the_newer_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut records = fixture();
    // An attacker claims a1matymeetup after almatymeetup, bound elsewhere.
    records.push(Record {
        name: "a1matymeetup".into(),
        address: OTHER_ADDR.into(),
        txid: "22".repeat(32),
        height: HEIGHT - 5,
        last_action: "claim".into(),
        expires_at: "none".into(),
    });
    let reg = LocalRegistry::with_records_for_test(
        TESTNET,
        &dir.path().join("r.sqlite"),
        &records,
        HEIGHT,
    );
    reg.add_claim_event_for_test("almatymeetup", 4_756_701);
    reg.add_claim_event_for_test("a1matymeetup", HEIGHT - 5);

    let attacker = resolve(&reg, "a1matymeetup", None).expect("registered");
    let shadows: Vec<_> = attacker
        .shadowed_by_older()
        .iter()
        .map(|l| l.name.clone())
        .collect();
    assert_eq!(shadows, vec!["almatymeetup".to_string()]);

    let original = resolve(&reg, "almatymeetup", None).expect("registered");
    assert_eq!(original.lookalikes.len(), 1, "warned about the newcomer");
    assert!(
        original.shadowed_by_older().is_empty(),
        "the original is not shadowed"
    );

    match resolve(&reg, "a1matymeetupp", None) {
        Err(ResolveError::NotRegistered { did_you_mean, .. }) => {
            assert!(did_you_mean.iter().any(|l| l.name == "a1matymeetup"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn offline_answers_carry_their_height_and_refuse_when_stale() {
    use crate::local::LocalError;
    use std::time::Duration;
    let dir = tempfile::tempdir().unwrap();
    let reg = local(&dir);
    assert!(matches!(
        reg.fresh_enough(Duration::from_secs(3600)),
        Err(LocalError::NeverSynced)
    ));
    reg.set_last_sync_for_test(HEIGHT, 600);
    let (height, age) = reg.fresh_enough(Duration::from_secs(3600)).expect("fresh");
    assert_eq!(height, HEIGHT);
    assert!((600..700).contains(&age));
    assert!(matches!(
        reg.fresh_enough(Duration::from_secs(60)),
        Err(LocalError::Stale { height: HEIGHT, .. })
    ));
}

#[tokio::test]
async fn json_output_for_answers_and_refusals() {
    let dir = tempfile::tempdir().unwrap();
    let reg = local(&dir);
    let (honest, _h1) = mock(Mode::Honest, fixture()).await;
    let ok = resolve(&reg, "almatymeetup", snap(&honest).await.as_ref())
        .unwrap()
        .to_json();
    assert_eq!(ok["ok"], true);
    assert_eq!(ok["safe_to_pay"], true);
    assert_eq!(ok["address"], fixture()[0].address);
    assert_eq!(ok["txid"], fixture()[0].txid);
    assert_eq!(ok["resolver_agrees"], true);

    let (liar, _h2) = mock(evil(), fixture()).await;
    let err = resolve(&reg, "almatymeetup", snap(&liar).await.as_ref())
        .unwrap_err()
        .to_json();
    assert_eq!(err["ok"], false);
    assert_eq!(err["safe_to_pay"], false);
    assert_eq!(err["code"], "resolver_disagrees");
    assert_eq!(err["fields"][0], "address");
    assert_eq!(err["chain"]["address"], fixture()[0].address);
    assert_eq!(err["resolver_record"]["address"], OTHER_ADDR);

    let missing = resolve(&reg, "a1matymeetup", None).unwrap_err().to_json();
    assert_eq!(missing["code"], "not_registered");
    assert_eq!(missing["did_you_mean"][0]["name"], "almatymeetup");
}

#[tokio::test]
async fn whois_flags_false_and_hidden_labels() {
    let dir = tempfile::tempdir().unwrap();
    let reg = local(&dir);
    let almaty = fixture()[0].address.clone();

    let plain = crate::whois::whois(&reg, &almaty, None).unwrap();
    let names: Vec<_> = plain
        .verified_names
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(names, vec!["almatymeetup", "almatyvoter"]);
    assert_eq!(plain.resolver_honest, None);

    let (honest, _h1) = mock(Mode::Honest, fixture()).await;
    let ok = crate::whois::whois(&reg, &almaty, snap(&honest).await.as_ref()).unwrap();
    assert_eq!(ok.resolver_honest, Some(true));

    // The liar moves almatymeetup to OTHER_ADDR: that address gets a false
    // label, and almatymeetup goes missing from its real address.
    let (liar, _h2) = mock(evil(), fixture()).await;
    let s = snap(&liar).await;
    let at_other = crate::whois::whois(&reg, OTHER_ADDR, s.as_ref()).unwrap();
    assert_eq!(at_other.resolver_honest, Some(false));
    assert_eq!(at_other.false_labels.len(), 1);
    assert_eq!(at_other.false_labels[0].name, "almatymeetup");
    assert_eq!(
        at_other.false_labels[0].chain_address.as_deref(),
        Some(almaty.as_str())
    );
    let at_real = crate::whois::whois(&reg, &almaty, s.as_ref()).unwrap();
    assert_eq!(at_real.hidden, vec!["almatymeetup".to_string()]);
    let json = serde_json::to_value(&at_other).unwrap();
    assert_eq!(json["false_labels"][0]["name"], "almatymeetup");
}
