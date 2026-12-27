use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use wiseowl_brain::native_ipc::{
    BrainIpcHeader, BrainOp, BRAIN_IPC_HEADER_LEN, NATIVE_PROTOCOL_VERSION,
};
use wiseowl_brain::protocol::{
    ConsoleEvidenceMode as Mode, ConsoleUiCommandWire, ConsoleUiRequestWire,
    ConsoleUiResponseWire as Wire, CONSOLE_UI_CITATION_SET_V1, CONSOLE_UI_RESPONSE_MODES,
    CONSOLE_UI_THINKING_ACTIVITY, CONSOLE_UI_THINKING_EVIDENCE,
};

const TRAINING: &str = "Increase 100 by 20 percent then decrease by 20 percent";
const ACTIVATION_HOLDOUT: &str = "Increase 76 by 50 percent then decrease by 25 percent";
const MATCHED: [(&str, &str); 3] = [
    (
        "Increase 80 by 50 percent then decrease by 30 percent",
        "84",
    ),
    (
        "Increase 2.5 by 25 percent then decrease by 13 percent",
        "2.71875",
    ),
    (
        "Increase 31 by 10 percent then decrease by 40 percent",
        "20.46",
    ),
];

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        unsafe { libc::kill(self.0.id() as i32, libc::SIGTERM) };
        let _ = self.0.wait();
    }
}

struct Stack {
    socket: PathBuf,
    registry: PathBuf,
    log: PathBuf,
}

impl Stack {
    fn start(&self) -> Daemon {
        self.start_with_memorydb(None)
    }

    fn start_with_memorydb(&self, override_socket: Option<&Path>) -> Daemon {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wiseowl-braind"));
        if let Some(socket) = override_socket {
            command.env("WISEOWL_MEMORYDB_SOCKET", socket);
        }
        let daemon = Daemon(
            command
                .env("WISEOWL_BRAIN_SOCKET", &self.socket)
                .env("WISEOWL_PROCEDURE_DIR", &self.registry)
                .env("WISEOWL_INDEPENDENT_SYNTHESIS", "1")
                .env("WISEOWL_GUIDANCE_TRACE", "1")
                .env("WISEOWL_SYNTHESIS_TRACE", "1")
                .env_remove("WISEOWL_INFERENCE_URL")
                .env_remove("WISEOWL_INFERENCE_API_KEY")
                .stderr(Stdio::from(
                    File::options()
                        .create(true)
                        .append(true)
                        .open(&self.log)
                        .unwrap(),
                ))
                .spawn()
                .unwrap(),
        );
        for _ in 0..100 {
            if UnixStream::connect(&self.socket).is_ok() {
                return daemon;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("{}", self.logs())
    }

    fn logs(&self) -> String {
        fs::read_to_string(&self.log).unwrap()
    }

    fn admin(&self, action: &str) -> (bool, String, u64) {
        let start = Instant::now();
        let process = Command::new(env!("CARGO_BIN_EXE_wiseowl-brainctl"))
            .env("WISEOWL_PROCEDURE_DIR", &self.registry)
            .args(["procedure", action])
            .output()
            .unwrap();
        let us = start.elapsed().as_micros() as u64;
        let text = if process.status.success() {
            process.stdout
        } else {
            process.stderr
        };
        (
            process.status.success(),
            String::from_utf8(text).unwrap().trim().into(),
            us,
        )
    }

    fn send(&self, id: u64, conversation: u64, question: &str) -> UnixStream {
        let mut connection = UnixStream::connect(&self.socket).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        let payload = ConsoleUiRequestWire {
            session_id: 14,
            conversation_id: conversation,
            request_id: id,
            runtime_snapshot_generation: 0,
            command: ConsoleUiCommandWire::SubmitTurn {
                locale: "en".try_into().unwrap(),
                text: question.try_into().unwrap(),
            },
        }
        .encode();
        let header = BrainIpcHeader {
            operation: BrainOp::ConsoleUi.as_u16(),
            request_id: id,
            protocol_version: NATIVE_PROTOCOL_VERSION,
            body_len: payload.len() as u32,
            reserved: 0,
            flags: CONSOLE_UI_RESPONSE_MODES
                | CONSOLE_UI_CITATION_SET_V1
                | CONSOLE_UI_THINKING_ACTIVITY
                | CONSOLE_UI_THINKING_EVIDENCE,
        };
        connection.write_all(&header.encode()).unwrap();
        connection.write_all(&payload).unwrap();
        connection
    }

    fn call(&self, id: u64, conversation: u64, text: &str) -> Wire {
        let mut connection = self.send(id, conversation, text);
        let mut header = [0; BRAIN_IPC_HEADER_LEN];
        connection.read_exact(&mut header).unwrap();
        let header = BrainIpcHeader::decode(&header).unwrap();
        assert_eq!(header.request_id, id);
        let mut body = vec![0; header.body_len as usize];
        connection.read_exact(&mut body).unwrap();
        let reply = Wire::decode(&body).unwrap().0;
        assert_eq!(reply.request_id(), id);
        reply
    }

    fn expect(&self, id: u64, mode: Mode, text: &str, expected: &str) -> Value {
        let reply = self.call(id, id % 2 + 1, text);
        let Wire::AssistantWithEvidence {
            body,
            mode: actual,
            citations,
            activity,
            ..
        } = reply
        else {
            panic!("{reply:?}")
        };
        assert_eq!(actual, mode, "{text}");
        assert!(body.contains(expected), "{text}: {body}");
        assert_eq!(!activity.is_empty(), mode == Mode::IndependentThinking);
        json!({
            "request_id": id, "body": body, "mode": actual.label(),
            "evidence": citations.iter().map(|citation| &citation.document_id).collect::<Vec<_>>(),
            "stages": activity.iter().map(|event| [json!(event.stage.label()), json!(event.elapsed_us)]).collect::<Vec<_>>(),
        })
    }

    fn matched(&self, first_id: u64, mode: Mode) -> Value {
        let mut times = Vec::new();
        for index in 0..90 {
            let (question, oracle) = MATCHED[index % MATCHED.len()];
            let start = Instant::now();
            let reply = self.call(first_id + index as u64, 1, question);
            times.push(start.elapsed().as_micros() as u64);
            let Wire::AssistantWithEvidence {
                body, mode: actual, ..
            } = reply
            else {
                panic!("{reply:?}")
            };
            assert_eq!(actual, mode);
            assert_eq!(
                body.lines().next(),
                Some(format!("Final amount · {oracle}").as_str()),
                "{question}: {body}"
            );
        }
        stats(&times)
    }
}

fn stats(times: &[u64]) -> Value {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    json!({
        "count": sorted.len(),
        "median": sorted[(sorted.len() - 1) / 2],
        "p95": sorted[(sorted.len() * 95).div_ceil(100) - 1],
    })
}

fn resource(pid: u32) -> Value {
    let read = |file| fs::read_to_string(format!("/proc/{pid}/{file}")).unwrap();
    let value = |text: &str, key: &str| -> u64 {
        text.lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let rollup = read("smaps_rollup");
    let status = read("status");
    let cpu = read("stat");
    let fields: Vec<_> = cpu.rsplit_once(')').unwrap().1.split_whitespace().collect();
    json!({
        "private_kib": value(&rollup, "Private_Clean:") + value(&rollup, "Private_Dirty:"),
        "pss_kib": value(&rollup, "Pss:"),
        "rss_kib": value(&status, "VmRSS:"),
        "rss_hwm_kib": value(&status, "VmHWM:"),
        "cpu_ticks": fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap(),
    })
}

fn traces(log: &str, prefix: &str) -> Vec<Value> {
    log.lines()
        .filter_map(|line| line.strip_prefix(prefix))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn trace_stats(rows: &[Value], fields: &[&str], start: u64) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|field| {
                let values: Vec<_> = rows
                    .iter()
                    .filter(|row| {
                        row["request_id"]
                            .as_u64()
                            .is_some_and(|id| (start..start + 90).contains(&id))
                    })
                    .map(|row| row[*field].as_u64().unwrap())
                    .collect();
                ((*field).to_string(), stats(&values))
            })
            .collect(),
    )
}

#[test]
#[ignore = "requires tools/wiseowl-host.sh thinking-check with an isolated Index"]
fn live_linux() {
    let links = Command::new("ip")
        .args(["-j", "link", "show"])
        .output()
        .unwrap();
    assert!(links.status.success());
    let links: Vec<Value> = serde_json::from_slice(&links.stdout).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["ifname"], "lo");
    assert_eq!(links[0]["operstate"], "DOWN");
    let root = tempfile::tempdir().unwrap();
    let stack = Stack {
        socket: root.path().join("brain.sock"),
        registry: root.path().join("procedure-db"),
        log: root.path().join("brain.log"),
    };
    let first = stack.start();
    assert!(!stack.admin("status").0);
    let greeting = stack.expect(1, Mode::DeterministicConversation, "hello", "Hi!");
    let direct = stack.expect(2, Mode::DirectComputation, "2 + 7", "9");
    let reviewed = stack.expect(3, Mode::Procedure, "Calculate 15 percent of 240", "36");
    let knowledge = stack.expect(
        4,
        Mode::IndependentSynthesis,
        "Give a short summary of processes, threads and scheduling.",
        "schedul",
    );
    assert!(knowledge["evidence"].as_array().unwrap().len() >= 2);
    let budget = stack.expect(5, Mode::IndependentThinking,
        "A process uses 320 MiB of memory. Its usage increases by 25 percent. How much remains from a 512 MiB budget?", "112 MiB");
    let failure = stack.expect(
        6,
        Mode::IndependentThinking,
        "Share 9 equally among 0 recipients after reserving 2",
        "divide by zero",
    );
    let unsupported = stack.expect(
        7,
        Mode::IndependentThinking,
        "Reason: devise a theorem",
        "outside",
    );
    let mixed = stack.expect(
        8,
        Mode::IndependentThinking,
        "Remaining budget: 1 GiB total, 256 MiB used, increase by 50 percent",
        "0.625 GiB",
    );
    let clarification = stack.expect(
        9,
        Mode::IndependentThinking,
        "Remaining budget: 1 GiB total, 256 MiB used",
        "need all",
    );
    assert!(!stack.admin("status").0);

    let pre_idle = resource(first.0.id());
    thread::sleep(Duration::from_secs(2));
    let idle = resource(first.0.id());
    let training = stack.expect(10, Mode::IndependentThinking, TRAINING, "Final amount · 96");
    let mut candidate = String::new();
    for _ in 0..100 {
        let (ready, summary, _) = stack.admin("status");
        if ready {
            candidate = summary;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(candidate.contains("v1 Candidate"), "{candidate}");
    assert!(!stack.admin("enable").0);
    let before = stack.matched(100, Mode::IndependentThinking);
    let before_settlement = resource(first.0.id());
    assert_eq!(stack.admin("status").1, candidate);
    drop(first);
    let (ok, reopened, _) = stack.admin("status");
    assert!(ok && reopened == candidate);
    let (ok, validated, validation_us) = stack.admin("validate");
    assert!(ok, "{validated}");
    assert!(stack.admin("status").1.contains("v2 Validated"));
    let (ok, enabled, _) = stack.admin("enable");
    assert!(ok, "{enabled}");
    let enabled_revision = stack.admin("status").1;
    assert!(enabled_revision.contains("v3 Enabled"));

    let second = stack.start();
    let reused = stack.expect(
        200,
        Mode::Procedure,
        ACTIVATION_HOLDOUT,
        "Final amount · 85.5",
    );
    let after = stack.matched(300, Mode::Procedure);
    let post_load = resource(second.0.id());
    thread::sleep(Duration::from_secs(2));
    let settled = resource(second.0.id());
    thread::scope(|scope| {
        let first = scope.spawn(|| {
            stack.expect(
                401,
                Mode::IndependentThinking,
                "Share 27 equally among 3 recipients after reserving 3",
                "Amount per recipient · 8",
            )
        });
        let second = scope.spawn(|| {
            stack.expect(
                402,
                Mode::IndependentThinking,
                "Share 40 equally among 4 recipients after reserving 12",
                "Amount per recipient · 7",
            )
        });
        first.join().unwrap();
        second.join().unwrap();
    });

    let index_pid: i32 = std::env::var("WISEOWL_THINKING_INDEX_PID")
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(unsafe { libc::kill(index_pid, libc::SIGSTOP) }, 0);
    struct Resume(i32);
    impl Drop for Resume {
        fn drop(&mut self) {
            unsafe { libc::kill(self.0, libc::SIGCONT) };
        }
    }
    let resume = Resume(index_pid);
    let cancelled = stack.send(403, 1, "What is Rust ownership?");
    thread::sleep(Duration::from_millis(40));
    drop(cancelled);
    // Let the disconnect reach Brain before checking the previous conversation state.
    thread::sleep(Duration::from_millis(50));
    drop(resume);
    stack.expect(404, Mode::DirectComputation, "7 + 4", "11");
    let after_disconnect = resource(second.0.id());
    let mut direct_us = Vec::new();
    for id in 600..630 {
        let start = Instant::now();
        let reply = stack.call(id, 1, "7 + 4");
        direct_us.push(start.elapsed().as_micros() as u64);
        assert!(
            matches!(reply, Wire::AssistantWithEvidence { mode: Mode::DirectComputation, body, .. } if body == "11")
        );
    }
    drop(second);

    let (ok, disabled, _) = stack.admin("disable");
    assert!(ok, "{disabled}");
    let third = stack.start();
    stack.expect(
        500,
        Mode::IndependentThinking,
        MATCHED[0].0,
        "Final amount · 84",
    );
    drop(third);
    let (ok, retired, _) = stack.admin("retire");
    assert!(ok, "{retired}");
    assert!(!stack.admin("enable").0);
    let retired_revision = stack.admin("status").1;
    assert!(retired_revision.contains("v5 Deprecated"));
    let fourth = stack.start();
    stack.expect(
        501,
        Mode::IndependentThinking,
        MATCHED[1].0,
        "Final amount · 2.71875",
    );
    assert_eq!(unsafe { libc::kill(index_pid, libc::SIGTERM) }, 0);
    for _ in 0..100 {
        let socket = std::env::var_os("WISEOWL_INDEX_SOCKET").unwrap();
        if UnixStream::connect(socket).is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    stack.expect(
        502,
        Mode::IndependentAbstention,
        "What is Rust ownership?",
        "could not verify",
    );
    stack.expect(
        503,
        Mode::IndependentThinking,
        "Share 40 equally among 4 recipients after reserving 12",
        "Amount per recipient · 7",
    );
    drop(fourth);

    let log = stack.logs();
    let turns = traces(&log, "guidance_turn ");
    let thinking = traces(&log, "thinking_turn ");
    let synthesis = traces(&log, "synthesis_trace ");
    let retrieval = &synthesis.iter().find(|row| row["request_id"] == 4).unwrap()["plan"]
        ["stage_us"]["retrieval"];
    let total_calls = |key: &str| {
        turns
            .iter()
            .filter_map(|row| row[key].as_u64())
            .sum::<u64>()
    };
    assert_eq!(total_calls("model_calls"), 0);
    assert_eq!(
        thinking.iter().filter(|t| t["request_id"] == 200).count(),
        0
    );
    assert!(
        turns
            .iter()
            .any(|row| row["request_id"] == 403 && row["outcome"] == "Cancelled"),
        "{log}"
    );
    let turn_fields = [
        "duration_us",
        "selection_us",
        "procedure_lookup_bind_us",
        "logic_calls",
        "verification_calls",
    ];
    let result = json!({
        "network": "Linux net namespace with only loopback present and down",
        "sample_turns": [greeting, direct, reviewed, knowledge, budget, failure, unsupported, mixed, clarification, training, reused],
        "capability_counts": {
            "traced_turns": turns.len(), "model": total_calls("model_calls"), "logic": total_calls("logic_calls"),
            "verification": total_calls("verification_calls"), "thinking": total_calls("thinking_calls"),
            "procedure": total_calls("procedure_calls"), "lexical_index": total_calls("lexical_calls"),
            "qualified_evidence": total_calls("evidence_calls"),
        },
        "thinking_records": thinking.iter().filter(|row| row["request_id"].as_u64().unwrap() < 100).collect::<Vec<_>>(),
        "learning": {
            "candidate": candidate, "reopen_identical": true, "validation_cli_us": validation_us,
            "validated": validated, "enabled": enabled, "enabled_revision": enabled_revision,
            "disabled": disabled, "retired": retired, "retired_revision": retired_revision,
            "held_out_reused_without_thinking": true, "held_out_first_seen_after_activation": true,
            "duplicate_registration_did_not_change_revision": true,
        },
        "resources": { "before_idle": pre_idle, "idle_after_2s": idle, "before_restart": before_settlement,
            "after_reuse": post_load, "after_reuse_settled_2s": settled, "after_index_wait_disconnect": after_disconnect },
        "direct_arithmetic_uds_us": stats(&direct_us),
        "qualified_synthesis_retrieval_us_single_sample": retrieval,
        "matched": {
            "before_uds_us": before, "after_uds_us": after,
            "before_guidance": trace_stats(&turns, &turn_fields, 100),
            "after_guidance": trace_stats(&turns, &turn_fields, 300),
            "before_thinking": trace_stats(&thinking, &[
                "planning_us", "execution_us", "verification_us", "abstraction_us", "relation_visits",
                "completed_steps", "value_peak", "value_storage_bytes", "candidates",
            ], 100),
            "after_thinking_invocations": thinking.iter().filter(|row| row["request_id"].as_u64()
                .is_some_and(|id| (300..390).contains(&id))).count(),
        },
        "lifecycle": { "concurrent_conversations": 2, "index_wait_disconnect": "Cancelled", "recovered_turn": 404,
            "index_service_stopped": "Knowledge abstains and Thinking remains available" }
    });
    let text = serde_json::to_string_pretty(&result).unwrap();
    if let Some(path) = std::env::var_os("WISEOWL_THINKING_RESULTS") {
        fs::write(Path::new(&path), format!("{text}\n")).unwrap();
    }
    println!("{text}");
}

#[test]
#[ignore = "requires tools/wiseowl-host.sh thinking-evidence-check"]
fn live_grounded_thinking() {
    const TWO: &str = "Does Limine indirectly start sunlightd?";
    const THREE: &str = "Does Limine indirectly start Session Manager?";
    const NUMERIC: &str = "How much RAM remains after reserving memoryd quota from DEVVM-01?";
    const PERSONAL: &str =
        "How much RAM remains after reserving memoryd quota from remembered willow bench RAM?";
    const KNOWLEDGE: &str = "What is Rust ownership?";
    const N: usize = 60;

    let env_pid = |key| std::env::var(key).unwrap().parse::<u32>().unwrap();
    let index = env_pid("WISEOWL_THINKING_INDEX_PID");
    let db = env_pid("WISEOWL_THINKING_DB_PID");
    let memory = env_pid("WISEOWL_THINKING_MEMORY_PID");
    let bins = PathBuf::from(std::env::var_os("WISEOWL_THINKING_BIN").unwrap());
    let corpus = PathBuf::from(std::env::var_os("WISEOWL_QUALIFIED_ROOT").unwrap());
    assert_eq!(corpus.file_name().unwrap(), "corpus");
    assert!(corpus.starts_with(
        PathBuf::from(std::env::var_os("XDG_STATE_HOME").unwrap())
            .parent()
            .unwrap()
    ));

    let root = tempfile::tempdir().unwrap();
    let stack = Stack {
        socket: root.path().join("brain.sock"),
        registry: root.path().join("procedures"),
        log: root.path().join("brain.log"),
    };
    let brain = stack.start();
    let pids = [brain.0.id(), index, db, memory];
    let snapshot = || {
        let processes: Vec<_> = pids.into_iter().map(resource).collect();
        let sum = |key: &str| {
            processes
                .iter()
                .map(|p| p[key].as_u64().unwrap())
                .sum::<u64>()
        };
        json!({
            "services": ["Brain", "Index", "MemoryDB", "Memory"],
            "group_private_kib": sum("private_kib"),
            "group_pss_kib": sum("pss_kib"),
            "group_cpu_ticks": sum("cpu_ticks"),
            "per_process": processes,
        })
    };
    let start_idle = snapshot();
    let idle_start = Instant::now();
    thread::sleep(Duration::from_secs(2));
    let end_idle = snapshot();
    let idle_ms = idle_start.elapsed().as_millis();

    let check = |id, question, documents: &[&str], contains| {
        let reply = stack.call(id, 1, question);
        let Wire::AssistantWithEvidence {
            body,
            mode,
            citations,
            explanation,
            activity,
            ..
        } = reply
        else {
            panic!("Turn {id} {question}: {reply:?}");
        };
        assert_eq!(mode, Mode::IndependentThinking);
        assert!(body.contains(contains), "Turn {id}: {body}");
        let mut sources: Vec<_> = citations
            .iter()
            .map(|citation| citation.document_id.as_str())
            .collect();
        sources.sort_unstable();
        sources.dedup();
        let mut expected = documents.to_vec();
        expected.sort_unstable();
        assert_eq!(sources, expected, "Turn {id}: {body}");
        assert!(!activity.is_empty());
        json!({
            "id": id, "question": question, "answer": body,
            "citations": citations.iter().map(|c| json!({"document": c.document_id, "section": c.section})).collect::<Vec<_>>(),
            "details": explanation,
            "activity": activity.iter().map(|event| [json!(event.stage.label()), json!(event.elapsed_us)]).collect::<Vec<_>>(),
        })
    };
    let memory_command = |id, text, expected: &str| {
        let wire = stack.call(id, 1, text);
        assert!(
            matches!(wire, Wire::AssistantText { ref text, .. } if text.to_ascii_lowercase().contains(&expected.to_ascii_lowercase())),
            "{wire:?}"
        );
    };
    let mut samples = vec![stack.expect(1, Mode::IndependentSynthesis, KNOWLEDGE, "owner")];
    let warm_direct = snapshot();
    samples.push(check(2, TWO, &["WOK-SUN-002", "WOK-SUN-003"], "indirectly"));
    samples.push(check(
        3,
        THREE,
        &["WOK-SUN-002", "WOK-SUN-003", "WOK-SUN-006"],
        "indirectly",
    ));
    samples.push(check(
        4,
        NUMERIC,
        &["WOK-SUN-001", "WOK-OWL-001"],
        "2046 MiB",
    ));
    let first_reasoning = snapshot();
    samples.push(check(
        5,
        "From evidence: prove unrestricted Linux compatibility",
        &[],
        "outside",
    ));
    memory_command(6, "/remember willow bench RAM = 11 GiB", "Saved");
    samples.push(check(7, PERSONAL, &["WOK-OWL-001"], "10.998046875 GiB"));
    memory_command(8, "/remember willow bench RAM = 13 GiB", "Saved");
    samples.push(check(9, PERSONAL, &[], "conflict"));
    memory_command(10, "/forget willow bench RAM = 13 GiB", "Forgot");
    memory_command(
        11,
        "/correct willow bench RAM = 11 GiB => willow bench RAM = 12 GiB",
        "Corrected",
    );
    samples.push(check(12, PERSONAL, &["WOK-OWL-001"], "11.998046875 GiB"));
    memory_command(13, "/forget willow bench", "Forgot");
    samples.push(check(14, PERSONAL, &[], "need all"));
    assert!(stack
        .admin("candidates")
        .1
        .contains("thinking-ram-budget-mib-mib-v1"));

    let workload = [
        (
            "direct_qualified_knowledge",
            KNOWLEDGE,
            Mode::IndependentSynthesis,
        ),
        ("direct_logic", "7 + 4", Mode::DirectComputation),
        ("multi_source_thinking", THREE, Mode::IndependentThinking),
        (
            "reviewed_procedure",
            "Calculate 15 percent of 240",
            Mode::Procedure,
        ),
    ];
    let mut times: [Vec<u64>; 4] = Default::default();
    for round in 0..N {
        for offset in 0..workload.len() {
            let category = (round + offset) % workload.len();
            let (_, question, expected) = workload[category];
            let id = (100 + 4 * round + category) as u64;
            let start = Instant::now();
            let reply = stack.call(id, 1, question);
            times[category].push(start.elapsed().as_micros() as u64);
            assert!(
                matches!(reply, Wire::AssistantWithEvidence { mode, .. } if mode == expected),
                "{reply:?}"
            );
        }
    }
    let post_load = snapshot();
    thread::sleep(Duration::from_secs(2));
    let settled = snapshot();

    let no_memory = Stack {
        socket: root.path().join("no-memory-brain.sock"),
        registry: stack.registry.clone(),
        log: root.path().join("no-memory-brain.log"),
    };
    let no_memory_daemon = no_memory.start_with_memorydb(Some(&root.path().join("absent-db.sock")));
    samples.push(no_memory.expect(
        349,
        Mode::IndependentThinking,
        PERSONAL,
        "could not read the requested personal memory",
    ));
    drop(no_memory_daemon);
    let unavailable_trace = traces(&no_memory.logs(), "guidance_turn ");
    assert_eq!(unavailable_trace[0]["outcome"], "Unavailable");
    assert_eq!(unavailable_trace[0]["evidence_calls"], 1);
    assert_eq!(unavailable_trace[0]["model_calls"], 0);

    let stop = |pid| assert_eq!(unsafe { libc::kill(pid as i32, libc::SIGTERM) }, 0);
    let index_socket = PathBuf::from(std::env::var_os("WISEOWL_INDEX_SOCKET").unwrap());
    stop(index);
    for _ in 0..100 {
        if !index_socket.exists() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(!index_socket.exists());
    samples.push(check(350, TWO, &[], "could not read"));
    let source = corpus
        .join("12-sunlightos/wok-sun-006-sunlightos-applications-desktop-and-user-controls.md");
    let original = fs::read_to_string(&source).unwrap();
    fs::write(
        &source,
        original.replace("sunlightd launches", "sunlightd supervises"),
    )
    .unwrap();
    let revised = Daemon(Command::new(bins.join("wiseowl-indexd")).spawn().unwrap());
    for _ in 0..300 {
        if UnixStream::connect(&index_socket).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    samples.push(check(
        351,
        TWO,
        &["WOK-SUN-002", "WOK-SUN-003"],
        "indirectly",
    ));
    samples.push(check(352, THREE, &[], "do not establish"));
    drop(revised);

    stop(db);
    let db_socket = PathBuf::from(std::env::var_os("WISEOWL_MEMORYDB_SOCKET").unwrap());
    for _ in 0..100 {
        if !db_socket.exists() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    // A personal-memory command isolates the MemoryDB failure from Index.
    let unavailable = stack.call(353, 1, "/recall willow bench");
    assert!(
        matches!(unavailable, Wire::Rejected { code: 503, .. }),
        "{unavailable:?}"
    );
    drop(brain);

    let log = stack.logs();
    let turns = traces(&log, "guidance_turn ");
    let proofs = traces(&log, "grounded_thinking ");
    assert_eq!(
        turns
            .iter()
            .map(|row| row["model_calls"].as_u64().unwrap_or(0))
            .sum::<u64>(),
        0
    );
    assert!(proofs.iter().all(
        |row| row["context_items_after_cleanup"] == 0 && row["context_pins_after_cleanup"] == 0
    ));
    let links: Vec<Value> = serde_json::from_slice(
        &Command::new("ip")
            .args(["-j", "link", "show"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let network = json!({
        "interface_count": links.len(),
        "only_loopback": links.len() == 1 && links[0]["ifname"] == "lo",
        "loopback_state": links.iter().find(|link| link["ifname"] == "lo").map(|link| &link["operstate"]),
    });
    let report = json!({
        "turns": samples,
        "workload": workload.iter().enumerate().map(|(i, (name, question, _))| {
            let counts = |field: &str| turns.iter().filter(|row| row["request_id"].as_u64()
                .is_some_and(|id| (100..100 + (4 * N) as u64).contains(&id) && (id - 100) % 4 == i as u64))
                .map(|row| row[field].as_u64().unwrap()).sum::<u64>();
            json!({"category": name, "question": question, "end_to_end_us": stats(&times[i]),
                "index_reads": counts("evidence_calls") + counts("lexical_calls"),
                "logic_operations": counts("logic_calls"), "verification_operations": counts("verification_calls"),
                "procedure_calls": counts("procedure_calls"), "model_calls": counts("model_calls")})
        }).collect::<Vec<_>>(),
        "resources": { "idle_before": start_idle, "idle_after": end_idle,
            "idle_window_ms": idle_ms,
            "ticks_per_second": unsafe { libc::sysconf(libc::_SC_CLK_TCK) },
            "after_direct": warm_direct, "after_first_reasoning": first_reasoning,
            "after_workload": post_load, "after_settlement": settled },
        "proofs": proofs.iter().filter(|row| row["request_id"].as_u64().is_some_and(|id| id < 100 || id >= 350)).collect::<Vec<_>>(),
        "proof_count": proofs.len(),
        "model_invocations": 0,
        "network": network,
        "grounded_memory_unavailable": true,
        "memorydb_unavailable": true,
        "source_revision_invalidation": true,
        "forgotten_memory_invalidation": true,
    });
    let text = serde_json::to_string_pretty(&report).unwrap();
    if let Some(path) = std::env::var_os("WISEOWL_THINKING02_RESULTS") {
        fs::write(path, format!("{text}\n")).unwrap();
    }
    println!("{text}");
}
