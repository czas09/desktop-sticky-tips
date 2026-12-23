//! 只对照结果保留策略。以合成路径作为输入，不读取文件系统。
use std::{cmp::Reverse, collections::BinaryHeap, hint::black_box, io};

fn sample(label: &str, kept: usize) {
    println!("{label} {kept}");
    io::stdin().read_line(&mut String::new()).unwrap();
}

fn main() {
    const COUNT: usize = 1_000_000;
    let limit = match std::env::args().nth(1).as_deref() {
        Some("all") => COUNT,
        Some("top") => 100,
        _ => panic!("请选择 all 或 top"),
    };
    sample("before", 0);
    let mut entries = BinaryHeap::with_capacity(limit);
    for i in 0..COUNT {
        let path = format!(r"D:\sample\{i:082}.bin").into_boxed_str();
        assert_eq!(path.len(), 96);
        let entry = Reverse((((i as u64) * 7919) % 1_000_003, path));
        if entries.len() < limit {
            entries.push(entry);
        } else if entry < *entries.peek().unwrap() {
            *entries.peek_mut().unwrap() = entry;
        }
    }
    sample("after", entries.len());
    black_box(entries);
}
