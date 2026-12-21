use super::*;
use serde_json::value::RawValue;
use std::path::Path;

#[derive(Deserialize)]
struct Envelope<'a> {
    timestamp: Option<String>,
    #[serde(rename = "type")]
    kind: String,
    #[serde(borrow)]
    payload: &'a RawValue,
}
#[derive(Default, Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    session_id: Option<String>,
    forked_from_id: Option<String>,
    source: Option<Box<RawValue>>,
    turn_id: Option<String>,
    model: Option<String>,
    thread_settings: Option<Settings>,
    info: Option<Info>,
    compaction_response_id: Option<String>,
    latest_token_usage_record: Option<Response>,
    history_mode: Option<String>,
    history_base: Option<HistoryBase>,
    subagent_history_start_ordinal: Option<u64>,
}
#[derive(Deserialize)]
struct HistoryBase {
    thread_id: Option<String>,
}
#[derive(Deserialize)]
struct Settings {
    model: Option<String>,
}
#[derive(Deserialize)]
struct Response {
    session_id: Option<String>,
    turn_id: Option<String>,
    model: Option<String>,
    response_id: Option<String>,
    usage: Option<Raw>,
    thread_token_usage: Option<Raw>,
}
#[derive(Deserialize)]
struct Info {
    last_token_usage: Option<Raw>,
    total_token_usage: Option<Raw>,
}

#[derive(Copy, Clone, Deserialize, Debug, PartialEq, Eq, Hash)]
struct Raw {
    input_tokens: u64,
    output_tokens: u64,
    cached_input_tokens: Option<u64>,
    cache_write_input_tokens: Option<u64>,
    reasoning_output_tokens: Option<u64>,
}
impl Raw {
    fn counts(self) -> Option<Counts> {
        let r = self.cached_input_tokens.unwrap_or_default();
        let w = self.cache_write_input_tokens.unwrap_or_default();
        if self.input_tokens > MAX
            || self.output_tokens > MAX
            || self.reasoning_output_tokens.unwrap_or_default() > self.output_tokens
        {
            return None;
        }
        Some([
            self.input_tokens.checked_sub(r)?.checked_sub(w)?,
            r,
            w,
            self.output_tokens,
        ])
    }
    fn delta(self, b: Self) -> Option<Self> {
        let diff = |a: Option<u64>, b: Option<u64>| a?.checked_sub(b?);
        Some(Self {
            input_tokens: self.input_tokens.checked_sub(b.input_tokens)?,
            output_tokens: self.output_tokens.checked_sub(b.output_tokens)?,
            cached_input_tokens: diff(self.cached_input_tokens, b.cached_input_tokens),
            cache_write_input_tokens: diff(
                self.cache_write_input_tokens,
                b.cache_write_input_tokens,
            ),
            reasoning_output_tokens: diff(self.reasoning_output_tokens, b.reasoning_output_tokens),
        })
    }
}
fn minus(a: Counts, b: Counts) -> Option<Counts> {
    Some([
        a[0].checked_sub(b[0])?,
        a[1].checked_sub(b[1])?,
        a[2].checked_sub(b[2])?,
        a[3].checked_sub(b[3])?,
    ])
}
fn plus(a: Counts, b: Counts) -> Counts {
    std::array::from_fn(|i| a[i].saturating_add(b[i]))
}

fn interval_key(keys: &Keys, owner: &str, epoch: u32, turn: &str, checkpoint: &str) -> String {
    keys.id(owner, &format!("{epoch}:{turn}:{checkpoint}"))
}

struct Observation {
    call: Call,
    owner: String,
    total: Option<Counts>,
    epoch: u32,
    response: bool,
    paired: bool,
}
struct CheckpointPair {
    response: usize,
    legacy_total: Counts,
    // 跨工具输出的候选先保留两条，直到相邻检查点证明两个累计域同步增长。
    unconfirmed: Option<usize>,
}
#[derive(Default)]
struct Reader {
    owner: String,
    turn: String,
    implicit_turn: bool,
    current: String,
    models: HashMap<String, String>,
    high: Option<Raw>,
    epoch: u32,
    offset: Counts,
    snapshot: Option<(i64, Counts)>,
    observations: Vec<Observation>,
    responses: HashMap<String, usize>,
    pending: Option<usize>,
    after_tool: bool,
    pairs: Vec<CheckpointPair>,
    intervals: HashMap<Counts, Vec<usize>>,
    seen: HashSet<(u32, Counts)>,
    invalid: usize,
}
impl Reader {
    fn push(&mut self, mut item: Observation, compact: bool) {
        let previous = self.pending.take();
        let after_tool = std::mem::take(&mut self.after_tool);
        if item.response {
            if let Some(&pos) = self.responses.get(&item.call.key) {
                let old = &mut self.observations[pos];
                if compact && old.call.basis != "上下文压缩" {
                    old.call.basis = "上下文压缩".into();
                    // 已配对的压缩响应也出现在旧累计中，不能再扣一次。
                    if !old.paired {
                        self.offset = plus(self.offset, old.call.counts);
                    }
                }
                if old.call.turn != item.call.turn
                    && !old.call.turn.is_empty()
                    && !item.call.turn.is_empty()
                {
                    self.invalid += 1;
                } else if item.call.updated > old.call.updated {
                    old.call.updated = item.call.updated;
                    old.call.counts = item.call.counts;
                    old.call.unknown = item.call.unknown;
                    old.call.reasoning = item.call.reasoning;
                    if !item.call.model.is_empty() {
                        old.call.model = item.call.model
                    }
                } else if item.call.updated == old.call.updated
                    && item.call.counts != old.call.counts
                {
                    self.invalid += 1
                }
                return;
            }
        }
        // 以当次计数查候选，再比对所属会话、轮次、累计域。配过的观察不能再次消耗。
        let candidates = self.intervals.entry(item.call.counts).or_default();
        let compatible = |o: &Observation| {
            !o.paired
                && o.call.same_usage(item.call.counts, item.call.reasoning)
                && o.owner == item.owner
                && o.response != item.response
                && o.epoch == item.epoch
                && (o.call.turn == item.call.turn
                    || o.call.turn.is_empty()
                    || item.call.turn.is_empty())
        };
        if !compact {
            let mut exact = candidates.iter().copied().filter(|&i| {
                let o = &self.observations[i];
                compatible(o) && o.total.is_some() && o.total == item.total
            });
            let mut pos = exact.next();
            if exact.next().is_some() {
                pos = None;
                item.call.pending = true
            } else if pos.is_none() {
                let adjacent = previous.filter(|&i| {
                    let o = &self.observations[i];
                    compatible(o) && o.call.turn == item.call.turn && !o.call.turn.is_empty()
                });
                if !after_tool {
                    pos = adjacent;
                } else if let (Some(response), false, Some(legacy_total)) =
                    (adjacent, item.response, item.total)
                {
                    self.pairs.push(CheckpointPair {
                        response,
                        legacy_total,
                        unconfirmed: Some(self.observations.len()),
                    });
                }
            }
            if let Some(i) = pos {
                let old = &mut self.observations[i];
                if item.response {
                    self.responses.insert(item.call.key.clone(), i);
                    item.call.checkpoint = old.call.checkpoint.clone();
                    item.call.interval = old.call.key.clone();
                    if item.call.model.is_empty() {
                        item.call.model = old.call.model.clone()
                    }
                    *old = item;
                } else {
                    if let Some(legacy_total) = item.total {
                        self.pairs.push(CheckpointPair {
                            response: i,
                            legacy_total,
                            unconfirmed: None,
                        });
                    }
                    old.call.interval = item.call.key;
                    old.call.checkpoint = item.call.checkpoint
                }
                old.paired = true;
                return;
            }
        }
        let i = self.observations.len();
        if item.response {
            self.responses.insert(item.call.key.clone(), i);
        }
        if compact {
            self.offset = plus(self.offset, item.call.counts)
        } else {
            candidates.push(i);
            self.pending = Some(i)
        }
        self.observations.push(item);
    }

    fn align_tool_outputs(&mut self) {
        let mut matches = HashSet::new();
        for pair in self.pairs.windows(2) {
            let [a, b] = pair else { continue };
            if a.unconfirmed.is_none() && b.unconfirmed.is_none() {
                continue;
            }
            if pair.iter().any(|p| {
                p.unconfirmed.is_some_and(|i| {
                    let e = &self.observations[i];
                    let r = &self.observations[p.response];
                    e.paired || r.paired || !r.call.same_usage(e.call.counts, e.call.reasoning)
                })
            }) {
                continue;
            }
            let x = &self.observations[a.response];
            let y = &self.observations[b.response];
            let (Some(left), Some(right)) = (x.total, y.total) else {
                continue;
            };
            if x.owner == y.owner
                && x.epoch == y.epoch
                && x.call.turn == y.call.turn
                && minus(right, left) == Some(y.call.counts)
                && minus(b.legacy_total, a.legacy_total) == Some(y.call.counts)
            {
                matches.extend([a.response, b.response]);
            }
        }
        for pair in &self.pairs {
            let Some(i) = pair.unconfirmed else { continue };
            if matches.contains(&pair.response) {
                let (before, after) = self.observations.split_at_mut(i);
                let old = &mut before[pair.response];
                let event = &mut after[0];
                old.call.interval = event.call.key.clone();
                old.call.checkpoint = event.call.checkpoint.clone();
                old.paired = true;
                event.paired = true;
            }
        }
        self.observations.retain(|o| o.response || !o.paired);
    }

    fn response(&mut self, keys: &Keys, r: Response, at: i64, compact: bool) {
        let (Some(id), Some(raw)) = (r.response_id.filter(|s| !s.is_empty()), r.usage) else {
            self.invalid += 1;
            return;
        };
        let owner = r
            .session_id
            .filter(|s| !s.is_empty())
            .map(|s| keys.id("cx", &s))
            .unwrap_or_else(|| self.owner.clone());
        let turn = r
            .turn_id
            .map(|t| keys.id("turn", &t))
            .unwrap_or_else(|| self.turn.clone());
        let Some(counts) = raw.counts() else {
            self.invalid += 1;
            return;
        };
        if counts == [0; 4] {
            return;
        }
        let name = self
            .models
            .get(&turn)
            .cloned()
            .filter(|s| !s.is_empty())
            .or_else(|| r.model.as_deref().map(model).filter(|s| !s.is_empty()))
            .unwrap_or_else(|| self.current.clone());
        let total = r.thread_token_usage.and_then(Raw::counts);
        if compact && self.snapshot.is_some_and(|s| s.0 == at) {
            self.snapshot = total.map(|t| (at, t))
        }
        let projected = total.and_then(|t| minus(t, self.offset));
        let call = Call {
            key: keys.id(&owner, &id),
            at,
            updated: at,
            interval: if compact {
                String::new()
            } else {
                projected
                    .map(|t| {
                        interval_key(
                            keys,
                            &owner,
                            self.epoch,
                            &turn,
                            &keys.id("checkpoint", &format!("{t:?}/{counts:?}")),
                        )
                    })
                    .unwrap_or_default()
            },
            implicit_turn: self.implicit_turn,
            turn,
            model: name,
            counts,
            reasoning: raw.reasoning_output_tokens,
            unknown: raw.cached_input_tokens.is_none() || raw.cache_write_input_tokens.is_none(),
            basis: if compact { "上下文压缩" } else { "响应" }.into(),
            ..Default::default()
        };
        self.push(
            Observation {
                call,
                owner,
                total: projected,
                epoch: self.epoch,
                response: true,
                paired: false,
            },
            compact,
        );
    }

    fn count(&mut self, keys: &Keys, info: Info, at: i64) {
        let Some(raw) = info.total_token_usage else {
            return;
        };
        let Some(total) = raw.counts() else {
            self.invalid += 1;
            return;
        };
        let last = info.last_token_usage;
        let current = last.and_then(Raw::counts);
        let prev = self.high.and_then(Raw::counts);
        if prev == Some(total) {
            return;
        }
        // 旧检查点可能晚于下一笔响应。先匹配尚未配对的精确区间，
        // 避免让延迟抵达的事件回退基线或开启新周期。
        if let Some(counts) = current {
            if prev.is_some_and(|p| minus(total, p).is_none()) {
                let mut matching = self
                    .intervals
                    .get(&counts)
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|&i| {
                        let o = &self.observations[i];
                        o.response
                            && !o.paired
                            && o.owner == self.owner
                            && o.epoch == self.epoch
                            && o.total == Some(total)
                            && o.call
                                .same_usage(counts, last.and_then(|l| l.reasoning_output_tokens))
                            && o.call.turn == self.turn
                    });
                if let Some(i) = matching.next() {
                    if matching.next().is_none() {
                        let o = &mut self.observations[i];
                        o.paired = true;
                        o.call.checkpoint = keys.id("checkpoint", &format!("{total:?}/{counts:?}"));
                        self.seen.insert((self.epoch, total));
                        return;
                    }
                }
            }
        }
        let reset = prev
            .is_some_and(|p| minus(total, p).is_none() || (p != [0; 4] && current == Some(total)));
        if self.seen.contains(&(self.epoch, total)) && !(reset && current == Some(total)) {
            return;
        }
        if reset {
            self.epoch += 1;
            self.high = None;
            self.offset = plus(self.offset, prev.unwrap());
            if let Some(i) = self.pending {
                let o = &mut self.observations[i];
                if o.response
                    && o.owner == self.owner
                    && current.is_some_and(|counts| {
                        o.call
                            .same_usage(counts, last.and_then(|l| l.reasoning_output_tokens))
                    })
                    && o.call.turn == self.turn
                    && (!self.after_tool || o.total == Some(plus(prev.unwrap(), total)))
                {
                    o.epoch = self.epoch;
                    if o.total == Some(total) {
                        self.offset = [0; 4]
                    }
                    o.total = Some(total);
                }
            }
        }
        let old = self.high.replace(raw);
        self.seen.insert((self.epoch, total));
        let value = match (last, old) {
            (Some(l), _) => l,
            (None, Some(p)) => match raw.delta(p) {
                Some(d) => d,
                None => {
                    self.invalid += 1;
                    return;
                }
            },
            (None, None) => raw,
        };
        let Some(counts) = value.counts() else {
            self.invalid += 1;
            return;
        };
        if counts == [0; 4] {
            if let Some((time, thread)) = self.snapshot.take() {
                if time == at {
                    if let Some(offset) = minus(thread, total) {
                        self.offset = offset
                    }
                }
            }
            self.pending = None;
            return;
        }
        let checkpoint = keys.id("checkpoint", &format!("{total:?}/{counts:?}"));
        let key = interval_key(keys, &self.owner, self.epoch, &self.turn, &checkpoint);
        let call = Call {
            key,
            turn: self.turn.clone(),
            legacy: true,
            implicit_turn: self.implicit_turn,
            at,
            updated: at,
            model: self.current.clone(),
            counts,
            checkpoint,
            reasoning: value.reasoning_output_tokens,
            unknown: value.cached_input_tokens.is_none()
                || value.cache_write_input_tokens.is_none(),
            basis: if last.is_some() {
                "用量事件"
            } else if old.is_some() {
                "累计差推算"
            } else {
                "首次累计推算"
            }
            .into(),
            ..Default::default()
        };
        self.push(
            Observation {
                call,
                owner: self.owner.clone(),
                total: Some(total),
                epoch: self.epoch,
                response: false,
                paired: false,
            },
            false,
        );
    }

    fn event(&mut self, keys: &Keys, batch: &mut Batch, line: &[u8]) -> serde_json::Result<()> {
        let e: Envelope = serde_json::from_slice(line)?;
        if !matches!(
            e.kind.as_str(),
            "session_meta"
                | "turn_context"
                | "event_msg"
                | "token_usage_record"
                | "compacted"
                | "response_item"
        ) {
            return Ok(());
        }
        let time = e.timestamp.as_deref().and_then(timestamp);
        if e.kind == "token_usage_record" {
            if let Some(at) = time {
                self.response(keys, serde_json::from_str(e.payload.get())?, at, false)
            }
            return Ok(());
        }
        if e.kind == "response_item" {
            #[derive(Deserialize)]
            struct Boundary {
                role: Option<String>,
                #[serde(rename = "type")]
                kind: Option<String>,
            }
            let b: Boundary = serde_json::from_str(e.payload.get())?;
            if b.role.as_deref() == Some("user") {
                self.pending = None
            } else if matches!(
                b.kind.as_deref(),
                Some("function_call_output" | "custom_tool_call_output")
            ) {
                self.after_tool = true;
            }
            return Ok(());
        }
        let p: Payload = serde_json::from_str(e.payload.get())?;
        let kind = if e.kind == "event_msg" {
            p.kind.as_deref().unwrap_or_default()
        } else {
            &e.kind
        };
        match kind {
            "session_meta" => {
                if let Some(id) = p.id.as_ref().or(p.session_id.as_ref()) {
                    batch.session = keys.id("cx", id)
                }
                self.owner = p
                    .session_id
                    .map(|s| keys.id("cx", &s))
                    .unwrap_or_else(|| batch.session.clone());
                batch.meter = self.owner.clone();
                if let Some(thread) = p.history_base.and_then(|base| base.thread_id) {
                    batch.history_base = keys.id("cx", &thread);
                }
                #[derive(Deserialize)]
                struct Source {
                    subagent: Sub,
                }
                #[derive(Deserialize)]
                struct Sub {
                    thread_spawn: Spawn,
                }
                #[derive(Deserialize)]
                struct Spawn {
                    parent_thread_id: String,
                }
                if let Some(source) = p
                    .source
                    .and_then(|s| serde_json::from_str::<Source>(s.get()).ok())
                {
                    batch.parent_thread =
                        keys.id("cx", &source.subagent.thread_spawn.parent_thread_id);
                }
                batch.parent = keys.id("cx", p.forked_from_id.as_deref().unwrap_or_default());
                if p.history_mode.as_deref() == Some("paginated")
                    && p.subagent_history_start_ordinal.unwrap_or_default() > 0
                {
                    self.snapshot = time.map(|t| (t, [0; 4]))
                }
            }
            "turn_context" | "task_started" | "thread_settings_applied" => {
                if let Some(turn) = p.turn_id {
                    self.implicit_turn = turn.starts_with("rollout-");
                    let next = keys.id("turn", &turn);
                    if self.turn != next || kind == "task_started" {
                        self.pending = None
                    }
                    self.turn = next;
                }
                if let Some(m) = p.model.or(p.thread_settings.and_then(|s| s.model)) {
                    self.current = model(&m);
                    self.models.insert(self.turn.clone(), self.current.clone());
                }
            }
            "user_message" => self.pending = None,
            "token_count" => {
                if let (Some(info), Some(at)) = (p.info, time) {
                    self.count(keys, info, at)
                }
            }
            "compacted" => {
                if let (Some(r), Some(id), Some(at)) =
                    (p.latest_token_usage_record, p.compaction_response_id, time)
                {
                    if r.response_id.as_ref() == Some(&id) {
                        self.response(keys, r, at, true)
                    }
                }
            }
            _ => (),
        }
        Ok(())
    }
}

pub fn read(path: &Path, keys: &Keys, batch: &mut Batch) -> Result<()> {
    let mut reader = Reader {
        owner: batch.session.clone(),
        ..Default::default()
    };
    lines(path, |line, tail| {
        if let Err(e) = reader.event(keys, batch, line) {
            if tail && (e.is_eof() || e.is_syntax()) {
                return Err(e.into());
            }
            reader.invalid += 1
        }
        Ok(())
    })?;
    reader.align_tool_outputs();
    batch.invalid = reader.invalid;
    batch.calls = reader.observations.into_iter().map(|o| o.call).collect();
    Ok(())
}
