use std::collections::BTreeMap;

pub type Counts = BTreeMap<(&'static str, &'static str), (usize, usize)>;

pub fn verify(study: &str, mut counts: Counts) -> bool {
    if counts.is_empty() {
        eprintln!("{study} 缺少实测分组");
        return false;
    }
    for line in include_str!("../../verification.csv").lines() {
        let Some((name, row)) = line.split_once(',') else {
            return false;
        };
        if name != study {
            continue;
        }
        let [position, group, cases, _, differences] = row.split(',').collect::<Vec<_>>()[..]
        else {
            eprintln!("verification.csv 行格式有误 {line}");
            return false;
        };
        let Some((total, failed)) = counts.remove(&(position, group)) else {
            eprintln!("分组缺失或重复 {line}");
            return false;
        };
        if total == 0
            || failed != 0
            || cases.parse() != Ok(total)
            || differences.parse() != Ok(failed)
        {
            eprintln!("实测 {total} 例，差异 {failed} 例，记录为 {line}");
            return false;
        }
    }
    if !counts.is_empty() {
        eprintln!("verification.csv 未收录 {counts:?}");
        return false;
    }
    true
}
