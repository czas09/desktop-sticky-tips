use crate::db::{self, id, now, Db, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value as V};
pub const KINDS: [(&str, &str); 5] = [
    ("todo", "todos"),
    ("prompt", "prompts"),
    ("command", "commands"),
    ("bookmark", "bookmarks"),
    ("reminder", "reminders"),
];
fn need<'a>(v: &'a V, k: &str) -> Result<&'a str> {
    Ok(v[k]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 262144)
        .ok_or_else(|| format!("字段 {k} 无效"))?)
}
pub fn validate(kind: &str, v: &V) -> Result<()> {
    if kind == "reminders" {
        let r: crate::reminder::Reminder =
            serde_json::from_value(v.clone()).map_err(|_| "提醒字段错误")?;
        need(v, "label")?;
        if r.time.len() != 5
            || chrono::NaiveTime::parse_from_str(&r.time, "%H:%M").is_err()
            || r.days.iter().any(|d| !(1..=7).contains(d))
            || r.month_days.iter().any(|d| !(1..=31).contains(d))
            || match r.repeat.as_str() {
                "once" => chrono::NaiveDate::parse_from_str(&r.date, "%Y-%m-%d").is_err(),
                "monthly" => r.month_days.is_empty() && !r.month_end,
                "daily" => false,
                _ => true,
            }
        {
            return Err("提醒日期或周期无效".into());
        }
        return Ok(());
    }
    need(v, "title")?;
    for key in ["category", "notes", "iconText", "iconColor"] {
        if v.get(key).is_some_and(|x| !x.is_string()) {
            return Err("字符串字段无效".into());
        }
    }
    if !v["pinned"].is_boolean() {
        return Err("置顶字段无效".into());
    }
    match kind {
        "todos" => {
            if !v["completed"].is_boolean()
                || !v["tags"]
                    .as_array()
                    .is_some_and(|a| a.iter().all(V::is_string))
                || !v["color"].is_null()
                    && !matches!(
                        v["color"].as_str(),
                        Some("red" | "amber" | "purple" | "blue" | "green")
                    )
            {
                return Err("待办字段无效".into());
            }
        }
        "bookmarks" => {
            crate::metadata::web_url(need(v, "url")?).map_err(|_| "网址格式错误")?;
        }
        "commands" | "prompts" => {
            need(v, "content")?;
        }
        _ => return Err("模块无效".into()),
    };
    Ok(())
}
fn allowed(policy: &V, module: &str, level: i64) -> Result<&'static str> {
    let (_, kind) = KINDS
        .iter()
        .find(|(name, _)| *name == module)
        .ok_or("DENIED")?;
    if policy[module].as_i64().unwrap_or(0) < level {
        return Err("DENIED".into());
    }
    Ok(kind)
}
fn query(c: &Connection, p: &V, name: &str, a: &V) -> Result<V> {
    let mut items = Vec::new();
    let mut counts = json!({});
    let mut categories = std::collections::BTreeSet::new();
    let mut pending = 0;
    let mut reminders = vec![];
    let module = a["module"].as_str();
    if let Some(m) = module {
        allowed(p, m, 1)?;
    } else if matches!(name, "tips_get" | "tips_list") {
        return Err("需要 module".into());
    }
    let needle = a["query"].as_str().unwrap_or("").to_lowercase();
    let filter = &a["filter"];
    for (m, k) in KINDS {
        if module.is_some_and(|s| s != m) || allowed(p, m, 1).is_err() {
            continue;
        }
        counts[m] = json!(0);
        let mut q=c.prepare("SELECT body,revision FROM records WHERE kind=? ORDER BY json_extract(body,'$.pinned') DESC,json_extract(body,'$.order'),pos")?;
        let mut rows = q.query([k])?;
        while let Some(row) = rows.next()? {
            let mut item: V = serde_json::from_str(&row.get::<_, String>(0)?)?;
            if name == "tips_get" && item["id"] != need(a, "id")? {
                continue;
            }
            if ["completed", "pinned", "category", "enabled"]
                .iter()
                .any(|key| filter.get(key).is_some_and(|x| x != &item[*key]))
            {
                continue;
            }
            if let Some(tag) = filter.get("tag") {
                if !item["tags"].as_array().is_some_and(|t| t.contains(tag)) {
                    continue;
                }
            }
            if !needle.is_empty()
                && ![
                    "title", "content", "category", "label", "url", "notes", "tags",
                ]
                .iter()
                .any(|key| item[*key].to_string().to_lowercase().contains(&needle))
            {
                continue;
            }
            if let Some(s) = item["category"].as_str() {
                categories.insert(s.to_owned());
            }
            counts[m] = json!(counts[m].as_i64().unwrap() + 1);
            item["module"] = json!(m);
            item["revision"] = json!(row.get::<_, i64>(1)?);
            if name == "tips_get" {
                return Ok(item);
            }
            if item["completed"] == false {
                pending += 1
            }
            item.as_object_mut()
                .unwrap()
                .retain(|s, _| !matches!(s.as_str(), "content" | "notes" | "faviconUrl"));
            if item["enabled"] == true {
                reminders.push(item.clone())
            }
            items.push(item)
        }
    }
    Ok(match name {
        "tips_get" => return Err("NOT_FOUND".into()),
        "tips_categories" => json!({"categories":categories}),
        "tips_status" => json!({"version":1,"permissions":p,"counts":counts}),
        "tips_summary" => {
            json!({"counts":counts,"pending":pending,"reminders":reminders.into_iter().take(10).collect::<Vec<_>>()})
        }
        "tips_search" | "tips_list" => {
            json!({"total":items.len(),"items":items.into_iter().skip(a["offset"].as_u64().unwrap_or(0) as usize).take(a["limit"].as_u64().unwrap_or(20).min(100) as usize).collect::<Vec<_>>()})
        }
        _ => return Err("UNKNOWN_TOOL".into()),
    })
}
fn mutate(c: &Connection, p: &V, client: &str, action: &str, a: &V) -> Result<V> {
    let m = need(a, "module")?;
    let k = allowed(p, m, if action == "delete" { 3 } else { 2 })?;
    let n = now();
    let key = if action == "create" {
        id()
    } else {
        need(a, "id")?.to_owned()
    };
    let (mut body, rev, pos) = if action == "create" {
        let pos: i64 = c.query_row(
            "SELECT coalesce(max(pos),-1)+1 FROM records WHERE kind=?",
            [k],
            |r| r.get(0),
        )?;
        let mut base = match k {
            "todos" => {
                json!({"completed":false,"tags":[],"pinned":false,"color":null,"createdAt":n})
            }
            "bookmarks" => json!({"pinned":false,"category":"","skipMetadata":true}),
            "reminders" => {
                json!({"repeat":"daily","enabled":true,"days":[],"monthDays":[],"monthEnd":false,"date":"","lastFiredAt":0})
            }
            _ => json!({"pinned":false,"category":"","useCount":0}),
        };
        base["order"] = json!(pos);
        base["id"] = json!(key);
        (base, 0, pos)
    } else {
        let (text, rev, pos): (String, i64, i64) = c
            .query_row(
                "SELECT body,revision,pos FROM records WHERE kind=? AND id=?",
                params![k, key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or("NOT_FOUND")?;
        if a["expectedRevision"] != rev {
            return Err(format!("CONFLICT 当前版本 {rev}").into());
        }
        (serde_json::from_str(&text)?, rev, pos)
    };
    if action == "delete" {
        c.execute(
            "INSERT INTO trash VALUES(?,?,?,?,?,?)",
            params![k, key, pos, rev, body.to_string(), n],
        )?;
        c.execute("DELETE FROM records WHERE kind=? AND id=?", params![k, key])?;
    } else {
        let patch = match action {
            "create" => &a["data"],
            "update" => &a["patch"],
            _ => return Err("操作无效".into()),
        };
        let fields = match k {
            "todos" => "title completed color tags pinned",
            "bookmarks" => "title url category notes iconText iconColor pinned",
            "reminders" => "label time days monthDays monthEnd repeat date enabled",
            _ => "title content category pinned",
        };
        for (field, value) in patch.as_object().ok_or("缺少 data 或 patch")? {
            if !fields.split_whitespace().any(|f| f == field) {
                return Err("不允许写入该字段".into());
            }
            body[field] = value.clone()
        }
        if k == "bookmarks" && patch.get("url").is_some() {
            body["skipMetadata"] = json!(true);
            body.as_object_mut().unwrap().remove("faviconUrl");
        }
        body["updatedAt"] = json!(n);
        validate(k, &body)?;
        c.execute("INSERT INTO records VALUES(?,?,?,?,?) ON CONFLICT(kind,id) DO UPDATE SET body=excluded.body,revision=excluded.revision",params![k,key,pos,rev+1,body.to_string()])?;
    }
    c.execute(
        "INSERT INTO change_log VALUES((SELECT seq FROM store_meta),?,?,?,?,?,?)",
        params![client, k, key, action, n, rev + 1],
    )?;
    Ok(json!({"module":m,"id":key,"revision":rev+1,"action":action}))
}
pub fn call(db: &Db, client: &str, p: &V, name: &str, mut a: V) -> Result<V> {
    let action = match name {
        "tips_create" => "create",
        "tips_update" => "update",
        "tips_delete" => "delete",
        "tips_batch" => "batch",
        "tips_todo_complete" => {
            a["module"] = json!("todo");
            a["patch"] = json!({"completed":a.get("completed").cloned().unwrap_or(json!(true))});
            "update"
        }
        "tips_reminder_set" => {
            a["module"] = json!("reminder");
            if a.get("id").is_some() {
                "update"
            } else {
                "create"
            }
        }
        _ => return query(&db.sql, p, name, &a),
    };
    let request = need(&a, "requestId")?.to_owned();
    let digest = db::hash(&serde_json::to_vec(&(name, &a, p, &db.uid))?);
    let t = db.sql.unchecked_transaction()?;
    if let Some((prev, result)) = t
        .query_row(
            "SELECT digest,result FROM request_results WHERE client=? AND key=?",
            params![client, request],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?
    {
        if prev != digest {
            return Err("REQUEST_ID_REUSED".into());
        }
        return Ok(serde_json::from_str(&result)?);
    }
    t.execute("UPDATE store_meta SET seq=seq+1", [])?;
    let result = if action == "batch" {
        let ops = a["operations"]
            .as_array()
            .filter(|ops| (1..=50).contains(&ops.len()))
            .ok_or("需要 1 至 50 个操作")?;
        let mut results = vec![];
        for op in ops {
            results.push(mutate(&t, p, client, need(op, "action")?, op)?)
        }
        json!({"results":results})
    } else {
        mutate(&t, p, client, action, &a)?
    };
    t.execute(
        "INSERT INTO request_results VALUES(?,?,?,?)",
        params![client, request, digest, result.to_string()],
    )?;
    t.commit()?;
    Ok(result)
}
