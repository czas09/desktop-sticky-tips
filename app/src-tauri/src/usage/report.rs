use super::*;
use chrono::{Local, NaiveDate, TimeZone};
use std::collections::BTreeMap;

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Status {
    pub as_of: i64,
    pub total: usize,
    pub done: usize,
    pub failed: [usize; 5],
    pub found: [bool; 5],
    pub invalid: usize,
    pub pending: usize,
    pub unsupported: usize,
}
pub struct Item {
    pub channel: Channel,
    pub call: Call,
    pub quote: price::Quote,
}
#[derive(Default)]
pub struct Report {
    pub status: Status,
    boundaries: [i64; 4],
    pub sessions: BTreeMap<String, Vec<Item>>,
}

impl Report {
    pub fn build<'a>(files: impl Iterator<Item = &'a Batch> + Clone, mut status: Status) -> Self {
        let mut turns: HashMap<&str, HashSet<&str>> = HashMap::new();
        let mut checks: HashMap<&str, HashSet<&str>> = HashMap::new();
        let parents: HashSet<_> = files
            .clone()
            .filter_map(|b| (!b.parent.is_empty()).then_some(&b.parent))
            .collect();
        for b in files.clone().filter(|b| parents.contains(&b.session)) {
            let t = turns.entry(&b.session).or_default();
            let c = checks.entry(&b.session).or_default();
            for item in &b.calls {
                if !item.turn.is_empty() && !item.implicit_turn {
                    t.insert(&item.turn);
                }
                if !item.checkpoint.is_empty() {
                    c.insert(&item.checkpoint);
                }
            }
        }
        // 每次从未裁剪的候选确定归属。移除父库或找回分叉来源后，旧副本仍能参与判定。
        // 同一 rollout 分段中，一份可能只写入旧事件，另一份还有响应 ID。
        // 仅在会话、轮次、计数周期、累计值和本次计数都匹配时升级身份。
        let mut intervals = HashMap::new();
        for b in files.clone() {
            for c in b.calls.iter().filter(|c| !c.interval.is_empty()) {
                intervals
                    .entry(c.interval.as_str())
                    .and_modify(|saved: &mut Option<&Call>| {
                        if saved.is_some_and(|old| old.key != c.key) {
                            *saved = None
                        }
                    })
                    .or_insert(Some(c));
            }
        }
        let mut owned: HashMap<&str, (&Batch, &Call, i64)> = HashMap::new();
        for b in files {
            status.invalid += b.invalid;
            status.unsupported += usize::from(b.unsupported);
            let mut prefix = !b.parent.is_empty();
            for c in &b.calls {
                if prefix {
                    if let Some(parent) = turns.get(b.parent.as_str()) {
                        if !parent.is_empty()
                            && !c.turn.is_empty()
                            && !c.implicit_turn
                            && !parent.contains(c.turn.as_str())
                        {
                            prefix = false
                        } else if checks[b.parent.as_str()].contains(c.checkpoint.as_str()) {
                            continue;
                        }
                    } else if c.legacy {
                        status.pending += 1;
                        continue;
                    }
                }
                if c.legacy {
                    if let Some(response) = intervals.get(c.key.as_str()) {
                        if response.is_none_or(|r| !r.same_usage(c.counts, c.reasoning)) {
                            status.pending += 1
                        }
                        continue;
                    }
                }
                if c.pending {
                    status.pending += 1;
                    continue;
                }
                owned
                    .entry(&c.key)
                    .and_modify(|old| {
                        if b.channel == Channel::Codex {
                            let at = old.2.min(c.at);
                            if c.updated > old.1.updated {
                                *old = (b, c, at)
                            } else if c.updated == old.1.updated && c.counts != old.1.counts {
                                status.invalid += 1
                            }
                            old.2 = at;
                        }
                    })
                    .or_insert((b, c, c.at));
            }
        }
        // 恢复历史后，新轮次开头可能先重复上一段的末次用量。只认有明确来源、
        // 相同计量会话和完整检查点的旧响应。原段缺失时保留这笔用量。
        let mut confirmed = HashMap::new();
        for &(b, c, at) in owned.values() {
            if !c.legacy && !c.checkpoint.is_empty() && !b.meter.is_empty() {
                let key = (&b.session, &b.meter, &c.checkpoint, c.counts, c.reasoning);
                let first = confirmed.entry(key).or_insert(at);
                *first = (*first).min(at);
            }
        }
        owned.retain(|_, (b, c, at)| {
            if b.history_base.is_empty()
                || !c.legacy
                || c.basis != "用量事件"
                || !b.calls.first().is_some_and(|first| first.key == c.key)
            {
                return true;
            }
            let key = (
                &b.history_base,
                &b.meter,
                &c.checkpoint,
                c.counts,
                c.reasoning,
            );
            confirmed.get(&key).is_none_or(|first| *first >= *at)
        });
        let mut report = Self {
            boundaries: Self::boundaries(status.as_of),
            status,
            ..Default::default()
        };
        for (_, (b, c, at)) in owned {
            let mut call = c.clone();
            call.at = at;
            if call.model.is_empty() {
                call.model = "未识别的模型".into()
            }
            let quote = price::quote(&call.model, call.counts, !call.unknown);
            report
                .sessions
                .entry(b.session.clone())
                .or_default()
                .push(Item {
                    channel: b.channel,
                    call,
                    quote,
                });
        }
        for items in report.sessions.values_mut() {
            items.sort_by(|a, b| (a.call.at, &a.call.key).cmp(&(b.call.at, &b.call.key)))
        }
        report
    }
}

#[derive(Default, Serialize)]
struct Sum {
    counts: Counts,
    tokens: u64,
    cost: u128,
    missing: usize,
    count: usize,
    unknown: usize,
    hit: Option<f64>,
    #[serde(skip)]
    read: u64,
    #[serde(skip)]
    prompt: u64,
}
impl Sum {
    fn add(&mut self, i: &Item) {
        self.count += 1;
        for (dst, n) in self.counts.iter_mut().zip(i.call.counts) {
            *dst += n;
            self.tokens += n
        }
        if i.call.unknown {
            self.unknown += 1
        } else {
            self.read += i.call.counts[1];
            self.prompt += i.call.counts[..3].iter().sum::<u64>();
            self.hit = (self.prompt > 0)
                .then(|| ((self.read as f64 * 1000.) / self.prompt as f64).round() / 10.);
        }
        if let Some(cost) = i.quote.cost {
            self.cost += cost as u128
        } else {
            self.missing += 1
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
pub enum Period {
    Today,
    Week,
    Month,
    All,
}
#[derive(Deserialize, Clone, Copy)]
pub enum Sort {
    Recent,
    Cost,
    Tokens,
}
#[derive(Deserialize)]
pub struct Query {
    period: Period,
    pub revision: Option<u64>,
    source: Option<String>,
    model: Option<String>,
    sort: Option<Sort>,
    cursor: Option<usize>,
    limit: Option<usize>,
}
impl Report {
    // 固定刷新当时的自然日边界，跨日或切换时区后翻页仍查询同一时段。
    fn boundaries(as_of: i64) -> [i64; 4] {
        let day = if as_of > 0 {
            Local
                .timestamp_millis_opt(as_of)
                .single()
                .unwrap_or_else(Local::now)
        } else {
            Local::now()
        }
        .date_naive();
        let midnight = |day: NaiveDate| {
            // 夏令时可能跳过零点，取这一天实际存在的第一个本地时刻。
            let start = day.and_hms_opt(0, 0, 0).unwrap();
            (0..=1440)
                .find_map(|m| {
                    Local
                        .from_local_datetime(&(start + chrono::Duration::minutes(m)))
                        .earliest()
                })
                .map_or_else(
                    || start.and_utc().timestamp_micros(),
                    |time| time.timestamp_micros(),
                )
        };
        [
            midnight(day),
            midnight(day - chrono::Days::new(6)),
            midnight(day - chrono::Days::new(29)),
            midnight(day.succ_opt().unwrap()),
        ]
    }
    fn range(&self, period: Period) -> (i64, i64) {
        let [today, week, month, end] = self.boundaries;
        let start = match period {
            Period::Today => today,
            Period::Week => week,
            Period::Month => month,
            Period::All => 0,
        };
        (start, end)
    }
}
impl Query {
    fn matches(&self, item: &Item) -> bool {
        self.source
            .as_ref()
            .is_none_or(|s| s == item.channel.source())
            && self.model.as_ref().is_none_or(|s| s == &item.call.model)
    }
    fn page<T>(&self, mut rows: Vec<T>) -> (Vec<T>, Option<usize>) {
        let start = self.cursor.unwrap_or(0).min(rows.len());
        let end = (start + self.limit.unwrap_or(30).clamp(1, 100)).min(rows.len());
        let next = (end < rows.len()).then_some(end);
        (rows.drain(start..end).collect(), next)
    }
}
#[derive(Serialize)]
struct Row {
    id: String,
    source: &'static str,
    channel: Channel,
    at: i64,
    models: Vec<String>,
    sum: Sum,
}
#[derive(Serialize)]
pub struct Snapshot {
    revision: u64,
    status: Status,
    price_version: &'static str,
    summary: Sum,
    sources: BTreeMap<String, Sum>,
    models: BTreeMap<String, Sum>,
    sessions: Vec<Row>,
    count: usize,
    next: Option<usize>,
}
#[derive(Serialize)]
pub struct Detail {
    row: Row,
    calls: Vec<Line>,
    next: Option<usize>,
}
#[derive(Serialize)]
struct Line {
    at: i64,
    model: String,
    counts: Counts,
    reasoning: Option<u64>,
    basis: String,
    unknown: bool,
    #[serde(flatten)]
    quote: price::Quote,
}
fn row<'a>(id: &str, items: impl Iterator<Item = &'a Item>) -> Option<Row> {
    let mut sum = Sum::default();
    let mut at = 0;
    let mut models = Vec::new();
    let mut channel = Channel::default();
    for i in items {
        sum.add(i);
        channel = i.channel;
        at = i.call.at;
        if !models.contains(&i.call.model) {
            models.push(i.call.model.clone())
        }
    }
    (sum.count > 0).then(|| Row {
        id: id.to_owned(),
        source: channel.source(),
        channel,
        at: at / 1000,
        models,
        sum,
    })
}

impl Report {
    pub fn snapshot(&self, q: Query, revision: u64) -> Snapshot {
        let (from, to) = self.range(q.period);
        let mut summary = Sum::default();
        let mut sources = BTreeMap::<String, Sum>::new();
        let mut models = BTreeMap::<String, Sum>::new();
        let mut list = Vec::new();
        for (id, items) in &self.sessions {
            let items = &items[items.partition_point(|i| i.call.at < from)
                ..items.partition_point(|i| i.call.at < to)];
            for i in items {
                summary.add(i);
                sources.entry(i.channel.source().into()).or_default().add(i);
                models.entry(i.call.model.clone()).or_default().add(i);
            }
            if let Some(r) = row(id, items.iter().filter(|i| q.matches(i))) {
                list.push(r)
            }
        }
        list.sort_by(|a, b| {
            match q.sort.unwrap_or(Sort::Recent) {
                Sort::Recent => b.at.cmp(&a.at),
                Sort::Cost => b.sum.cost.cmp(&a.sum.cost),
                Sort::Tokens => b.sum.tokens.cmp(&a.sum.tokens),
            }
            .then_with(|| b.at.cmp(&a.at))
        });
        let count = list.len();
        let (sessions, next) = q.page(list);
        Snapshot {
            revision,
            status: self.status.clone(),
            price_version: &price::TABLE.version,
            summary,
            sources,
            models,
            sessions,
            count,
            next,
        }
    }
    pub fn detail(&self, q: Query, id: &str) -> Option<Detail> {
        let (from, to) = self.range(q.period);
        let items: Vec<_> = self
            .sessions
            .get(id)?
            .iter()
            .filter(|i| (from..to).contains(&i.call.at) && q.matches(i))
            .collect();
        let row = row(id, items.iter().copied())?;
        let (page, next) = q.page(items);
        let calls = page
            .into_iter()
            .map(|i| Line {
                at: i.call.at / 1000,
                model: i.call.model.clone(),
                counts: i.call.counts,
                reasoning: i.call.reasoning,
                basis: i.call.basis.clone(),
                unknown: i.call.unknown,
                quote: i.quote.clone(),
            })
            .collect();
        Some(Detail { row, calls, next })
    }
}
