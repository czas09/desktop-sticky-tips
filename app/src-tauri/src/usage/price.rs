use super::*;
use std::sync::LazyLock;

// 单价用毫美元 / 百万 Token，乘数量后正好是纳美元。只在展示时舍入。
type Rates = [Option<u64>; 4];
#[derive(Deserialize)]
struct Tier {
    above: u64,
    rates: Rates,
}
#[derive(Deserialize)]
struct Model {
    rates: Rates,
    #[serde(default)]
    tiers: Vec<Tier>,
}
#[derive(Deserialize)]
pub struct Catalog {
    pub version: String,
    models: HashMap<String, Model>,
    aliases: HashMap<String, String>,
}
pub static TABLE: LazyLock<Catalog> =
    LazyLock::new(|| serde_json::from_str(include_str!("prices.json")).expect("内置价表无效"));

#[derive(Default, Serialize, Clone)]
pub struct Quote {
    pub priced_as: Option<&'static str>,
    pub above: u64,
    pub prices: Rates,
    pub parts: Rates,
    pub cost: Option<u64>,
}

pub fn quote(model: &str, counts: Counts, known: bool) -> Quote {
    let Some((id, m)) = TABLE
        .models
        .get_key_value(model)
        .or_else(|| TABLE.models.get_key_value(TABLE.aliases.get(model)?))
    else {
        return Quote::default();
    };
    let prompt = counts[..3].iter().sum::<u64>();
    let tier = m
        .tiers
        .iter()
        .filter(|t| prompt > t.above)
        .max_by_key(|t| t.above);
    let rates = tier.map_or(m.rates, |t| t.rates);
    let parts = std::array::from_fn(|i| {
        if !known && i < 3 {
            None
        } else if counts[i] == 0 {
            Some(0)
        } else {
            rates[i]?.checked_mul(counts[i])
        }
    });
    Quote {
        priced_as: Some(id),
        above: tier.map_or(0, |t| t.above),
        prices: rates,
        cost: parts.iter().try_fold(0u64, |s, p| s.checked_add((*p)?)),
        parts,
    }
}

#[test]
fn published_examples() {
    let astra = "gpt-6.3-astra";
    let mut sum = 0;
    for (model, c, n) in [
        (astra, [20000, 80000, 0, 5000], 392000000),
        (astra, [50000, 250000, 0, 2000], 1120000000),
        ("gemini-4-neon", [20000, 80000, 0, 5000], 147000000),
        (
            "gemini-4-hydrogen-tiered-high",
            [30000, 40000, 0, 2000],
            63000000,
        ),
    ] {
        assert_eq!(quote(model, c, true).cost, Some(n));
        sum += n;
    }
    assert_eq!(sum, 1722000000);
    assert_eq!(quote(astra, [2000, 260000, 10000, 1], true).above, 0);
    assert_eq!(
        quote(astra, [2001, 260000, 10000, 1], true).parts[2],
        Some(200000000)
    );
    assert_eq!(quote(astra, [0; 4], true).cost, Some(0));
    assert_eq!(quote(astra, [1; 4], false).cost, None);
    assert_eq!(quote("gpt-6.3-astra-test", [1; 4], true).cost, None);
    assert_eq!(quote("gemini-4-neon", [1; 4], true).cost, None);
}

#[test]
fn deepseek_flash_peak_and_legacy_names() {
    for name in [
        "deepseek-flash",
        "deepseek-v4-flash",
        "deepseek-v4-flash-vision-exp",
    ] {
        let q = quote(name, [1000000, 1000000, 0, 1000000], true);
        assert_eq!(q.priced_as, Some("deepseek-flash"));
        assert_eq!(q.cost, Some(1_506_000_000));
    }
    assert_eq!(quote("deepseek-flash", [1, 0, 1, 0], true).cost, None);
    assert_eq!(quote("deepseek-flash", [1, 0, 0, 0], false).cost, None);
    assert_eq!(quote("deepseek-other", [1, 0, 0, 0], true).cost, None);
}
