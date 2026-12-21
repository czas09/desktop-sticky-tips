use super::*;
use prost::Message;
use rusqlite::{Connection, OpenFlags, Transaction};
use std::{path::Path, time::Duration};

#[derive(Clone, Message)]
struct Generator {
    #[prost(message, optional, tag = "1")]
    info: Option<Info>,
}
#[derive(Clone, Message)]
struct Info {
    #[prost(string, tag = "19")]
    name: String,
    #[prost(map = "string,string", tag = "20")]
    attributes: HashMap<String, String>,
    #[prost(string, tag = "21")]
    fallback: String,
    #[prost(string, tag = "22")]
    last: String,
}
#[derive(Clone, Message)]
struct Step {
    #[prost(message, optional, tag = "1")]
    start: Option<Time>,
    #[prost(message, optional, tag = "9")]
    usage: Option<Tokens>,
    #[prost(message, optional, tag = "20")]
    place: Option<Place>,
}
#[derive(Clone, Message)]
struct Place {
    #[prost(int64, tag = "3")]
    generator: i64,
}
#[derive(Clone, Message)]
struct Time {
    #[prost(int64, tag = "1")]
    seconds: i64,
    #[prost(uint32, tag = "2")]
    nanos: u32,
}
#[derive(Clone, Message)]
struct Tokens {
    #[prost(uint64, tag = "2")]
    input: u64,
    #[prost(uint64, tag = "3")]
    output: u64,
    #[prost(uint64, tag = "4")]
    write: u64,
    #[prost(uint64, tag = "5")]
    read: u64,
    #[prost(bytes, tag = "11")]
    response: Vec<u8>,
}

fn rows<T: Message + Default>(
    tx: &Transaction,
    sql: &str,
    mut apply: impl FnMut(i64, T),
) -> Result<usize> {
    let mut stmt = tx.prepare(sql)?;
    let mut rows = stmt.query([])?;
    let mut invalid = 0;
    while let Some(row) = rows.next()? {
        let data = row
            .get_ref(1)?
            .as_blob()
            .ok()
            .and_then(|b| T::decode(b).ok());
        if let (Ok(idx), Some(data)) = (row.get::<_, i64>(0), data) {
            apply(idx, data)
        } else {
            invalid += 1
        }
    }
    Ok(invalid)
}
pub fn read(path: &Path, keys: &Keys, batch: &mut Batch) -> Result<HashMap<i64, String>> {
    let mut db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.busy_timeout(Duration::from_millis(250))?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF;")?;
    let tx = db.transaction()?;
    let mut gens = HashMap::new();
    let mut models = HashMap::new();
    let exists = |table: &str| {
        tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
            [table],
            |r| r.get::<_, bool>(0),
        )
    };
    if exists("gen_metadata")? {
        let sql="SELECT idx, CASE WHEN length(data)<=4194304 THEN data END FROM gen_metadata WHERE data IS NOT NULL";
        batch.invalid += rows(&tx, sql, |idx, g: Generator| {
            let Some(i) = g.info else { return };
            let Some(m) = [i.name, i.fallback, i.last]
                .iter()
                .map(|s| model(s))
                .find(|m| !m.is_empty())
            else {
                return;
            };
            if let Some(step) = i
                .attributes
                .get("last_step_index")
                .and_then(|s| s.trim().parse::<i64>().ok())
                .filter(|v| *v >= 0)
                .and_then(|v| v.checked_add(1))
            {
                models.insert(step, m.clone());
            }
            gens.insert(idx, m);
        })?;
    }
    if !exists("steps")? {
        if batch.channel == Channel::Cli {
            return Ok(models);
        }
        return Err("缺少步骤".into());
    }
    let mut by_response = HashMap::new();
    let mut bad = 0;
    let sql="SELECT idx, CASE WHEN length(metadata)<=4194304 THEN metadata END FROM steps WHERE metadata IS NOT NULL ORDER BY idx";
    batch.invalid += rows(&tx, sql, |idx, s: Step| {
        let m = gens.get(&s.place.map_or(0, |p| p.generator));
        if batch.channel == Channel::Cli {
            if let Some(m) = m {
                models.insert(idx, m.clone());
            }
            return;
        }
        let Some(t) = s.usage else { return };
        let counts = [t.input, t.read, t.write, t.output];
        if counts == [0; 4] {
            return;
        }
        let Some(at) = s
            .start
            .filter(|d| d.seconds > 0 && d.nanos < 1_000_000_000)
            .and_then(|d| chrono::DateTime::from_timestamp(d.seconds, d.nanos))
        else {
            bad += 1;
            return;
        };
        if counts.iter().any(|v| *v > MAX) {
            bad += 1;
            return;
        }
        let key = if t.response.is_empty() {
            keys.id(&batch.session, &idx.to_string())
        } else {
            keys.bytes(&format!("{:?}", batch.channel), &t.response)
        };
        let c = Call {
            key: key.clone(),
            at: at.timestamp_micros(),
            model: m.cloned().unwrap_or_default(),
            counts,
            basis: "步骤".into(),
            ..Default::default()
        };
        let pos = *by_response.entry(key).or_insert(batch.calls.len());
        if pos == batch.calls.len() {
            batch.calls.push(c)
        } else {
            batch.calls[pos] = c
        }
    })?;
    batch.invalid += bad;
    tx.commit()?;
    Ok(models)
}
