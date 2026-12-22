//! 업무용 체크: 노드마다 적어 둔 할 일을, 사람이나 건마다 따로 진행한다.
//!
//! 할 일([`Todo`])은 그림에 속한 양식이고, 진행([`Run`])은 그 양식을 한 번 돌리는 기록이다.
//! 날짜는 1970년 1월 1일부터 센 날수로 다룬다.

use crate::model::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Todo {
    pub text: String,
    /// 맡은 사람이나 팀
    pub who: String,
    /// 시작일에서 며칠 뒤까지인가. 음수면 시작일 전.
    pub due: Option<i32>,
}

/// 끝낸 할 일 하나. 할 일은 노드와 글로 가리킨다.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Check {
    pub node: String,
    pub todo: String,
    pub by: String,
    pub on: i32,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Run {
    pub id: String,
    /// 누구의, 또는 어떤 건의 진행인가
    pub name: String,
    pub start: i32,
    pub checks: Vec<Check>,
}

impl Run {
    pub fn check(&self, node: &str, todo: &str) -> Option<&Check> {
        self.checks.iter().find(|c| c.node == node && c.todo == todo)
    }
}

/// 진행 하나에서 본 할 일 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub node: usize,
    pub todo: usize,
    /// 기한 날짜
    pub due: Option<i32>,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Tally {
    pub done: usize,
    pub all: usize,
    /// 기한이 지났는데 끝나지 않은 것
    pub late: usize,
}

impl Tally {
    pub fn percent(&self) -> usize {
        if self.all == 0 { 0 } else { self.done * 100 / self.all }
    }
    pub fn complete(&self) -> bool {
        self.all > 0 && self.done == self.all
    }
}

pub fn tally<'a>(items: impl IntoIterator<Item = &'a Item>, today: i32) -> Tally {
    items.into_iter().fold(Tally::default(), |t, i| Tally {
        done: t.done + i.done as usize,
        all: t.all + 1,
        late: t.late + (!i.done && i.due.is_some_and(|d| d < today)) as usize,
    })
}

impl Document {
    /// 할 일이 있는 노드를 절차가 지나가는 차례대로.
    pub fn work_nodes(&self) -> Vec<usize> {
        let mut out: Vec<usize> = vec![];
        let walked = self.procs.iter().flat_map(|p| &p.steps).flat_map(|s| s.node_ids()).filter_map(|id| self.index(id));
        for i in walked.chain(0..self.nodes.len()) {
            if !self.nodes[i].todos.is_empty() && !out.contains(&i) {
                out.push(i);
            }
        }
        out
    }

    /// 진행 하나의 할 일 전부. 이름이 빈 할 일은 아직 적는 중이므로 세지 않는다.
    pub fn work_items(&self, run: &Run) -> Vec<Item> {
        let mut out = vec![];
        for node in self.work_nodes() {
            let n = &self.nodes[node];
            for (todo, t) in n.todos.iter().enumerate().filter(|(_, t)| !t.text.trim().is_empty()) {
                out.push(Item { node, todo, due: t.due.map(|d| run.start.saturating_add(d)), done: run.check(&n.id, &t.text).is_some() });
            }
        }
        out
    }

    pub fn run(&self, id: &str) -> Option<&Run> {
        self.runs.iter().find(|r| r.id == id)
    }
    pub fn run_mut(&mut self, id: &str) -> Option<&mut Run> {
        self.runs.iter_mut().find(|r| r.id == id)
    }

    /// 할 일의 글을 바꾼다. 이미 끝낸 기록도 새 글을 따라간다.
    pub fn rename_todo(&mut self, node: &str, index: usize, text: &str) {
        let Some(t) = self.node_mut(node).and_then(|n| n.todos.get_mut(index)) else { return };
        let old = std::mem::replace(&mut t.text, text.to_string());
        self.move_checks(node, &old, text);
    }

    /// `old` 를 쓰는 할 일이 더 없을 때만 기록을 옮긴다.
    pub(crate) fn move_checks(&mut self, node: &str, old: &str, new: &str) {
        if old == new || self.node(node).is_some_and(|n| n.todos.iter().any(|t| t.text == old)) {
            return;
        }
        for r in &mut self.runs {
            if r.check(node, new).is_none() {
                r.checks.iter_mut().filter(|c| c.node == node && c.todo == old).for_each(|c| c.todo = new.to_string());
            }
        }
    }

    /// 표 계산 프로그램에서 여는 현황표.
    pub fn work_csv(&self) -> String {
        // 엑셀이 한글을 알아보도록 맨 앞에 표시를 둔다.
        let mut out = String::from("\u{feff}진행,시작일,단계,할 일,담당,기한,상태,끝낸 사람,끝낸 날\r\n");
        for r in &self.runs {
            for i in self.work_items(r) {
                let (n, t) = (&self.nodes[i.node], &self.nodes[i.node].todos[i.todo]);
                let done = r.check(&n.id, &t.text);
                let row = [
                    r.name.clone(),
                    date_text(r.start),
                    n.label.lines().next().unwrap_or(&n.id).to_string(),
                    t.text.clone(),
                    t.who.clone(),
                    i.due.map(date_text).unwrap_or_default(),
                    if done.is_some() { "완료" } else { "" }.to_string(),
                    done.map(|c| c.by.clone()).unwrap_or_default(),
                    done.map(|c| date_text(c.on)).unwrap_or_default(),
                ];
                out += &row.map(|c| csv_cell(&c)).join(",");
                out += "\r\n";
            }
        }
        out
    }
}

fn csv_cell(s: &str) -> String {
    // 셀이 수식으로 실행되지 않게 한다.
    let s = if s.starts_with(['=', '+', '-', '@', '\t']) { format!("'{s}") } else { s.to_string() };
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// 한쪽에서 글만 바뀐 할 일: (노드, 옛 글, 새 글)
pub(crate) fn todo_renames(from: &Document, to: &Document) -> Vec<(String, String, String)> {
    let mut out = vec![];
    for a in &from.nodes {
        let Some(b) = to.node(&a.id).filter(|b| b.todos.len() == a.todos.len()) else { continue };
        for (x, y) in a.todos.iter().zip(&b.todos) {
            let fresh = !a.todos.iter().any(|t| t.text == y.text) && !b.todos.iter().any(|t| t.text == x.text);
            if x.text != y.text && fresh {
                out.push((a.id.clone(), x.text.clone(), y.text.clone()));
            }
        }
    }
    out
}

// ───────────────────────── 날짜 ─────────────────────────

/// 그레고리력 날짜를 날수로. 없는 날짜면 `None`.
pub fn day_of(y: i32, m: u32, d: u32) -> Option<i32> {
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // 3월을 한 해의 처음으로 두면 윤일이 맨 끝에 온다.
    let (yy, mm) = if m > 2 { (y, m as i32 - 3) } else { (y - 1, m as i32 + 9) };
    let day = 365 * yy + yy.div_euclid(4) - yy.div_euclid(100) + yy.div_euclid(400) + (153 * mm + 2) / 5 + d as i32 - 1 - 719468;
    (date_of(day) == (y, m, d)).then_some(day)
}

pub fn date_of(day: i32) -> (i32, u32, u32) {
    let z = day as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = ((doy - (153 * mp + 2) / 5 + 1) as u32, if mp < 10 { mp + 3 } else { mp - 9 } as u32);
    ((yoe + era * 400 + (m <= 2) as i64) as i32, m, d)
}

/// `2026-12-29`
pub fn date_text(day: i32) -> String {
    let (y, m, d) = date_of(day);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn date_parse(s: &str) -> Option<i32> {
    let mut p = s.trim().split('-');
    let day = day_of(p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    if p.next().is_none() { day } else { None }
}

/// `12월 29일 (화)`
pub fn date_short(day: i32) -> String {
    let (_, m, d) = date_of(day);
    let week = ["목", "금", "토", "일", "월", "화", "수"][day.rem_euclid(7) as usize];
    format!("{m}월 {d}일 ({week})")
}

/// `D-3`, `D-day`, `D+1`
pub fn due_text(due: i32) -> String {
    if due == 0 { "D-day".into() } else { format!("D{due:+}") }
}

pub fn due_parse(s: &str) -> Option<i32> {
    let rest = s.strip_prefix(['D', 'd'])?;
    if rest.eq_ignore_ascii_case("-day") {
        return Some(0);
    }
    if !rest.starts_with(['+', '-']) {
        return None;
    }
    rest.parse::<i32>().ok().filter(|v| v.abs() <= 3650)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::merge::merge;
    use crate::script::{carry_over, parse, write, write_body};

    fn sample() -> Document {
        let (mut d, diags) = parse("노드 인사 \"인사팀\"\n  할일 \"계약서, 서명\" 담당 \"김 과장\" D-3\n  할일 사원증 발급 D+1\n노드 나\n절차 가\n  장비 -> 인사\n노드 장비\n  할일 \"노트북\" 담당 IT D-day");
        assert!(diags.is_empty(), "{diags:?}");
        d.runs.push(Run { id: "r1".into(), name: "김민지".into(), start: date_parse("2026-12-29").unwrap(), checks: vec![Check { node: "인사".into(), todo: "계약서, 서명".into(), by: "사용자 1".into(), on: date_parse("2026-12-25").unwrap() }] });
        d
    }

    #[test]
    fn dates_and_dues() {
        assert_eq!(day_of(1970, 1, 1), Some(0));
        assert_eq!(date_parse("2026-02-29"), None);
        assert_eq!(date_short(date_parse("2026-12-22").unwrap()), "12월 22일 (화)");
        for day in (-200_000..300_000).step_by(17) {
            assert_eq!(date_parse(&date_text(day)), Some(day));
        }
        for d in [-3, 0, 1, 30] {
            assert_eq!(due_parse(&due_text(d)), Some(d));
        }
        assert_eq!(due_parse("D3"), None);
    }

    #[test]
    fn work_survives_saving_and_counts() {
        let d = sample();
        let (back, diags) = parse(&write(&d));
        assert!(diags.is_empty(), "{diags:?}\n{}", write(&d));
        assert!(back.runs == d.runs && back.nodes == d.nodes, "{}", write(&d));
        let items = d.work_items(&d.runs[0]);
        // 절차가 먼저 지나는 장비가 앞에 온다.
        assert_eq!(items.iter().map(|i| (d.nodes[i.node].id.as_str(), i.done)).collect::<Vec<_>>(), [("장비", false), ("인사", true), ("인사", false)]);
        let day = |s| date_parse(s).unwrap();
        assert_eq!(tally(&items, day("2026-12-30")), Tally { done: 1, all: 3, late: 1 });
        let csv = d.work_csv();
        assert!(csv.contains("김민지,2026-12-29,인사팀,\"계약서, 서명\",김 과장,2026-12-26,완료,사용자 1,2026-12-25"), "{csv}");
        assert_eq!(csv_cell("=1+1"), "'=1+1");
    }

    #[test]
    fn editing_the_template_keeps_checks() {
        // 스크립트 창에는 진행이 보이지 않지만, 고친 뒤에도 남는다.
        let d = sample();
        let body = write_body(&d);
        assert!(!body.contains("김민지"));
        let mut n = parse(&body.replace("계약서, 서명", "근로계약서 서명")).0;
        carry_over(&mut n, &d);
        assert!(n.runs[0].check("인사", "근로계약서 서명").is_some());
        let mut d = d;
        d.rename_todo("인사", 0, "계약");
        assert!(d.runs[0].check("인사", "계약").is_some());
    }

    #[test]
    fn two_people_check_and_rename_at_once() {
        let base = sample();
        let (mut a, mut b) = (base.clone(), base.clone());
        a.rename_todo("장비", 0, "노트북 지급");
        a.node_mut("인사").unwrap().todos.push(Todo { text: "명함".into(), ..Default::default() });
        b.runs[0].checks.push(Check { node: "장비".into(), todo: "노트북".into(), by: "나".into(), on: 1 });
        b.runs[0].checks.remove(0);
        for d in [merge(&base, &a, &b), merge(&base, &b, &a)] {
            assert!(d.runs[0].check("장비", "노트북 지급").is_some(), "{:?}", d.runs);
            assert_eq!(d.runs[0].checks.len(), 1);
            assert_eq!(d.node("인사").unwrap().todos.len(), 3);
            assert_eq!(d.node("장비").unwrap().todos.len(), 1);
        }
    }
}
