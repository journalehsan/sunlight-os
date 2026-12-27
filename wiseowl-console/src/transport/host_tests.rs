use super::*;
use std::{path::PathBuf, println, time::Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use WiseOwlConversationUiResponse as Reply;

async fn turn(socket: PathBuf, conversation_id: u64, id: u64, text: &str) -> Reply {
    turn_with_flags(
        socket,
        conversation_id,
        id,
        text,
        wiseowl_brain::protocol::CONSOLE_UI_CITATION_SET_V1,
    )
    .await
}

async fn turn_with_flags(
    socket: PathBuf,
    conversation_id: u64,
    id: u64,
    text: &str,
    flags: u32,
) -> Reply {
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
        HostConversationTransport::send(socket, ConversationRequestId(id), request, flags),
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
                            assert!(
                                !excerpt.trim().is_empty(),
                                "empty generated answer for {id}"
                            );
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
    let external = std::env::var_os("WISEOWL_SYNTHESIS_CASES")
        .map(|path| std::fs::read_to_string(path).unwrap());
    let fixture = external.as_deref().unwrap_or(fixture);
    let cases: Vec<_> = fixture
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    wiseowl_runtime::block_on(async {
        let stub = if std::env::var("WISEOWL_SYNTHESIS_STUB").as_deref() == Ok("1") {
            use std::sync::{
                atomic::{AtomicUsize, Ordering},
                Arc,
            };
            let listener = tokio::net::TcpListener::bind("127.0.0.1:19087")
                .await
                .unwrap();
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
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(10)
            .clamp(1, 100);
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
                        println!(
                            "{} {} {elapsed}us {question:?} => {reply:?}",
                            case[0],
                            n + 1
                        );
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
        assert!(
            matches!(
                reply,
                Reply::AssistantWithEvidence {
                    mode: wiseowl_brain::protocol::ConsoleEvidenceMode::IndependentAbstention,
                    ref body,
                    ref citations,
                    ..
                } if body.contains("could not verify") && citations.is_empty()
            ),
            "{reply:?}"
        );
    });
}

#[test]
#[ignore = "requires an isolated host Wise Owl stack with MemoryDB"]
fn live_personal_memory_commands() {
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    wiseowl_runtime::block_on(async {
        let transcript = [
            (1, "/remember synthetic OWL-MEMORY-01 fact"),
            (2, "/recall synthetic"),
            (
                3,
                "/correct synthetic OWL-MEMORY-01 fact => corrected OWL-MEMORY-01 fact",
            ),
            (4, "/recall corrected"),
            (5, "/forget corrected"),
            (6, "/recall corrected"),
        ];
        for (id, input) in transcript {
            let reply = turn(path.clone(), 901, id, input).await;
            println!("personal-memory id={id} input={input:?} reply={reply:?}");
            match id {
                1 => assert!(
                    matches!(reply, Reply::AssistantText { ref text, .. } if text.contains("saved"))
                ),
                2 => assert!(
                    matches!(reply, Reply::AssistantText { ref text, .. } if text.contains("synthetic OWL-MEMORY-01 fact"))
                ),
                3 => assert!(
                    matches!(reply, Reply::AssistantText { ref text, .. } if text.contains("corrected"))
                ),
                4 => assert!(
                    matches!(reply, Reply::AssistantText { ref text, .. } if text.contains("corrected OWL-MEMORY-01 fact"))
                ),
                5 => assert!(
                    matches!(reply, Reply::AssistantText { ref text, .. } if text.contains("forgotten"))
                ),
                6 => assert!(
                    matches!(reply, Reply::AssistantText { ref text, .. } if text.contains("no matching"))
                ),
                _ => unreachable!(),
            }
        }
    });
}

#[test]
#[ignore = "requires an isolated host Wise Owl stack with MemoryDB"]
fn live_personal_memory_restart_step() {
    let step = std::env::var("OWL_MEMORY_STEP").expect("set OWL_MEMORY_STEP");
    let (input, expected) = match step.as_str() {
        "seed" => ("/remember restart synthetic OWL-MEMORY-01 fact", "saved"),
        "recall-old" => (
            "/recall restart synthetic",
            "restart synthetic OWL-MEMORY-01 fact",
        ),
        "correct" => (
            "/correct restart synthetic OWL-MEMORY-01 fact => restart corrected OWL-MEMORY-01 fact",
            "corrected",
        ),
        "recall-new" => (
            "/recall restart corrected",
            "restart corrected OWL-MEMORY-01 fact",
        ),
        "forget" => ("/forget restart corrected", "forgotten"),
        "recall-missing" => ("/recall restart corrected", "no matching"),
        "unavailable" => ("/remember storage outage synthetic fact", ""),
        _ => panic!("unknown OWL_MEMORY_STEP: {step}"),
    };
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    wiseowl_runtime::block_on(async {
        let reply = turn(path, 902, 1, input).await;
        println!("personal-memory step={step} input={input:?} reply={reply:?}");
        if step == "unavailable" {
            assert!(matches!(reply, Reply::Rejected { code: 503, .. }));
        } else {
            assert!(
                matches!(reply, Reply::AssistantText { ref text, .. } if text.contains(expected))
            );
        }
    });
}

#[test]
#[ignore = "requires an isolated host Wise Owl stack with MemoryDB"]
fn live_personal_memory_ordinary_chat_does_not_persist() {
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    wiseowl_runtime::block_on(async {
        let reply = turn(path.clone(), 903, 1, "What is an operating system?").await;
        println!("ordinary-chat reply={reply:?}");
        assert!(
            !matches!(reply, Reply::AssistantText { ref text, .. } if text.contains("Personal memory"))
        );
        let recall = turn(path, 903, 2, "/recall operating system").await;
        println!("ordinary-chat recall={recall:?}");
        assert!(
            matches!(recall, Reply::AssistantText { ref text, .. } if text.contains("no matching"))
        );
    });
}

#[test]
#[ignore = "requires isolated OWL-REFINEMENT-01 daemons"]
fn live_refinement_conversation() {
    use wiseowl_brain::protocol::{
        ConsoleEvidenceMode as Mode, CONSOLE_UI_CITATION_SET_V1, CONSOLE_UI_RESPONSE_MODES,
    };
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    let baseline = std::env::var("WISEOWL_REFINEMENT_BASELINE").as_deref() == Ok("1");
    let cases = [
        ("hi", Mode::DeterministicConversation, "Hi!", None),
        (
            "Who are you?",
            Mode::DeterministicConversation,
            "SunlightOS",
            Some("WOK-OWL-007"),
        ),
        (
            "What is an OS?",
            Mode::FallbackExtractive,
            "operating system",
            Some("WOK-OS-001"),
        ),
        (
            "What is an operating system?",
            Mode::FallbackExtractive,
            "operating system",
            Some("WOK-OS-001"),
        ),
        ("4 + 4", Mode::DirectComputation, "8", None),
        ("2000 + 30000", Mode::DirectComputation, "32000", None),
        ("2 divided by one", Mode::DirectComputation, "2", None),
        ("six times eight", Mode::DirectComputation, "48", None),
        (
            "Why is division by zero undefined?",
            Mode::IndependentAbstention,
            "",
            None,
        ),
        (
            "Calculate the area of a triangle with base twelve and height eight",
            Mode::Procedure,
            "48",
            None,
        ),
        (
            "What is ownership?",
            Mode::IndependentSynthesis,
            "ownership",
            Some("WOK-RUST-001"),
        ),
        (
            "Compare ownership and borrowing in a table",
            Mode::IndependentSynthesis,
            "| :--- | :--- |",
            Some("WOK-RUST-001"),
        ),
        (
            "How many threads are possible?",
            Mode::IndependentAbstention,
            "evidence",
            None,
        ),
    ];
    wiseowl_runtime::block_on(async {
        let mut times = Vec::new();
        for (i, (question, expected_mode, value, source_id)) in cases.into_iter().enumerate() {
            let start = Instant::now();
            let reply = turn_with_flags(
                path.clone(),
                193,
                (i + 1) as u64,
                question,
                CONSOLE_UI_CITATION_SET_V1 | CONSOLE_UI_RESPONSE_MODES,
            )
            .await;
            times.push(start.elapsed().as_micros());
            println!("mixed {} {}us {question:?} => {reply:?}", i + 1, times[i]);
            if baseline {
                continue;
            }
            if expected_mode == Mode::IndependentAbstention
                && value.is_empty()
                && matches!(reply, Reply::NoRelevantSource { .. })
            {
                continue;
            }
            let Reply::AssistantWithEvidence {
                request_id,
                body,
                mode,
                citations,
                ..
            } = reply
            else {
                panic!("{question}: {reply:?}");
            };
            assert_eq!(request_id, ConversationRequestId((i + 1) as u64));
            assert_eq!(mode, expected_mode, "{question}");
            if mode == Mode::DirectComputation {
                assert_eq!(body, value, "{question}");
            } else {
                assert!(
                    body.to_ascii_lowercase()
                        .contains(&value.to_ascii_lowercase()),
                    "{question}: {body}"
                );
            }
            if let Some(id) = source_id {
                assert!(
                    citations.iter().any(|citation| citation.document_id == id),
                    "{question}: {citations:?}"
                );
            } else {
                assert!(citations.is_empty(), "{question}: {citations:?}");
            }
        }
        report("mixed", &mut times);
    });
}

#[test]
#[ignore = "requires isolated OWL-GUIDANCE-01 daemons"]
fn live_guidance_held_out() {
    use wiseowl_brain::protocol::{CONSOLE_UI_CITATION_SET_V1, CONSOLE_UI_RESPONSE_MODES};
    let flags = CONSOLE_UI_CITATION_SET_V1 | CONSOLE_UI_RESPONSE_MODES;
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    let observe = std::env::var("WISEOWL_GUIDANCE_BASELINE").as_deref() == Ok("1");
    let cases = include_str!("../../../docs/wiseowl/OWL-GUIDANCE-01/held-out.tsv");
    let repeats = std::env::var("WISEOWL_GUIDANCE_REPEATS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(8)
        .clamp(1, 25);
    wiseowl_runtime::block_on(async {
        let mut times = std::collections::BTreeMap::<&str, Vec<_>>::new();
        let mut routed = 0;
        let mut complete = 0;
        let mut total = 0;
        for pass in 0..=repeats {
            for (index, row) in cases
                .lines()
                .filter(|row| !row.starts_with('#'))
                .enumerate()
            {
                let fields: Vec<_> = row.split('\t').collect();
                let [group, case, expected, check, value, source, input] = fields.as_slice() else {
                    panic!("invalid fixture row");
                };
                let conversation = 1000 + pass * 2 + u64::from(*group == "held");
                let id = 10000 + pass * 100 + index as u64;
                let start = Instant::now();
                let reply = turn_with_flags(path.clone(), conversation, id, input, flags).await;
                let elapsed = start.elapsed().as_micros();
                let (request, mode, text, citations) = match reply {
                    Reply::AssistantWithEvidence {
                        request_id,
                        mode,
                        body,
                        citations,
                        ..
                    } => (request_id, std::format!("{mode:?}"), body, citations),
                    Reply::AssistantText { request_id, text } => (
                        request_id,
                        std::string::String::from("Clarification"),
                        text,
                        Vec::new(),
                    ),
                    Reply::NoRelevantSource { request_id, text } => (
                        request_id,
                        std::string::String::from("NoRelevantSource"),
                        text,
                        Vec::new(),
                    ),
                    other => panic!("{case}: {other:?}"),
                };
                assert_eq!(request, ConversationRequestId(id));
                let mode_ok = mode == *expected;
                let content_ok = if *check == "exact" {
                    text.eq_ignore_ascii_case(value)
                } else {
                    text.to_ascii_lowercase()
                        .contains(&value.to_ascii_lowercase())
                };
                let sources_ok = if *source == "-" {
                    citations.is_empty()
                } else {
                    citations
                        .iter()
                        .any(|citation| citation.document_id == *source)
                };
                let ok = mode_ok && content_ok && sources_ok;
                if pass == 0 {
                    total += 1;
                    routed += usize::from(mode_ok);
                    complete += usize::from(ok);
                    println!("guidance {group}/{case} id={id} mode={mode} route_ok={mode_ok} complete={ok} us={elapsed}");
                    if !observe && !ok {
                        println!("fixture mismatch {case}: {text:?} {citations:?}");
                    }
                } else {
                    times.entry(expected).or_default().push(elapsed);
                }
            }
        }
        println!("guidance routing={routed}/{total} completion={complete}/{total}");
        for (mode, samples) in &mut times {
            report(mode, samples);
        }
        assert!(observe || complete == total);
    });
}

#[test]
#[ignore = "requires an isolated OWL-GUIDANCE-01 loopback profile"]
fn live_guidance_provider() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    use std::time::Duration;
    use wiseowl_brain::protocol::{
        ConsoleEvidenceMode as Mode, CONSOLE_UI_CITATION_SET_V1, CONSOLE_UI_RESPONSE_MODES,
    };
    let flags = CONSOLE_UI_CITATION_SET_V1 | CONSOLE_UI_RESPONSE_MODES;
    let independent = std::env::var("WISEOWL_INDEPENDENT_SYNTHESIS").as_deref() == Ok("1");
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    wiseowl_runtime::block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:19087")
            .await
            .unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let task = tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let call = counter.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    loop {
                        let mut chunk = [0; 1024];
                        let count = stream.read(&mut chunk).await.unwrap();
                        if count == 0 {
                            return;
                        }
                        request.extend_from_slice(&chunk[..count]);
                        if let Some(header_end) =
                            request.windows(4).position(|bytes| bytes == b"\r\n\r\n")
                        {
                            let header = core::str::from_utf8(&request[..header_end]).unwrap();
                            let length: usize = header
                                .lines()
                                .find_map(|line| line.strip_prefix("Content-Length: "))
                                .unwrap()
                                .parse()
                                .unwrap();
                            if request.len() >= header_end + 4 + length {
                                break;
                            }
                        }
                    }
                    assert!(core::str::from_utf8(&request)
                        .unwrap()
                        .contains("Qualified evidence"));
                    let (status, body) = match call {
                        0 => (
                            "200 OK",
                            r#"{"model":"guidance-fixture","choices":[{"message":{"content":"An operating system manages hardware and supports applications."},"finish_reason":"stop"}]}"#,
                        ),
                        1 => ("503 Service Unavailable", ""),
                        _ => {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            ("503 Service Unavailable", "")
                        }
                    };
                    let response = std::format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                    let _ = stream.write_all(response.as_bytes()).await;
                });
            }
        });
        let ask = |id, question| turn_with_flags(path.clone(), 309, id, question, flags);
        if independent {
            assert!(matches!(
                ask(20001, "/model What is an operating system?").await,
                Reply::Rejected { code: 403, .. }
            ));
        } else {
            assert!(
                matches!(ask(20001, "/model What is an operating system?").await,
                Reply::AssistantWithEvidence { mode: Mode::Generative, citations, body, .. }
                    if citations.is_empty() && body.contains("Generated by guidance-fixture"))
            );
            for id in 20002..=20003 {
                assert!(
                    matches!(ask(id, "/model What is an operating system?").await,
                    Reply::AssistantWithEvidence { mode: Mode::FallbackExtractive, citations, .. }
                        if citations.iter().any(|entry| entry.document_id == "WOK-OS-001"))
                );
            }
        }
        assert!(matches!(ask(20004, "two plus six").await,
            Reply::AssistantWithEvidence { mode: Mode::DirectComputation, body, citations, .. }
                if body == "8" && citations.is_empty()));
        assert!(matches!(ask(20005, "What is an operating system?").await,
            Reply::AssistantWithEvidence { mode: Mode::Extractive | Mode::FallbackExtractive, citations, .. }
                if citations.iter().any(|entry| entry.document_id == "WOK-OS-001")));
        let count = calls.load(Ordering::SeqCst);
        assert_eq!(count, if independent { 0 } else { 3 });
        println!("guidance_provider independent={independent} connections={count}");
        task.abort();
    });
}

#[test]
#[ignore = "requires the isolated OWL-GUIDANCE-01 stack"]
fn live_guidance_lifecycle() {
    use std::time::Duration;
    use wiseowl_brain::protocol::{
        ConsoleEvidenceMode as Mode, CONSOLE_UI_CITATION_SET_V1, CONSOLE_UI_RESPONSE_MODES,
    };
    let flags = CONSOLE_UI_CITATION_SET_V1 | CONSOLE_UI_RESPONSE_MODES;
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    let index_pid: u32 = std::env::var("WISEOWL_GUIDANCE_INDEX_PID")
        .unwrap()
        .parse()
        .unwrap();
    let signal = |signal: &str| {
        assert!(std::process::Command::new("kill")
            .args([signal, &std::format!("{index_pid}")])
            .status()
            .unwrap()
            .success());
    };
    wiseowl_runtime::block_on(async {
        let ask = |conversation, id, question| {
            turn_with_flags(path.clone(), conversation, id, question, flags)
        };
        let (one, two) = tokio::join!(ask(411, 30001, "21 * 2"), ask(412, 30002, "10 * 2"));
        let computed = |reply, expected, id| {
            assert!(matches!(reply,
            Reply::AssistantWithEvidence { request_id, mode: Mode::DirectComputation, body, citations, .. }
                if request_id == ConversationRequestId(id) && body == expected && citations.is_empty()))
        };
        computed(one, "42", 30001);
        computed(two, "20", 30002);
        let (one, two) = tokio::join!(
            ask(411, 30003, "Add 1 to that"),
            ask(412, 30004, "Add 1 to that")
        );
        computed(one, "43", 30003);
        computed(two, "21", 30004);

        signal("-STOP");
        let abort = {
            let path = path.clone();
            tokio::spawn(async move {
                turn_with_flags(path, 411, 30005, "What is SunlightOS?", flags).await
            })
        };
        tokio::time::sleep(Duration::from_millis(150)).await;
        abort.abort();
        assert!(abort.await.unwrap_err().is_cancelled());
        tokio::time::sleep(Duration::from_millis(50)).await;

        let pending: Vec<_> = (0..4)
            .map(|offset| {
                let path = path.clone();
                tokio::spawn(async move {
                    turn_with_flags(
                        path,
                        430 + offset,
                        30010 + offset,
                        "What is SunlightOS?",
                        flags,
                    )
                    .await
                })
            })
            .collect();
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert!(matches!(
            ask(450, 30020, "hi").await,
            Reply::Rejected { code: 429, .. }
        ));
        for task in pending {
            assert!(matches!(
                task.await.unwrap(),
                Reply::Rejected { code: 504, .. }
            ));
        }
        signal("-CONT");

        computed(ask(411, 30021, "Add 1 to that").await, "44", 30021);
        assert!(matches!(
            ask(450, 30022, "What is SunlightOS?").await,
            Reply::AssistantWithEvidence {
                mode: Mode::FallbackExtractive | Mode::Extractive,
                ..
            }
        ));
        println!("guidance_lifecycle concurrent_contexts=2 cancelled=1 bounded_workers=4 rejected=1 timeouts=4 recovered=2");
    });
}

#[test]
#[ignore = "requires an explicitly configured local model and isolated Wise Owl daemons"]
fn live_guidance_real_provider() {
    use wiseowl_brain::protocol::{
        ConsoleEvidenceMode as Mode, CONSOLE_UI_CITATION_SET_V1, CONSOLE_UI_RESPONSE_MODES,
    };
    let flags = CONSOLE_UI_CITATION_SET_V1 | CONSOLE_UI_RESPONSE_MODES;
    let path = PathBuf::from(std::env::var_os("WISEOWL_BRAIN_SOCKET").unwrap());
    wiseowl_runtime::block_on(async {
        let ask = |id, question| turn_with_flags(path.clone(), 610, id, question, flags);
        let mixed = include_str!("../../../docs/wiseowl/OWL-GUIDANCE-01/held-out.tsv");
        for (index, row) in mixed
            .lines()
            .filter(|row| row.starts_with("mixed\t"))
            .enumerate()
        {
            let fields: Vec<_> = row.split('\t').collect();
            let [_, case, expected, check, value, source, input] = fields.as_slice() else {
                panic!("invalid fixture row");
            };
            let id = 41000 + index as u64;
            let response = ask(id, input).await;
            let (request, mode, text, citations) = match response {
                Reply::AssistantWithEvidence {
                    request_id,
                    mode,
                    body,
                    citations,
                    ..
                } => (request_id, std::format!("{mode:?}"), body, citations),
                Reply::AssistantText { request_id, text } => (
                    request_id,
                    std::string::String::from("Clarification"),
                    text,
                    Vec::new(),
                ),
                Reply::NoRelevantSource { request_id, text } => (
                    request_id,
                    std::string::String::from("NoRelevantSource"),
                    text,
                    Vec::new(),
                ),
                other => panic!("{case}: {other:?}"),
            };
            assert_eq!(request, ConversationRequestId(id));
            assert_eq!(mode, *expected, "{case}");
            assert!(
                if *check == "exact" {
                    text.eq_ignore_ascii_case(value)
                } else {
                    text.to_ascii_lowercase()
                        .contains(&value.to_ascii_lowercase())
                },
                "{case}: {text}"
            );
            assert!(
                if *source == "-" {
                    citations.is_empty()
                } else {
                    citations
                        .iter()
                        .any(|citation| citation.document_id == *source)
                },
                "{case}: {citations:?}"
            );
        }
        let mut generated = false;
        for id in 40003..=40005 {
            let start = Instant::now();
            let reply = ask(id, "/model OS").await;
            let elapsed = start.elapsed().as_millis();
            match reply {
                Reply::AssistantWithEvidence {
                    request_id,
                    mode: Mode::Generative,
                    citations,
                    body,
                    ..
                } => {
                    assert_eq!(request_id, ConversationRequestId(id));
                    assert!(citations.is_empty());
                    assert!(
                        body.to_ascii_lowercase().contains("operating system"),
                        "{body}"
                    );
                    assert!(body.contains("Generated by "));
                    println!("guidance_real_provider generated elapsed_ms={elapsed}");
                    generated = true;
                    break;
                }
                Reply::AssistantWithEvidence {
                    mode: Mode::FallbackExtractive,
                    citations,
                    ..
                } => {
                    assert!(citations
                        .iter()
                        .any(|citation| citation.document_id == "WOK-OS-001"));
                    println!("guidance_real_provider extractive_fallback elapsed_ms={elapsed}");
                }
                other => panic!("unexpected real provider reply: {other:?}"),
            }
        }
        assert!(matches!(ask(40006, "17 * 3").await,
            Reply::AssistantWithEvidence { mode: Mode::DirectComputation, body, citations, .. }
                if body == "51" && citations.is_empty()));
        assert!(
            generated,
            "the configured model did not generate before the bounded retries ended"
        );
    });
}
