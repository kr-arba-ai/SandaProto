//! 한 줄로 적은 흐름을 문서로 바꾼다: `손님 -> 계산대 -> 주방, 음료대 / 창고 -> 주방`
//!
//! 화살표는 다음 단계, 쉼표는 동시에, 빗금은 함께 도는 다른 절차다.

use crate::model::*;

const ARROWS: [&str; 7] = ["-->", "->", "=>", "→", "⇒", "➜", ">"];

/// 적은 글이 어떤 흐름인지 읽는다. 화살표가 없으면 제목만 있는 빈 문서가 된다.
pub fn quick(text: &str) -> Document {
    let mut d = Document::default();
    let mut flat = text.replace(['\n', '\r'], " ");
    for a in ARROWS {
        flat = flat.replace(a, "\u{1}");
    }
    if !flat.contains('\u{1}') {
        d.title = text.split_whitespace().collect::<Vec<_>>().join(" ");
        return d;
    }
    for flow in flat.split('/') {
        let stops: Vec<Vec<&str>> = flow
            .split('\u{1}')
            .map(|s| s.split(',').map(str::trim).filter(|s| !s.is_empty()).collect())
            .filter(|s: &Vec<&str>| !s.is_empty())
            .collect();
        let ids: Vec<Vec<String>> = stops
            .iter()
            .map(|s| {
                let mut ids: Vec<String> = vec![];
                for name in s {
                    let known = d.nodes.iter().find(|n| n.label == *name).map(|n| n.id.clone());
                    let id = known.unwrap_or_else(|| d.add_node(name, Kind::default(), None));
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                ids
            })
            .collect();
        let (Some(first), Some(last)) = (stops.first(), stops.last()) else { continue };
        if stops.len() < 2 {
            continue;
        }
        let name = d.unique_proc_name(&format!("{}에서 {}까지", first[0], last[last.len() - 1]), None);
        if d.title.is_empty() {
            d.title = name.clone();
        }
        let proc = d.add_proc(&name);
        // 쉼표로 묶은 것끼리 서로에게 가는 일은 없게 한다.
        let steps = ids.windows(2).map(|w| Step::new(Act::Move { from: w[0].clone(), to: w[1].clone() })).collect();
        if let Some(p) = d.proc_mut(proc) {
            p.steps = steps;
        }
    }
    d.ensure_edges();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_branch_and_second_flow() {
        let d = quick("손님 -> 계산대 → 주방, 음료대 > 손님 / 창고 => 주방");
        assert_eq!(d.nodes.iter().map(|n| n.label.as_str()).collect::<Vec<_>>(), ["손님", "계산대", "주방", "음료대", "창고"]);
        assert_eq!(d.procs.iter().map(|p| p.steps.len()).collect::<Vec<_>>(), [3, 1]);
        assert_eq!(d.procs[0].steps[2].legs().len(), 2);
        assert_eq!(d.title, "손님에서 손님까지");
        let (back, diags) = crate::script::parse(&crate::script::write(&d));
        assert!(diags.is_empty(), "{diags:?}");
        assert_eq!(back.edges, d.edges);
        assert_eq!(back.nodes, d.nodes);
    }

    #[test]
    fn half_typed_text_never_breaks() {
        let full = "노드 -> \"절차\" 1초 -> , / -> 가 -> 가 / 나, 나 -> 다";
        for (i, _) in full.char_indices() {
            let d = quick(&full[..i]);
            let s = crate::Scene::build(&d);
            assert_eq!(s.nodes.len(), d.nodes.len());
            assert!(crate::script::parse(&crate::script::write(&d)).1.is_empty(), "{}", &full[..i]);
        }
        assert_eq!(quick("  새   제목 ").title, "새 제목");
        assert_eq!(quick("").nodes.len(), 0);
    }
}
