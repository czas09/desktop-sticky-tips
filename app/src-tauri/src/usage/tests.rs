use super::*;
use index::{Index, Roots};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{fs, path::Path, time::Instant};
fn usage(n: u64) -> Value {
    json!({"input_tokens":n,"cached_input_tokens":0,"cache_write_input_tokens":0,"output_tokens":n,"reasoning_output_tokens":n})
}
fn event(kind: &str, p: Value, sec: u32) -> String {
    json!({"timestamp":format!("2026-12-17T12:00:{sec:02}Z"),"type":kind,"payload":p}).to_string()
        + "\n"
}
fn meta(id: &str) -> String {
    event(
        "session_meta",
        json!({"id":id,"base_instructions":"PRIVATE_NOTE"}),
        0,
    )
}
fn turn(id: &str) -> String {
    event(
        "turn_context",
        json!({"model":"gpt-6.3-astra","turn_id":id}),
        1,
    )
}
fn response(id: &str, n: u64, total: u64, sec: u32) -> String {
    event(
        "token_usage_record",
        json!({"response_id":id,"usage":usage(n),"thread_token_usage":usage(total)}),
        sec,
    )
}
fn count(n: u64, total: u64) -> String {
    event(
        "event_msg",
        json!({"type":"token_count","info":{"last_token_usage":usage(n),"total_token_usage":usage(total)}}),
        3,
    )
}
fn parse(s: String) -> Batch {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("log");
    fs::write(&p, s).unwrap();
    let mut data = Batch::default();
    codex::read(&p, &Keys(vec![42; 32]), &mut data).unwrap();
    data
}
#[test]
fn pairing_replay_revision_reset() {
    for pair in [
        response("x", 10, 10, 2) + &count(10, 10),
        count(10, 10) + &response("x", 10, 10, 2),
    ] {
        let b = parse(
            meta("a")
                + &turn("t")
                + &pair
                + &count(10, 10)
                + &response("y", 10, 20, 4)
                + &count(10, 20)
                + &response("x", 12, 12, 5)
                + &response("x", 13, 13, 5),
        );
        assert_eq!(b.calls.len(), 2);
        assert_eq!(b.calls[0].counts, [12, 0, 0, 12]);
        assert!(b.calls[0].at < b.calls[0].updated);
        assert_eq!(b.invalid, 1);
    }
    let old = event(
        "event_msg",
        json!({"type":"token_count","info":{"total_token_usage":usage(4)}}),
        4,
    );
    let b = parse(
        meta("a")
            + &old
            + &count(0, 6)
            + &count(1, 7)
            + &count(1, 7)
            + &count(3, 3)
            + &count(10, 10),
    );
    assert_eq!(b.calls.len(), 4);
    assert_eq!(b.calls[0].basis, "首次累计推算");
    assert_eq!(b.calls[0].reasoning, Some(4));
}
#[test]
fn compaction_and_delayed_model() {
    let compact = |id: &str| {
        event(
            "compacted",
            json!({"compaction_response_id":id,"latest_token_usage_record":{"response_id":"cmp","usage":usage(2),"thread_token_usage":usage(2)}}),
            2,
        )
    };
    let b = parse(
        meta("a")
            + &turn("t")
            + &compact("wrong")
            + &compact("cmp")
            + &response("cmp", 2, 2, 2)
            + &response("x", 1, 3, 3)
            + &count(1, 1)
            + &event("turn_context", json!({"turn_id":"u","model":"other"}), 4)
            + &event(
                "token_usage_record",
                json!({"turn_id":"t","response_id":"late","usage":usage(3)}),
                5,
            ),
    );
    assert_eq!(b.calls.len(), 3);
    assert_eq!(b.calls[2].model, "gpt-6.3-astra");
    assert_eq!(b.calls[0].basis, "上下文压缩");
}
#[test]
fn fork_prefix_only() {
    let a = parse(meta("a") + &turn("x") + &count(1, 1));
    let b = parse(
        event("session_meta", json!({"id":"b","forked_from_id":"a"}), 0)
            + &turn("x")
            + &count(1, 1)
            + &turn("y")
            + &count(2, 3),
    );
    assert_eq!(
        Report::build([&b].into_iter(), Status::default())
            .status
            .pending,
        2
    );
    let r = Report::build([&a, &b].into_iter(), Status::default());
    assert_eq!(r.sessions[&b.session].len(), 1);
    assert_eq!(r.sessions[&b.session][0].counts[0], 2);
}
fn setup(root: &Path) -> (Index, Roots) {
    let roots = Roots {
        codex: root.join("codex"),
        gemini: root.join("gemini"),
    };
    fs::create_dir_all(roots.codex.join("sessions")).unwrap();
    (Index::open(&root.join("index.sqlite3")).unwrap(), roots)
}
fn scan(i: &mut Index, r: &Roots, rebuild: bool) -> Report {
    i.scan(r, rebuild, || true, |_, _| {}).unwrap();
    i.report()
}
fn db(path: &Path) -> Connection {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let c = Connection::open(path).unwrap();
    c.execute_batch(
        "PRAGMA journal_mode=WAL; CREATE TABLE gen_metadata(idx INTEGER,data BLOB);
    CREATE TABLE steps(idx INTEGER,metadata BLOB);
    INSERT INTO gen_metadata VALUES(0,x'0a109a010d67656d696e692d342d6e656f6e');
    INSERT INTO gen_metadata VALUES(1,x'0a10aa010d67656d696e692d342d6e656f6e');
    INSERT INTO steps VALUES (0,x'0a0208014a0b10011802200328045a0178');
    INSERT INTO steps VALUES (1,x'0a0208024a0b10051802200328045a0178a201021801');
    INSERT INTO steps VALUES (2,x'ff');",
    )
    .unwrap();
    c
}
#[test]
fn wal_channels_and_cli() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut i, r) = setup(tmp.path());
    let folder = r.gemini.join("antigravity/conversations");
    let c = db(&folder.join("a.db"));
    let _other = db(&folder.join("b.db"));
    let _insiders = db(&r.gemini.join("antigravity-insiders/conversations/a.db"));
    let report = scan(&mut i, &r, false);
    assert_eq!(report.sessions.len(), 2);
    for list in report.sessions.values() {
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].counts, [5, 4, 3, 2]);
        assert_eq!(list[0].model.as_ref(), "gemini-4-neon");
    }
    c.execute_batch("INSERT INTO steps VALUES(3,x'0a0208034a0410011802');")
        .unwrap();
    let updated = scan(&mut i, &r, false);
    assert_eq!(updated.status.total, 1);
    assert_eq!(updated.sessions.values().map(Vec::len).sum::<usize>(), 3);
    let cli = r
        .gemini
        .join("antigravity-cli/brain/a/.system_generated/logs");
    fs::create_dir_all(&cli).unwrap();
    let row = |n| {
        json!({"step_index":0,"created_at":"2026-12-17T00:00:00Z","source":"MODEL","input_tokens":n,"cache_read_tokens":20,"output_tokens":2}).to_string()+"\n"
    };
    fs::write(cli.join("transcript_full.jsonl"), row(3) + &row(6)).unwrap();
    let get = |r: Report| {
        r.sessions
            .into_values()
            .flatten()
            .find(|v| v.channel == Channel::Cli)
            .unwrap()
    };
    let call = get(scan(&mut i, &r, false));
    assert_eq!(call.counts, [6, 20, 0, 2]);
    assert_eq!(call.model.as_ref(), "未识别的模型");
    let _db = db(&r.gemini.join("antigravity-cli/conversations/a.db"));
    assert_eq!(get(scan(&mut i, &r, false)).model.as_ref(), "gemini-4-neon");
}
#[test]
fn restart_rewrite_archive_and_redaction() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut i, r) = setup(tmp.path());
    let p = r.codex.join("sessions/rollout-SECRET.jsonl");
    let z = p.with_extension("jsonl.zst");
    let s = meta("PRIVATE_ID") + &turn("t") + &response("SECRET_RESPONSE", 1, 1, 2);
    fs::write(&p, &s).unwrap();
    fs::write(&z, zstd::encode_all(s.as_bytes(), 1).unwrap()).unwrap();
    let first = scan(&mut i, &r, false);
    assert_eq!(first.status.total, 1);
    assert_eq!(first.sessions.len(), 1);
    drop(i);
    let raw = fs::read(tmp.path().join("index.sqlite3")).unwrap();
    for marker in ["SECRET", "PRIVATE"] {
        assert!(!String::from_utf8_lossy(&raw).contains(marker))
    }
    let (mut i, r) = setup(tmp.path());
    assert_eq!(scan(&mut i, &r, false).status.total, 0);
    fs::remove_file(&p).unwrap();
    assert_eq!(scan(&mut i, &r, false).sessions.len(), 1);
    fs::write(&z, [1, 2, 3]).unwrap();
    assert_eq!(scan(&mut i, &r, false).status.failed[0], 1);
    assert_eq!(i.report().sessions.len(), 1);
    fs::remove_file(z).unwrap();
    let archive = r.codex.join("archived_sessions");
    fs::create_dir(&archive).unwrap();
    let a = archive.join("rollout-b.jsonl");
    fs::write(&a, &s).unwrap();
    let stable = scan(&mut i, &r, false);
    assert_eq!(stable.sessions.len(), 1);
    fs::write(&a, s.clone() + "{\"type\":").unwrap();
    assert_eq!(scan(&mut i, &r, false).status.failed[1], 1);
    fs::write(&a, s + &response("y", 1, 2, 3)).unwrap();
    for rebuild in [false, true] {
        assert_eq!(
            scan(&mut i, &r, rebuild)
                .sessions
                .values()
                .next()
                .unwrap()
                .len(),
            2
        )
    }
    fs::remove_file(a).unwrap();
    assert!(scan(&mut i, &r, false).sessions.is_empty());
}
#[test]
#[ignore = "本机只读验收，使用临时索引"]
fn local_check() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut i, _) = setup(tmp.path());
    let r = Roots::local().unwrap();
    let start = Instant::now();
    let report = scan(&mut i, &r, false);
    println!(
        "elapsed {:?} failed {:?} issues {} pending {}",
        start.elapsed(),
        report.status.failed,
        report.status.invalid,
        report.status.pending
    );
    for ch in [Channel::Codex, Channel::Desktop] {
        assert!(report.sessions.values().flatten().any(|i| i.channel == ch))
    }
    drop(i);
    let start = Instant::now();
    let (mut i, _) = setup(tmp.path());
    let _ = i.report();
    println!("warm {:?}", start.elapsed());
    let updated = scan(&mut i, &r, false);
    println!(
        "changed {} failed {:?} issues {} pending {}",
        updated.status.total, updated.status.failed, updated.status.invalid, updated.status.pending
    );
}
#[test]
#[ignore = "1500 文件性能验收"]
fn benchmark() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut i, r) = setup(tmp.path());
    for n in 0..1500 {
        let p = r.codex.join(format!("sessions/rollout-{n}.jsonl.zst"));
        let s = meta(&format!("s{n}")) + &turn("t") + &response("r", 1, 1, 2);
        fs::write(p, zstd::encode_all(s.as_bytes(), 1).unwrap()).unwrap();
    }
    let start = Instant::now();
    let report = scan(&mut i, &r, false);
    println!("cold {:?}", start.elapsed());
    assert_eq!(report.sessions.len(), 1500);
    drop(i);
    let start = Instant::now();
    let (mut i, r) = setup(tmp.path());
    let report = i.report();
    let page = report.snapshot(
        serde_json::from_value(json!({"period":"All","limit":101})).unwrap(),
        1,
    );
    let page = serde_json::to_value(page).unwrap();
    assert_eq!(page["sessions"].as_array().unwrap().len(), 100);
    println!("warm {:?}", start.elapsed());
    let start = Instant::now();
    assert_eq!(scan(&mut i, &r, false).status.total, 0);
    println!("unchanged {:?}", start.elapsed());
    let p = r.codex.join("sessions/rollout-1.jsonl");
    fs::write(p, meta("s1") + &turn("t") + &response("r", 2, 2, 2)).unwrap();
    let start = Instant::now();
    assert_eq!(scan(&mut i, &r, false).status.total, 1);
    println!("changed {:?}", start.elapsed());
}

#[test]
fn published_calls_share_strings_and_keep_tie_order() {
    let batch = Batch {
        session: "s".into(),
        calls: ["b", "a"]
            .map(|key| Call {
                key: key.into(),
                at: 1,
                model: "gemini-4-neon".into(),
                basis: "计数".into(),
                counts: [if key == "a" { 1 } else { 2 }, 0, 0, 0],
                ..Default::default()
            })
            .into(),
        ..Default::default()
    };
    let report = Report::build([&batch].into_iter(), Status::default());
    let rows = &report.sessions["s"];
    assert_eq!(rows[0].counts[0], 1);
    assert!(Arc::ptr_eq(&rows[0].model, &rows[1].model));
    assert!(Arc::ptr_eq(&rows[0].basis, &rows[1].basis));
    assert_eq!(rows[0].quote().cost, rows[0].cost);
    let before = std::mem::size_of::<(Channel, Call, price::Quote)>();
    let after = std::mem::size_of::<report::Item>();
    println!("published item bytes: {before} -> {after}");
    assert!(after < before / 2);
}

#[test]
fn period_model_paging_and_privacy() {
    use chrono::Local;
    let mut b = parse(
        meta("PRIVATE_THREAD")
            + &turn("PRIVATE_TURN")
            + &response("PRIVATE_RESPONSE", 1, 1, 2)
            + &response("y", 2, 3, 3)
            + &response("z", 3, 6, 4),
    );
    let today = Local::now()
        .date_naive()
        .and_hms_opt(12, 0, 0)
        .unwrap()
        .and_local_timezone(Local)
        .earliest()
        .unwrap();
    b.calls[0].at = (today - chrono::Days::new(7)).timestamp_micros();
    b.calls[1].at = (today - chrono::Days::new(6)).timestamp_micros();
    b.calls[2].at = today.timestamp_micros();
    b.calls[2].model = "gemini-4-neon".into();
    let r = Report::build([&b].into_iter(), Status::default());
    let query = || {
        serde_json::from_value(json!({"period":"Week","model":"gemini-4-neon","revision":7}))
            .unwrap()
    };
    let page = serde_json::to_value(r.snapshot(query(), 7)).unwrap();
    assert_eq!(page["summary"]["count"], 2);
    assert_eq!(page["sessions"][0]["sum"]["count"], 1);
    let detail = serde_json::to_value(r.detail(query(), &b.session).unwrap()).unwrap();
    assert_eq!(detail["row"]["sum"], page["sessions"][0]["sum"]);
    assert!(!detail.to_string().contains("PRIVATE"));
    assert!(!page.to_string().contains("PRIVATE"));
    assert!(Usage::default().current(&query()).is_err());

    // 模拟昨天完成的刷新。今天再查列表和详情时，不能让今天的新记录挤掉旧记录。
    let status = Status {
        as_of: (today - chrono::Days::new(1)).timestamp_millis(),
        ..Default::default()
    };
    let frozen = Report::build([&b].into_iter(), status);
    let week = || serde_json::from_value(json!({"period":"Week"})).unwrap();
    let page = serde_json::to_value(frozen.snapshot(week(), 8)).unwrap();
    let detail = serde_json::to_value(frozen.detail(week(), &b.session)).unwrap();
    assert_eq!(page["summary"]["count"], 2);
    assert_eq!(page["sessions"][0]["at"], b.calls[1].at / 1000);
    assert_eq!(detail["row"], page["sessions"][0]);
}
#[test]
fn locks_and_missing_cli_tokens() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut i, r) = setup(tmp.path());
    let path = r.gemini.join("antigravity/conversations/a.db");
    let c = db(&path);
    c.execute_batch("PRAGMA journal_mode=DELETE;").unwrap();
    assert_eq!(scan(&mut i, &r, false).sessions.len(), 1);
    c.execute_batch("BEGIN EXCLUSIVE;").unwrap();
    let busy = scan(&mut i, &r, true);
    assert_eq!(busy.status.failed[2], 1);
    assert_eq!(busy.sessions.len(), 1);
    c.execute_batch("ROLLBACK;").unwrap();
    let cli = r
        .gemini
        .join("antigravity-cli/brain/a/.system_generated/logs");
    fs::create_dir_all(&cli).unwrap();
    fs::write(
        cli.join("transcript_full.jsonl"),
        json!({"source":"MODEL","step_index":0}).to_string(),
    )
    .unwrap();
    let ok = scan(&mut i, &r, true);
    assert_eq!(ok.status.failed, [0; 5]);
    assert_eq!(ok.status.unsupported, 1);
}
#[test]
fn explicit_cache_fields_and_boundaries() {
    let mut r = usage(12);
    r["cached_input_tokens"] = json!(5);
    r["cache_write_input_tokens"] = json!(4);
    let mut b = parse(
        meta("a")
            + &turn("t")
            + &event(
                "token_usage_record",
                json!({"response_id":"x","usage":r}),
                2,
            ),
    );
    assert_eq!(b.calls[0].counts, [3, 5, 4, 12]);
    r["cached_input_tokens"] = json!(9);
    b = parse(
        meta("a")
            + &turn("t")
            + &event(
                "token_usage_record",
                json!({"response_id":"x","usage":r}),
                2,
            ),
    );
    assert_eq!(b.invalid, 1);
    assert!(b.calls.is_empty());
    let b = parse(
        meta("a")
            + &turn("t")
            + &response("x", 3, 20, 2)
            + &event("event_msg", json!({"type":"user_message"}), 3)
            + &count(3, 3),
    );
    assert_eq!(b.calls.len(), 2);
}

#[test]
fn segmented_history_and_out_of_order_checks() {
    let old = parse(meta("a") + &turn("t") + &count(3, 3));
    let new = parse(meta("a") + &turn("t") + &response("x", 3, 3, 2));
    let r = Report::build([&old, &new].into_iter(), Status::default());
    assert_eq!(r.sessions[&old.session].len(), 1);
    let delayed = parse(
        meta("a")
            + &turn("t")
            + &response("a", 3, 3, 2)
            + &response("b", 4, 7, 3)
            + &count(4, 7)
            + &count(3, 3)
            + &count(5, 12),
    );
    assert_eq!(delayed.calls.len(), 3);
}

#[test]
fn pair_only_equal_usage_and_do_not_shift_later_responses() {
    let b = parse(
        meta("s")
            + &turn("t")
            + &count(2, 8)
            + &response("a", 3, 11, 4)
            + &count(3, 11)
            + &response("b", 4, 15, 5)
            + &count(4, 15),
    );
    assert_eq!(b.calls.len(), 3);
    assert!(b.calls[0].legacy);
    assert!(b.calls[1..]
        .iter()
        .all(|c| !c.legacy && !c.checkpoint.is_empty()));
    let changed = count(3, 3).replace(
        r#""reasoning_output_tokens":3"#,
        r#""reasoning_output_tokens":2"#,
    );
    let b = parse(meta("s") + &turn("t") + &response("a", 3, 3, 2) + &changed);
    assert_eq!(b.calls.len(), 2);
    let report = Report::build([&b].into_iter(), Status::default());
    assert_eq!(report.status.pending, 1);
    assert_eq!(report.sessions[&b.session].len(), 1);
}

#[test]
fn shifted_totals_across_tool_output_require_matching_deltas() {
    let tool = event(
        "response_item",
        json!({"type":"custom_tool_call_output"}),
        3,
    );
    let first = meta("s") + &turn("t") + &response("a", 3, 3, 2) + &tool + &count(3, 13);
    assert_eq!(parse(first.clone()).calls.len(), 2);
    let next = first + &response("b", 4, 7, 4) + &tool;
    let ok = parse(next.clone() + &count(4, 17));
    assert_eq!(ok.calls.len(), 2);
    assert!(ok
        .calls
        .iter()
        .all(|c| !c.legacy && !c.checkpoint.is_empty()));
    assert_eq!(parse(next + &count(4, 19)).calls.len(), 4);
}

#[test]
fn paired_compaction_keeps_the_legacy_baseline() {
    let compact = event(
        "compacted",
        json!({"compaction_response_id":"x","latest_token_usage_record":{
        "response_id":"x","usage":usage(2),"thread_token_usage":usage(2)}}),
        4,
    );
    let b = parse(
        meta("a")
            + &turn("t")
            + &response("x", 2, 2, 2)
            + &count(2, 2)
            + &compact
            + &response("y", 3, 5, 5)
            + &event("response_item", json!({"type":"function_call_output"}), 6)
            + &count(3, 5),
    );
    assert_eq!(b.calls.len(), 2);
    assert_eq!(b.calls[0].basis, "上下文压缩");
    assert!(!b.calls[1].checkpoint.is_empty());
}

#[test]
fn restored_checkpoint_needs_the_original_response_and_meter() {
    let original = parse(meta("s") + &turn("t") + &response("a", 3, 8, 2) + &count(3, 8));
    let restored = |id, meter, base, n| {
        parse(
            event(
                "session_meta",
                json!({
                    "id":id, "session_id":meter, "history_base":{"thread_id":base}
                }),
                0,
            ) + &turn("next")
                + &count(3, n)
                + &response("b", 4, n + 4, 5)
                + &count(4, n + 4),
        )
    };
    let size = |a: &Batch, b: &Batch| {
        Report::build([a, b].into_iter(), Status::default())
            .sessions
            .values()
            .map(Vec::len)
            .sum::<usize>()
    };
    let next = restored("s", "s", "s", 8);
    assert_eq!(size(&next, &original), 2);
    assert_eq!(size(&original, &next), 2);
    assert_eq!(size(&Batch::default(), &next), 2);
    assert_eq!(size(&original, &restored("s", "s", "other", 8)), 3);
    assert_eq!(size(&original, &restored("s", "other", "s", 8)), 3);
    assert_eq!(size(&original, &restored("s", "s", "s", 9)), 3);
    let independent = parse(meta("other") + &turn("t") + &count(3, 8));
    assert_eq!(size(&original, &independent), 2);
    let replay = parse(
        event("session_meta", json!({"id":"other","session_id":"s"}), 0)
            + &turn("t")
            + &count(3, 8),
    );
    assert_eq!(size(&original, &replay), 1);
}

#[test]
fn codex_append_after_discovery_uses_the_matching_stamp() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut index, roots) = setup(tmp.path());
    let path = roots.codex.join("sessions/rollout-live.jsonl");
    let first = meta("a") + &turn("t") + &response("first", 1, 1, 1);
    fs::write(&path, &first).unwrap();
    scan(&mut index, &roots, false);
    let second = first + &response("second", 1, 2, 2);
    fs::write(&path, &second).unwrap();
    index
        .scan(
            &roots,
            false,
            || true,
            |_, published| {
                if !published {
                    // 模拟枚举完成、解析开始前，活跃会话又写入一条记录。
                    fs::write(&path, second.clone() + &response("third", 1, 3, 3)).unwrap();
                }
            },
        )
        .unwrap();
    assert_eq!(index.status.failed[0], 0);
    assert_eq!(index.report().sessions.values().next().unwrap().len(), 3);
    assert_eq!(scan(&mut index, &roots, false).status.total, 0);
}

#[test]
fn large_generator_preserves_late_model_and_bad_record_detection() {
    use prost::encoding::{encode_key, encode_varint, WireType};
    let tmp = tempfile::tempdir().unwrap();
    let (mut index, roots) = setup(tmp.path());
    let db = db(&roots.gemini.join("antigravity/conversations/large.db"));
    let mut info = vec![];
    let padding = 7 * 1024 * 1024;
    encode_key(2, WireType::LengthDelimited, &mut info);
    encode_varint(padding as u64, &mut info);
    info.resize(info.len() + padding, 0);
    encode_key(19, WireType::LengthDelimited, &mut info);
    info.push(13);
    info.extend_from_slice(b"gemini-4-neon");
    // 只有 CLI 需要的 last_step_index 映射也在大字段之后。
    let mut map = vec![];
    for (tag, value) in [(1, "last_step_index"), (2, "6")] {
        encode_key(tag, WireType::LengthDelimited, &mut map);
        encode_varint(value.len() as u64, &mut map);
        map.extend_from_slice(value.as_bytes());
    }
    encode_key(20, WireType::LengthDelimited, &mut info);
    encode_varint(map.len() as u64, &mut info);
    info.extend_from_slice(&map);
    let mut generator = vec![];
    encode_key(1, WireType::LengthDelimited, &mut generator);
    encode_varint(info.len() as u64, &mut generator);
    generator.extend_from_slice(&info);
    db.execute("UPDATE gen_metadata SET data=?1 WHERE idx=1", [&generator])
        .unwrap();
    db.execute("DELETE FROM steps WHERE idx=2", []).unwrap();
    // Neon 无独立缓存写入单价，用无写入的实际计价路径验证模型映射。
    db.execute(
        "UPDATE steps SET metadata=x'0a0208024a0b10051802200028045a0178a201021801' WHERE idx=1",
        [],
    )
    .unwrap();
    let report = scan(&mut index, &roots, false);
    assert_eq!(report.status.failed, [0; 5]);
    assert_eq!(report.status.invalid, 0);
    let items = report.sessions.values().next().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].model.as_ref(), "gemini-4-neon");
    assert_eq!(items[0].quote().priced_as, Some("gemini-4-neon"));
    assert_eq!(items[0].cost, Some(5 * 3000 + 4 * 150 + 2 * 15000));
    let mut cli = Batch {
        channel: Channel::Cli,
        ..Default::default()
    };
    let models =
        antigravity::read(db.path().unwrap().as_ref(), &Keys(vec![42; 32]), &mut cli).unwrap();
    assert_eq!(models[&7], "gemini-4-neon");
    assert_eq!(cli.invalid, 0);
    // 旧指纹即使源文件没变也要失效，刷新后再进入无需重复读取。
    drop(index);
    let cache = Connection::open(tmp.path().join("index.sqlite3")).unwrap();
    cache
        .execute("UPDATE files SET stamp=replace(stamp,'ag2:', 'ag1:')", [])
        .unwrap();
    drop(cache);
    let (mut index, _) = setup(tmp.path());
    let migrated = scan(&mut index, &roots, false);
    assert_eq!(migrated.status.total, 1);
    assert_eq!(migrated.status.invalid, 0);
    assert_eq!(scan(&mut index, &roots, false).status.total, 0);
    generator.pop();
    db.execute("UPDATE gen_metadata SET data=?1 WHERE idx=1", [&generator])
        .unwrap();
    let report = scan(&mut index, &roots, false);
    assert_eq!(report.status.invalid, 1);
    assert_eq!(
        report.sessions.values().next().unwrap()[0].model.as_ref(),
        "未识别的模型"
    );
}

#[test]
fn cached_report_restores_without_scanning_sources() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("absent/index.sqlite3");
    assert!(load_cached_report(&missing).unwrap().is_none());
    assert!(!missing.exists());
    assert!(!missing.parent().unwrap().exists());

    let (mut index, roots) = setup(tmp.path());
    let p = roots.codex.join("sessions/rollout-cached.jsonl");
    fs::write(
        &p,
        meta("s1") + &turn("t1") + &response("r1", 2, 2, 2),
    )
    .unwrap();
    let scanned = scan(&mut index, &roots, false);
    assert!(scanned.status.as_of > 0);
    assert_eq!(scanned.sessions.len(), 1);
    drop(index);

    // 删除源文件后，仅从缓存索引仍可恢复上次读取结果。
    fs::remove_file(&p).unwrap();
    let state = Usage::default();
    state.ensure_cached(&tmp.path().join("index.sqlite3"));
    let p = state.published.lock().unwrap();
    assert!(p.loaded);
    assert_eq!(p.revision, 1);
    assert_eq!(p.report.status.as_of, scanned.status.as_of);
    assert_eq!(p.report.sessions.len(), 1);
}
