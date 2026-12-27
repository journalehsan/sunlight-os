use super::*;
use std::{path::PathBuf, println, time::Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use WiseOwlConversationUiResponse as Reply;

async fn turn(socket: PathBuf, conversation_id: u64, id: u64, text: &str) -> Reply {
    let request = ConsoleUiRequestWire {
        session_id: 7,
        conversation_id,
        request_id: id,
        runtime_snapshot_generation: 0,
        command: ConsoleUiCommandWire::SubmitTurn {
            locale: "en".try_into().unwrap(),
            text: text.try_into().unwrap(),
        },
    };
    let timeout_seconds = std::env::var("WISEOWL_LIVE_TURN_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(8)
        .clamp(1, 120);
    tokio::time::timeout(
        std::time::Duration::from_secs(timeout_seconds),
        HostConversationTransport::send(socket, ConversationRequestId(id), request),
    )
    .await
    .unwrap()
}

fn report(label: &str, samples: &mut [u128]) {
    samples.sort_unstable();
    println!(
        "{label} n={} median_us={} p95_us={}",
        samples.len(),
        samples[samples.len() / 2],
        samples[(samples.len() * 95).div_ceil(100) - 1]
    );
}

#[test]
fn linux_complete_frames() {
    wiseowl_runtime::block_on(async {
        let dir = std::env::temp_dir().join(std::format!("owl-wire-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("fixture.sock");
        let listener = tokio::net::UnixListener::bind(&path).unwrap();
        for size in [
            128, 511, 512, 513, 1024, 4096, 16384, 65536, 65537, 0, 1, 2, 3,
        ] {
            let code = "\n```rust\nlet text = \"سلام 🦉\";\n```\n";
            let original = std::format!(
                "{}{}",
                "a".repeat(usize::saturating_sub(size, code.len())),
                code
            );
            let mut times = Vec::new();
            for id in 1..=if size >= 128 { 30 } else { 1 } {
                let body = ConsoleUiResponseWire::assistant_grounded(
                    id + u64::from(size == 2),
                    &original,
                    "TEST",
                    "UTF-8",
                )
                .encode();
                let mut header = BrainIpcHeader {
                    protocol_version: wiseowl_brain::native_ipc::NATIVE_PROTOCOL_VERSION,
                    operation: BrainOp::Reply.as_u16(),
                    flags: 0,
                    request_id: id,
                    body_len: body.len() as u32,
                    reserved: 0,
                };
                if size == 1 {
                    header.request_id += 1;
                }
                if size == 3 {
                    header.body_len = u32::MAX;
                }
                let server = async {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut buf = [0; BRAIN_IPC_HEADER_LEN];
                    stream.read_exact(&mut buf).await.unwrap();
                    let h = BrainIpcHeader::decode(&buf).unwrap();
                    assert_eq!(h.request_id, id);
                    stream
                        .read_exact(&mut vec![0; h.body_len as usize])
                        .await
                        .unwrap();
                    stream.write_all(&header.encode()).await.unwrap();
                    if size != 3 {
                        stream
                            .write_all(&body[..if size == 0 { 5 } else { body.len() }])
                            .await
                            .unwrap();
                    }
                };
                let start = Instant::now();
                let (_, reply) = tokio::join!(server, turn(path.clone(), 1, id, "test"));
                times.push(start.elapsed().as_micros());
                match reply {
                    Reply::AssistantGrounded {
                        body,
                        document_id,
                        section,
                        request_id,
                    } if (128..=65536).contains(&size) => {
                        assert_eq!(body.as_bytes(), original.as_bytes());
                        assert_eq!(body.len(), size);
                        assert_eq!(
                            (document_id.as_str(), section.as_str(), request_id.0),
                            ("TEST", "UTF-8", id)
                        );
                    }
                    Reply::Rejected { code: 413, .. } if size == 65537 => {}
                    Reply::Unavailable if size < 4 => {}
                    _ => panic!("invalid reply for size {size}"),
                }
            }
            report(&std::format!("{size}"), &mut times);
        }
        drop(listener);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    });
}

#[test]
#[ignore = "requires isolated OWL-HOST-01 daemons"]
fn live_linux_chat() {
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    wiseowl_runtime::block_on(async {
        let questions = [
            "hi",
            "Good morning",
            "What is Rust memory safety?",
            "Rust memory safety",
            "What is SunlightOS?",
            "How does SunlightOS IPC use capabilities?",
            "What is Wise Owl architecture?",
            "Compare Wise Owl memory layers and document ingestion",
            "Can you say more about that?",
            "quasar chromodynamics",
            "Compare SunlightOS IPC and networking services using multiple sources",
            "لطفاً امنیت حافظه Rust را به فارسی توضیح بده",
        ];
        for (i, q) in questions.iter().enumerate() {
            let reply = turn(path.clone(), 1, i as u64 + 1, q).await;
            println!("{q} => {reply:?}");
            match reply {
                Reply::AssistantText { text, .. } if i < 2 => assert!(text.starts_with("Hi")),
                Reply::NoRelevantSource { .. } if i == 9 => {}
                Reply::AssistantGrounded {
                    document_id,
                    body,
                    section,
                    ..
                } if i >= 2 && i != 9 => {
                    println!("grounded bytes={}", body.len());
                    let verify = |id: &str, section: &str, excerpt: &str| {
                        let manifest =
                            include_str!("../../../docs/wiseowl/informations/qualification.tsv");
                        let mut fields = manifest
                            .lines()
                            .map(|line| line.split('\t'))
                            .find(|fields| fields.clone().next() == Some(id))
                            .expect("source in manifest");
                        let file = fields.nth(1).unwrap();
                        assert!(matches!(
                            fields.next(),
                            Some("qualified" | "qualified_with_warnings")
                        ));
                        let source = std::fs::read_to_string(
                            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                                .join("../docs/wiseowl/informations")
                                .join(file),
                        )
                        .unwrap();
                        assert!(source.contains(section.split('/').next().unwrap()));
                        if std::env::var_os("WISEOWL_INFERENCE_URL").is_none() {
                            for line in excerpt.lines().filter(|line| !line.is_empty()) {
                                assert!(source.contains(line), "unmatched {id}: {line}");
                            }
                        } else {
                            assert!(!excerpt.trim().is_empty(), "empty generated answer for {id}");
                        }
                    };
                    if body.starts_with("### ") {
                        for part in body.split("### ").skip(1) {
                            let (citation, excerpt) = part.split_once('\n').unwrap();
                            let (id, section) = citation.split_once(" · ").unwrap();
                            verify(id, section, excerpt);
                        }
                    } else {
                        verify(&document_id, &section, &body);
                    }
                    if i == 2 || i == 3 {
                        assert_eq!(document_id, "WOK-RUST-001");
                    }
                    if i == 7 || i == 10 {
                        if std::env::var_os("WISEOWL_INFERENCE_URL").is_none() {
                            assert!(body.matches("### WOK-").count() >= 2);
                        }
                    }
                }
                _ => panic!("unexpected reply for {q}"),
            }
        }
        let (a, b) = tokio::join!(
            turn(path.clone(), 2, 20, questions[2]),
            turn(path.clone(), 3, 20, questions[4])
        );
        assert!(
            matches!(a,Reply::AssistantGrounded{document_id,..} if document_id.starts_with("WOK-RUST"))
        );
        assert!(
            matches!(b,Reply::AssistantGrounded{document_id,..} if document_id.starts_with("WOK-SUN"))
        );
        let follow_up = turn(path.clone(), 3, 21, questions[8]).await;
        assert!(
            matches!(follow_up,Reply::AssistantGrounded{document_id,..} if document_id.starts_with("WOK-SUN"))
        );
        let repeat_count = std::env::var("WISEOWL_LIVE_REPEAT_COUNT")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(100)
            .clamp(1, 100);
        for q in ["hi", questions[2]] {
            let mut times = Vec::new();
            for id in 21..(21 + repeat_count) {
                let start = Instant::now();
                let response = turn(path.clone(), 2, id, q).await;
                times.push(start.elapsed().as_micros());
                assert!(matches!(
                    response,
                    Reply::AssistantText { .. } | Reply::AssistantGrounded { .. }
                ));
            }
            report(q, &mut times);
        }
    });
}

#[test]
#[ignore = "requires isolated OWL-SYNTHESIS-01 daemons"]
fn live_synthesis_workload() {
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    let fixture = include_str!("../../../docs/wiseowl/OWL-SYNTHESIS-01/cases.tsv");
    let external = std::env::var_os("WISEOWL_SYNTHESIS_CASES").map(|path| std::fs::read_to_string(path).unwrap());
    let fixture = external.as_deref().unwrap_or(fixture);
    let cases: Vec<_> = fixture
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    wiseowl_runtime::block_on(async {
        let stub = if std::env::var("WISEOWL_SYNTHESIS_STUB").as_deref() == Ok("1") {
            use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
            let listener = tokio::net::TcpListener::bind("127.0.0.1:19087").await.unwrap();
            let count = Arc::new(AtomicUsize::new(0));
            let called = Arc::clone(&count);
            let task = tokio::spawn(async move {
                while let Ok((mut stream, _)) = listener.accept().await {
                    called.fetch_add(1, Ordering::Relaxed);
                    // An unavailable provider exercises the existing extractive fallback.
                    let _ = stream.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                }
            });
            Some((count, task))
        } else {
            None
        };
        let mut times = Vec::new();
        let mut first_pass = Vec::new();
        let mut id = 0;
        let repeats = std::env::var("WISEOWL_SYNTHESIS_REPEATS")
            .ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(10).clamp(1, 100);
        for pass in 0..=repeats {
            for (slot, fields) in cases.iter().enumerate() {
                let case = &cases[(slot + pass * 7) % cases.len()];
                for (n, question) in case[4].split('|').enumerate() {
                    id += 1;
                    let start = Instant::now();
                    let reply = turn(path.clone(), id - n as u64, id, question).await;
                    let elapsed = start.elapsed().as_micros();
                    if pass == 0 {
                        first_pass.push(elapsed);
                        println!("{} {} {elapsed}us {question:?} => {reply:?}", case[0], n + 1);
                    } else {
                        times.push(elapsed);
                    }
                }
            }
        }
        report("first-pass", &mut first_pass);
        report("warm-all", &mut times);
        if let Some((count, task)) = stub {
            let count = count.load(std::sync::atomic::Ordering::Relaxed);
            println!("stub_inference_connections={count}");
            if std::env::var("WISEOWL_INDEPENDENT_SYNTHESIS").as_deref() == Ok("1") {
                assert_eq!(count, 0);
            } else {
                assert!(count > 0);
            }
            task.abort();
        }
    });
}

#[test]
#[ignore = "requires an isolated synthesis stack with Index stopped"]
fn live_synthesis_missing_index() {
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    wiseowl_runtime::block_on(async {
        let reply = turn(path, 1, 1, "What is ownership?").await;
        assert!(matches!(
            reply,
            Reply::AssistantWithEvidence {
                mode: wiseowl_brain::protocol::ConsoleEvidenceMode::IndependentAbstention,
                ref body,
                ref citations,
                ..
            } if body.contains("could not verify") && citations.is_empty()
        ), "{reply:?}");
    });
}
