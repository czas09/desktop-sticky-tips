use super::*;
use rusqlite::{params, Connection};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Instant, UNIX_EPOCH},
};

pub struct Roots {
    pub codex: PathBuf,
    pub gemini: PathBuf,
}
impl Roots {
    pub fn local() -> Result<Self> {
        let home = std::env::home_dir().ok_or("无用户目录")?;
        Ok(Self {
            codex: std::env::var_os("CODEX_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home.join(".codex")),
            gemini: home.join(".gemini"),
        })
    }
}
struct File {
    id: String,
    root: usize,
    path: PathBuf,
    compressed: Option<PathBuf>,
    db: Option<PathBuf>,
    channel: Channel,
    session: String,
    modified: u128,
    stamp: String,
}

fn identity(path: &Path) -> Result<(String, u128)> {
    let meta = match path.metadata() {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(("-".into(), 0)),
        Err(e) => return Err(e.into()),
    };
    let modified = meta.modified()?.duration_since(UNIX_EPOCH)?.as_nanos();
    let mut identity = format!("{}:{modified}:{:?}", meta.len(), meta.created().ok());
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::*;
        let f = fs::File::options().read(true).open(path)?;
        let mut id = BY_HANDLE_FILE_INFORMATION::default();
        let mut basic = FILE_BASIC_INFO::default();
        // SAFETY: 文件句柄在两次调用期间有效，输出缓存与指定的信息类型匹配。
        unsafe {
            if GetFileInformationByHandle(f.as_raw_handle(), &mut id) != 0 {
                identity.push_str(&format!(
                    ":{}:{}:{}",
                    id.dwVolumeSerialNumber, id.nFileIndexHigh, id.nFileIndexLow
                ))
            }
            if GetFileInformationByHandleEx(
                f.as_raw_handle(),
                FileBasicInfo,
                (&mut basic as *mut FILE_BASIC_INFO).cast(),
                std::mem::size_of_val(&basic) as u32,
            ) != 0
            {
                identity.push_str(&format!(":{}", basic.ChangeTime))
            }
        }
    }
    Ok((identity, modified))
}
fn wal_identity(path: &Path) -> Result<String> {
    match path.metadata() {
        Ok(meta) if meta.len() == 0 => Ok("-".into()),
        Ok(_) => Ok(identity(path)?.0),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("-".into()),
        Err(e) => Err(e.into()),
    }
}
impl File {
    fn fingerprint(&self) -> Result<(String, u128)> {
        let (mut s, t) = identity(&self.path)?;
        if t == 0 {
            return Err("源文件已移走".into());
        }
        if let Some(c) = &self.compressed {
            s.push_str(&identity(c)?.0)
        }
        if let Some(db) = &self.db {
            let mut wal = db.as_os_str().to_owned();
            wal.push("-wal");
            let w = wal_identity(Path::new(&wal))?;
            s.push_str(&identity(db)?.0);
            s.push_str(&w);
        }
        let version = match self.channel {
            Channel::Codex => "cx2",
            Channel::Cli => "cli2",
            _ => "ag2",
        };
        Ok((format!("{version}:{s}"), t))
    }
    // 枚举和读取之间，活跃的 rollout 可能又写入了一批事件。只发布同一
    // 指纹下完整读完的记录，重试时重新解析，不把上一次的候选混入新快照。
    fn read(&mut self, keys: &Keys) -> Result<Batch> {
        let mut delays = [25, 75].into_iter();
        loop {
            let result = self.parse(keys);
            let (stamp, _) = self.fingerprint()?;
            let changed = stamp != self.stamp;
            let partial = result.as_ref().is_err_and(|e| {
                e.downcast_ref::<serde_json::Error>()
                    .is_some_and(|e| e.is_eof())
            });
            if !changed && !partial {
                return result;
            }
            let Some(delay) = delays.next() else {
                return if changed {
                    Err("读取过程中发生变更".into())
                } else {
                    result
                };
            };
            std::thread::sleep(std::time::Duration::from_millis(delay));
            (self.stamp, self.modified) = self.fingerprint()?;
        }
    }

    fn parse(&self, keys: &Keys) -> Result<Batch> {
        let mut batch = Batch {
            session: self.session.clone(),
            channel: self.channel,
            ..Default::default()
        };
        match self.channel {
            Channel::Codex => {
                let result = codex::read(&self.path, keys, &mut batch);
                if result.is_err() || (batch.calls.is_empty() && self.compressed.is_some()) {
                    if let Some(alt) = &self.compressed {
                        batch = Batch {
                            session: self.session.clone(),
                            ..Default::default()
                        };
                        codex::read(alt, keys, &mut batch)?;
                    } else {
                        result?
                    }
                }
            }
            Channel::Cli => agy::read(&self.path, self.db.as_ref().unwrap(), keys, &mut batch)?,
            _ => {
                antigravity::read(&self.path, keys, &mut batch)?;
            }
        }
        if batch.invalid > 0 && batch.calls.is_empty() {
            return Err("没有可用的记录".into());
        }
        Ok(batch)
    }
}

fn discover(root: usize, path: &Path, keys: &Keys, files: &mut Vec<File>) -> Result<()> {
    let channel = [
        Channel::Codex,
        Channel::Codex,
        Channel::Desktop,
        Channel::Insiders,
        Channel::Cli,
    ][root];
    let mut dirs = vec![path.to_owned()];
    let mut complete = true;
    while let Some(dir) = dirs.pop() {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let ty = e.file_type()?;
            let mut p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let mut db = None;
            let mut compressed = None;
            let session = match channel {
                Channel::Codex => {
                    if ty.is_dir() {
                        dirs.push(p);
                        continue;
                    }
                    if !ty.is_file() || !name.starts_with("rollout-") {
                        continue;
                    }
                    if name.ends_with(".jsonl.zst") {
                        if p.with_extension("").try_exists()? {
                            continue;
                        }
                    } else if name.ends_with(".jsonl") {
                        let alt = p.with_extension("jsonl.zst");
                        if alt.try_exists()? {
                            compressed = Some(alt)
                        }
                    } else {
                        continue;
                    }
                    keys.id("cx", name.trim_end_matches(".zst"))
                }
                Channel::Cli => {
                    if !ty.is_dir() {
                        continue;
                    }
                    p = p.join(".system_generated/logs/transcript_full.jsonl");
                    if !p.try_exists()? {
                        continue;
                    }
                    db = Some(
                        path.parent()
                            .unwrap()
                            .join("conversations")
                            .join(format!("{name}.db")),
                    );
                    keys.id("cli", &name)
                }
                _ => {
                    if !ty.is_file() || !name.ends_with(".db") {
                        continue;
                    }
                    db = Some(p.clone());
                    keys.id(&format!("{channel:?}"), &name)
                }
            };
            let mut file = File {
                id: keys.id("file", p.to_string_lossy().trim_end_matches(".zst")),
                root,
                path: p,
                db,
                channel,
                session,
                compressed,
                modified: 0,
                stamp: String::new(),
            };
            match file.fingerprint() {
                Ok((s, t)) => {
                    file.stamp = s;
                    file.modified = t;
                    files.push(file)
                }
                Err(_) => complete = false,
            }
        }
    }
    if !complete {
        return Err("部分文件暂不可读".into());
    }
    Ok(())
}

pub struct Entry {
    root: usize,
    stamp: String,
    modified: u128,
    rank: usize,
    pub data: Batch,
}
pub struct Index {
    db: Connection,
    keys: Keys,
    files: HashMap<String, Entry>,
    pub status: Status,
}
impl Index {
    pub fn open(path: &Path) -> Result<Self> {
        fs::create_dir_all(path.parent().unwrap())?;
        let db = Connection::open(path)?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
            CREATE TABLE IF NOT EXISTS settings(k TEXT PRIMARY KEY, v BLOB);
            INSERT OR IGNORE INTO settings VALUES ('key',randomblob(32));
            CREATE TABLE IF NOT EXISTS files(id TEXT PRIMARY KEY,root INTEGER,stamp TEXT,modified TEXT,rank INTEGER,candidates BLOB);")?;
        let keys = Keys(db.query_row("SELECT v FROM settings WHERE k='key'", [], |r| r.get(0))?);
        let mut files = HashMap::new();
        {
            let mut stmt =
                db.prepare("SELECT id,root,stamp,modified,rank,candidates FROM files")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                // 解析字段升级时，仅丢弃旧版无法解码的候选，其他来源仍可直接使用。
                let Ok(data) = serde_json::from_slice(row.get_ref(5)?.as_blob()?) else {
                    continue;
                };
                files.insert(
                    row.get(0)?,
                    Entry {
                        root: row.get(1)?,
                        stamp: row.get(2)?,
                        modified: row.get::<_, String>(3)?.parse()?,
                        rank: row.get(4)?,
                        data,
                    },
                );
            }
        }
        let status = db
            .query_row("SELECT v FROM settings WHERE k='status'", [], |r| {
                r.get::<_, Vec<u8>>(0)
            })
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        Ok(Self {
            db,
            keys,
            files,
            status,
        })
    }
    pub fn has_data(&self) -> bool {
        self.status.as_of > 0 || !self.files.is_empty()
    }
    pub fn report(&self) -> Report {
        let mut entries: Vec<_> = self.files.values().collect();
        entries.sort_by_key(|e| (e.modified, e.rank, &e.data.session));
        Report::build(entries.into_iter().map(|e| &e.data), self.status.clone())
    }
    // 解析源文件时不持有数据库写锁。提交成功后才替换内存里的上次有效结果。
    fn store_entries(&mut self, pending: &mut Vec<(String, Entry)>) -> Result<()> {
        if pending.is_empty() {
            return Ok(());
        }
        let tx = self.db.transaction()?;
        {
            let mut insert =
                tx.prepare("INSERT OR REPLACE INTO files VALUES (?1,?2,?3,?4,?5,?6)")?;
            for (id, entry) in pending.iter() {
                insert.execute(params![
                    id,
                    entry.root,
                    entry.stamp,
                    entry.modified.to_string(),
                    entry.rank,
                    serde_json::to_vec(&entry.data)?
                ])?;
            }
        }
        tx.commit()?;
        self.files.extend(pending.drain(..));
        Ok(())
    }
    pub fn scan(
        &mut self,
        roots: &Roots,
        rebuild: bool,
        active: impl Fn() -> bool,
        mut emit: impl FnMut(&Self, bool),
    ) -> Result<()> {
        let mut files = Vec::new();
        let mut valid = [false; 5];
        self.status = Status::default();
        let paths = [
            roots.codex.join("sessions"),
            roots.codex.join("archived_sessions"),
            roots.gemini.join("antigravity/conversations"),
            roots.gemini.join("antigravity-insiders/conversations"),
            roots.gemini.join("antigravity-cli/brain"),
        ];
        for (i, p) in paths.iter().enumerate() {
            if !active() {
                return Ok(());
            }
            if matches!(p.try_exists(), Ok(false)) && !self.files.values().any(|e| e.root == i) {
                continue;
            }
            valid[i] = discover(i, p, &self.keys, &mut files).is_ok();
            if !valid[i] {
                self.status.failed[i] += 1
            } else {
                self.status.found[i] = true
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let live: HashSet<_> = files.iter().map(|f| &f.id).collect();
        let remove: Vec<_> = self
            .files
            .iter()
            .filter(|(id, e)| valid[e.root] && !live.contains(id))
            .map(|(id, _)| id.clone())
            .collect();
        // 同一修改时间下，按路径顺序稳定选择归属，不把明文路径存进索引。
        for (rank, file) in files.iter().enumerate() {
            if let Some(entry) = self.files.get_mut(&file.id) {
                if entry.rank != rank
                    && matches!(file.channel, Channel::Desktop | Channel::Insiders)
                {
                    self.db.execute(
                        "UPDATE files SET rank=?1 WHERE id=?2",
                        params![rank, file.id],
                    )?;
                    entry.rank = rank;
                }
            }
        }
        let mut queue: Vec<_> = files
            .into_iter()
            .enumerate()
            .filter(|(_, f)| rebuild || self.files.get(&f.id).is_none_or(|e| e.stamp != f.stamp))
            .collect();
        queue.sort_by_key(|(_, f)| std::cmp::Reverse(f.modified));
        self.status.total = queue.len();
        emit(self, false);
        let mut last = Instant::now();
        let mut pending = Vec::new();
        for (rank, mut f) in queue {
            if !active() {
                self.store_entries(&mut pending)?;
                return Ok(());
            }
            match f.read(&self.keys) {
                Ok(data) => {
                    pending.push((
                        f.id,
                        Entry {
                            root: f.root,
                            modified: f.modified,
                            rank,
                            stamp: f.stamp,
                            data,
                        },
                    ));
                }
                Err(_) => self.status.failed[f.root] += 1,
            }
            self.status.done += 1;
            let notify = self.status.done == 1 || last.elapsed().as_millis() > 450;
            if pending.len() >= 32 || notify {
                self.store_entries(&mut pending)?;
            }
            if notify {
                emit(self, true);
                last = Instant::now()
            }
        }
        self.store_entries(&mut pending)?;
        let tx = self.db.transaction()?;
        for id in remove {
            let root = self.files[&id].root;
            if self.status.failed[root] > 0 {
                continue;
            }
            tx.execute("DELETE FROM files WHERE id=?1", [&id])?;
            self.files.remove(&id);
        }
        self.status.as_of = chrono::Utc::now().timestamp_millis();
        tx.execute(
            "INSERT OR REPLACE INTO settings VALUES ('status',?1)",
            [serde_json::to_vec(&self.status)?],
        )?;
        tx.commit()?;
        emit(self, true);
        Ok(())
    }
}

#[test]
fn failed_batch_keeps_memory_and_disk_in_sync() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("index.sqlite3");
    let mut index = Index::open(&path)?;
    let entry = |id: &str| {
        (
            id.to_owned(),
            Entry {
                root: 0,
                stamp: "test".into(),
                modified: 1,
                rank: 0,
                data: Batch::default(),
            },
        )
    };
    let mut pending = vec![entry("first"), entry("second")];
    index.db.execute_batch(
        "CREATE TEMP TRIGGER fail_batch BEFORE INSERT ON files
        WHEN NEW.id='second' BEGIN SELECT RAISE(ABORT,'write failed'); END;",
    )?;
    assert!(index.store_entries(&mut pending).is_err());
    assert!(index.files.is_empty());
    assert!(Index::open(&path)?.files.is_empty());
    index.db.execute_batch("DROP TRIGGER fail_batch")?;
    index.store_entries(&mut pending)?;
    assert_eq!(index.files.len(), 2);
    assert_eq!(Index::open(&path)?.files.len(), 2);
    Ok(())
}
