use super::*;
use prost::{
    encoding::{decode_key, decode_varint, WireType},
    Message,
};
use rusqlite::{blob::Blob, Connection, OpenFlags, Transaction};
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

// 生成器的模型字段可能在数 MiB 的历史之后。大记录只读字段头和需要的
// 字段，不把无关内容复制进内存。仍由 prost 解码模型和 CLI 步骤映射。
fn large_generator(blob: &Blob<'_>, cli: bool) -> Result<Generator> {
    let mut info = Info::default();
    let mut remaining: usize = 4 * 1024 * 1024;
    let mut fields = 100_000usize;
    let mut pos = 0;
    let end = blob.len();
    let mut info_end = 0;
    while pos < end {
        fields = fields.checked_sub(1).ok_or("生成器字段过多")?;
        let nested = pos < info_end;
        let limit = if nested { info_end } else { end };
        // protobuf 键和长度各至多 10 字节，不越过当前子消息。
        let mut buf = [0u8; 20];
        let n = (limit - pos).min(buf.len());
        blob.read_at_exact(&mut buf[..n], pos)?;
        let mut head = &buf[..n];
        let (tag, wire) = decode_key(&mut head)?;
        let size = match wire {
            WireType::Varint => {
                decode_varint(&mut head)?;
                0
            }
            WireType::ThirtyTwoBit => 4,
            WireType::SixtyFourBit => 8,
            WireType::LengthDelimited => usize::try_from(decode_varint(&mut head)?)?,
            _ => return Err("不支持的生成器字段类型".into()),
        };
        let start = pos + n - head.len();
        let next = start
            .checked_add(size)
            .filter(|&v| v <= limit)
            .ok_or("生成器字段不完整")?;
        if !nested && tag == 1 {
            if wire != WireType::LengthDelimited {
                return Err("生成器格式错误".into());
            }
            info_end = next;
            pos = start;
            continue;
        }
        if nested && (matches!(tag, 19 | 21 | 22) || (cli && tag == 20)) {
            let len = next - pos;
            remaining = remaining.checked_sub(len).ok_or("生成器元数据超过限制")?;
            let mut field = vec![0; len];
            blob.read_at_exact(&mut field, pos)?;
            info.merge(field.as_slice())?;
        }
        pos = next;
    }
    Ok(Generator { info: Some(info) })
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
        let mut register = |idx, g: Generator| {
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
        };
        // 普通行沿用整条解码。大行只查 rowid，在同一只读事务中分段读取。
        let sql = "SELECT idx, data FROM gen_metadata WHERE length(data) <= 4194304";
        batch.invalid += rows(&tx, sql, &mut register)?;
        let mut stmt =
            tx.prepare("SELECT idx,rowid FROM gen_metadata WHERE length(data) > 4194304")?;
        let mut large = stmt.query([])?;
        while let Some(row) = large.next()? {
            let blob = tx.blob_open("main", "gen_metadata", "data", row.get(1)?, true)?;
            match large_generator(&blob, batch.channel == Channel::Cli) {
                Ok(g) => register(row.get(0)?, g),
                Err(e) if e.is::<rusqlite::Error>() => return Err(e),
                Err(_) => batch.invalid += 1,
            }
        }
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
