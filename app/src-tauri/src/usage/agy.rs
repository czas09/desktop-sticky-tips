use super::*;
use std::path::Path;

#[derive(Deserialize)]
struct Step {
    source: String,
    step_index: Option<u64>,
    created_at: Option<String>,
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_read_tokens: Option<u64>,
}
pub fn read(path: &Path, db: &Path, keys: &Keys, batch: &mut Batch) -> Result<()> {
    let models = if db.try_exists()? {
        antigravity::read(db, keys, batch)?
    } else {
        HashMap::new()
    };
    let mut steps = std::collections::BTreeMap::new();
    let mut old = false;
    lines(path, |line, tail| {
        let s: Step = match serde_json::from_slice(line) {
            Ok(s) => s,
            Err(e) if tail => return Err(e.into()),
            Err(_) => {
                batch.invalid += 1;
                return Ok(());
            }
        };
        if s.source != "MODEL" {
            return Ok(());
        }
        let (Some(input), Some(output)) = (s.input_tokens, s.output_tokens) else {
            old = true;
            return Ok(());
        };
        let (Some(idx), Some(at)) = (s.step_index, s.created_at.as_deref().and_then(timestamp))
        else {
            batch.invalid += 1;
            return Ok(());
        };
        let counts = [input, s.cache_read_tokens.unwrap_or_default(), 0, output];
        if counts != [0; 4] && counts.iter().all(|v| *v <= MAX) {
            steps.insert(
                idx,
                Call {
                    key: keys.id(&batch.session, &idx.to_string()),
                    at,
                    counts,
                    unknown: s.cache_read_tokens.is_none(),
                    model: models.get(&(idx as i64)).cloned().unwrap_or_default(),
                    basis: "CLI 步骤".into(),
                    ..Default::default()
                },
            );
        }
        Ok(())
    })?;
    batch.unsupported = old && steps.is_empty();
    batch.calls = steps.into_values().collect();
    Ok(())
}
