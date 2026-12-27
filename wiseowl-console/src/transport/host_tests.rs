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
    tokio::time::timeout(
        std::time::Duration::from_secs(8),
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
                        for line in excerpt.lines().filter(|line| !line.is_empty()) {
                            assert!(source.contains(line), "unmatched {id}: {line}");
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
                        assert!(body.matches("### WOK-").count() >= 2);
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
        for q in ["hi", questions[2]] {
            let mut times = Vec::new();
            for id in 21..=120 {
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
