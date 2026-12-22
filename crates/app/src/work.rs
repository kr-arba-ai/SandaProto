//! 업무용 할 일: 노드마다 적는 양식과, 사람이나 건마다 따로 돌리는 진행.

use crate::export::file_name;
use crate::js;
use crate::state::*;
use crate::ui::*;
use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use sanda_core::work::*;
use sanda_core::*;
use wasm_bindgen::JsCast;

/// 이 컴퓨터의 시간대로 본 오늘.
pub fn today() -> i32 {
    let d = js_sys::Date::new_0();
    day_of(d.get_full_year() as i32, d.get_month() + 1, d.get_date()).unwrap_or(0)
}

fn name_of(n: &Node) -> String {
    n.label.lines().next().filter(|l| !l.is_empty()).unwrap_or("이름 없음").to_string()
}

fn current(ed: Ed) -> Memo<Option<Run>> {
    Memo::new(move |_| {
        let id = ed.run.get()?;
        ed.doc.with(|d| d.run(&id).cloned())
    })
}

/// 고른 노드를 그림에서 돋보이게 한다.
fn point_at(ed: Ed, node: &str) {
    ed.sel.set(Sel::Nodes(vec![node.into()]));
}

// ───────────────────────── 왼쪽 판 ─────────────────────────

#[component]
pub fn Work(ed: Ed) -> impl IntoView {
    let table = RwSignal::new(false);
    let has_run = Memo::new(move |_| ed.run.get().is_some());
    view! {
        <div class="scroll work">
            {move || if has_run.get() { view! { <RunView ed /> }.into_any() } else { view! { <Overview ed table /> }.into_any() }}
        </div>
        <Table ed open=table />
    }
}

/// 진행을 고르기 전: 진행 목록과 양식.
#[component]
fn Overview(ed: Ed, table: RwSignal<bool>) -> impl IntoView {
    let adding = RwSignal::new(false);
    let runs = Memo::new(move |_| ed.doc.with(|d| d.runs.iter().map(|r| (r.id.clone(), r.name.clone(), r.start, tally(&d.work_items(r), today()))).collect::<Vec<_>>()));
    let any = Memo::new(move |_| ed.doc.with(|d| !d.work_nodes().is_empty()));
    // 할 일이 있는 단계와, 지금 그림에서 고른 단계
    let nodes = Memo::new(move |_| {
        let picked = ed.sel.with(|s| match s.node_ids() {
            [id] => Some(id.clone()),
            _ => None,
        });
        ed.doc.with(|d| {
            let mut v: Vec<String> = d.work_nodes().into_iter().map(|i| d.nodes[i].id.clone()).collect();
            if let Some(p) = picked.filter(|p| ed.can_edit.get() && !v.contains(p) && d.node(p).is_some()) {
                v.insert(0, p);
            }
            v
        })
    });
    view! {
        <Show when=move || any.get()>
            <section>
                <header><h3>"진행"</h3><Show when=move || runs.with(|r| !r.is_empty())><button class="link" on:click=move |_| table.set(true)>"한눈에 보기"</button></Show></header>
                <ul class="runs">
                    {move || runs.get().into_iter().map(|(id, name, start, t)| view! {
                        <li><button on:click=move |_| ed.run.set(Some(id.clone()))>
                            <span class="row"><b class="grow">{if name.is_empty() { "이름 없음".to_string() } else { name }}</b><Late t /><em>{format!("{}/{}", t.done, t.all)}</em></span>
                            <Bar t />
                            <small>{format!("{} 시작", date_short(start))}</small>
                        </button></li>
                    }).collect_view()}
                </ul>
                <Show when=move || runs.with(|r| r.is_empty()) && !adding.get()>
                    <p class="hint">"사람이나 건마다 진행을 하나씩 만들면, 아래 할 일을 따로 체크하고 기한을 볼 수 있어요."</p>
                </Show>
                <Show when=move || ed.can_edit.get()>
                    {move || if adding.get() { view! { <NewRun ed adding /> }.into_any() } else {
                        view! { <button class="b add" on:click=move |_| adding.set(true)>{icon("plus")}"새 진행"</button> }.into_any()
                    }}
                </Show>
            </section>
        </Show>
        <section>
            <Show when=move || any.get() || nodes.with(|n| !n.is_empty()) fallback=|| view! {
                <p class="hint">"입사 체크나 점검표처럼 확인할 일이 있는 절차에 쓰세요. 그림에서 노드를 누르면 여기에 "<b>"할 일"</b>"을 적을 수 있어요."</p>
            }>
                <header><h3>"단계마다 할 일"</h3></header>
            </Show>
            <For each=move || nodes.get() key=|id| id.clone() children=move |id| {
                let me = id.clone();
                let name = { let id = id.clone(); Memo::new(move |_| ed.doc.with(|d| d.node(&id).map(name_of)).unwrap_or_default()) };
                view! {
                    <div class="stage-work" class:on=move || ed.sel.with(|s| s.node_ids() == [me.clone()])>
                        <button class="stage-name" title="그림에서 보기" on:click={ let id = id.clone(); move |_| point_at(ed, &id) }>{name}</button>
                        {move || if ed.can_edit.get() { view! { <Template ed node=id.clone() /> }.into_any() } else { view! { <Plain ed node=id.clone() /> }.into_any() }}
                    </div>
                }
            } />
            <Show when=move || any.get() && ed.can_edit.get()>
                <p class="hint">"다른 단계에 더하려면 그림에서 그 노드를 누르세요."</p>
            </Show>
        </section>
    }
}

#[component]
fn Late(t: Tally) -> impl IntoView {
    (t.late > 0).then(|| view! { <span class="late">{format!("{}개 지연", t.late)}</span> })
}

#[component]
fn Bar(t: Tally) -> impl IntoView {
    view! { <span class="progress" class:full=t.complete() role="progressbar" aria-valuenow=t.percent() aria-valuemin="0" aria-valuemax="100" aria-label="끝낸 비율"><i style=format!("width:{}%", t.percent())></i></span> }
}

#[component]
fn NewRun(ed: Ed, adding: RwSignal<bool>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let start = RwSignal::new(date_text(today()));
    let first = NodeRef::<html::Input>::new();
    Effect::new(move |_| if let Some(e) = first.get() { let _ = e.focus(); });
    let make = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let text = name.get_untracked().trim().to_string();
        if text.is_empty() {
            return ed.ui.say("누구의 진행인지 이름을 적어 주세요");
        }
        let Some(start) = date_parse(&start.get_untracked()) else { return ed.ui.say("시작일을 골라 주세요") };
        // 두 사람이 함께 만들어도 겹치지 않게 아무 번호나 붙인다.
        let id = format!("r{:x}", (js_sys::Math::random() * 9e15) as u64);
        ed.edit("", |d| d.runs.push(Run { id: id.clone(), name: text, start, checks: vec![] }));
        adding.set(false);
        ed.run.set(Some(id));
    };
    view! {
        <form class="new-run" on:submit=make>
            <label>"누구의 진행인가요?"<input node_ref=first placeholder="예: 김민지" autocomplete="off" on:input=move |e| name.set(event_target_value(&e)) /></label>
            <label>"시작일 (D-day)"<input type="date" prop:value=move || start.get() on:input=move |e| start.set(event_target_value(&e)) /></label>
            <div class="row end"><button class="b" type="button" on:click=move |_| adding.set(false)>"취소"</button><button class="b primary" type="submit">"만들기"</button></div>
        </form>
    }
}

/// 진행 하나: 이름, 시작일, 단계별 체크.
#[component]
fn RunView(ed: Ed) -> impl IntoView {
    let run = current(ed);
    let who = RwSignal::new(String::new());
    let total = Memo::new(move |_| ed.doc.with(|d| run.with(|r| r.as_ref().map(|r| tally(&d.work_items(r), today())))).unwrap_or_default());
    let teams = Memo::new(move |_| {
        let mut v: Vec<String> = ed.doc.with(|d| d.nodes.iter().flat_map(|n| &n.todos).map(|t| t.who.clone()).filter(|w| !w.is_empty()).collect());
        v.sort();
        v.dedup();
        v
    });
    let nodes = Memo::new(move |_| {
        let w = who.get();
        ed.doc.with(|d| d.work_nodes().into_iter().map(|i| &d.nodes[i]).filter(|n| w.is_empty() || n.todos.iter().any(|t| t.who == w)).map(|n| n.id.clone()).collect::<Vec<_>>())
    });
    let set = move |tag: &str, f: Box<dyn FnOnce(&mut Run)>| {
        let Some(id) = ed.run.get_untracked() else { return };
        ed.edit(&format!("{tag}{id}"), |d| if let Some(r) = d.run_mut(&id) { f(r) })
    };
    let remove = move |_| {
        let Some(r) = run.get_untracked() else { return };
        ed.ui.ask.set(Some((format!("‘{}’ 진행과 체크한 기록을 지울까요?", r.name), Callback::new(move |_| {
            ed.edit("", |d| d.runs.retain(|x| x.id != r.id));
        }))));
    };
    view! {
        <section class="run">
            <header>
                <IconButton name="back" tip="진행 목록" on_click=move |_| ed.run.set(None) />
                <Field class="name" label="진행 이름" value=Signal::derive(move || run.get().map(|r| r.name).unwrap_or_default()) on_input=move |v: String| set("run", Box::new(move |r| r.name = v)) />
                <Show when=move || ed.can_edit.get()><IconButton name="trash" tip="이 진행 지우기" on_click=remove /></Show>
            </header>
            <div class="sum">
                {move || { let t = total.get(); view! { <div class="row"><strong>{format!("{}%", t.percent())}</strong><span class="grow">{format!("{}개 가운데 {}개 끝", t.all, t.done)}</span><Late t /></div><Bar t /> } }}
            </div>
            <div class="row fields">
                <label>"시작일"<input type="date" prop:disabled=move || !ed.can_edit.get() prop:value=move || run.get().map(|r| date_text(r.start)).unwrap_or_default()
                    on:change=move |e| if let Some(day) = date_parse(&event_target_value(&e)) { set("", Box::new(move |r| r.start = day)) } /></label>
                <Show when=move || teams.with(|t| t.len() > 1)>
                    <label>"담당"<select on:change=move |e| who.set(event_target_value(&e))>
                        <option value="">"모두"</option>
                        {move || teams.get().into_iter().map(|t| view! { <option value=t.clone() selected=who.get_untracked() == t>{t.clone()}</option> }).collect_view()}
                    </select></label>
                </Show>
            </div>
            <For each=move || nodes.get() key=|id| id.clone() children=move |id| {
                let name = { let id = id.clone(); Memo::new(move |_| ed.doc.with(|d| d.node(&id).map(name_of)).unwrap_or_default()) };
                view! {
                    <div class="stage-work">
                        <button class="stage-name" title="그림에서 보기" on:click={ let id = id.clone(); move |_| point_at(ed, &id) }>{name}</button>
                        <Checks ed node=id who />
                    </div>
                }
            } />
        </section>
    }
}

// ───────────────────────── 노드 하나의 할 일 ─────────────────────────

/// 고른 진행에서 이 노드의 할 일을 체크한다.
#[component]
fn Checks(ed: Ed, node: String, #[prop(optional, into)] who: Signal<String>) -> impl IntoView {
    let run = current(ed);
    let node = StoredValue::new(node);
    let rows = Memo::new(move |_| {
        let w = who.get();
        ed.doc.with(|d| {
            let n = node.with_value(|id| d.node(id))?;
            Some(n.todos.iter().enumerate().filter(|(_, t)| !t.text.trim().is_empty() && (w.is_empty() || t.who == w)).map(|(i, t)| (i, t.clone())).collect::<Vec<_>>())
        })
        .unwrap_or_default()
    });
    view! {
        <ul class="checks">
            <For each=move || rows.get() key=|(i, t)| (*i, t.text.clone(), t.who.clone(), t.due) children=move |(_, t)| {
                let text = StoredValue::new(t.text.clone());
                let done = Memo::new(move |_| run.with(|r| r.as_ref().and_then(|r| node.with_value(|n| text.with_value(|t| r.check(n, t).cloned())))));
                let due = Memo::new(move |_| run.with(|r| Some(r.as_ref()?.start.saturating_add(t.due?))));
                let late = move || done.with(|d| d.is_none()) && due.get().is_some_and(|d| d < today());
                view! {
                    <li class:done=move || done.with(|d| d.is_some())>
                        <label>
                            <input type="checkbox" prop:checked=move || done.with(|d| d.is_some()) prop:disabled=move || !ed.can_check.get()
                                on:change=move |e| ed.check(&node.get_value(), &text.get_value(), event_target_checked(&e)) />
                            <span class="grow"><span class="what">{t.text.clone()}</span>
                                <small>
                                    {(!t.who.is_empty()).then(|| view! { <b>{t.who.clone()}</b> })}
                                    {move || match (done.get(), due.get()) {
                                        (Some(c), _) => view! { <span>{format!("{}{} 완료", if c.by.is_empty() { String::new() } else { format!("{}, ", c.by) }, date_short(c.on))}</span> }.into_any(),
                                        (None, Some(d)) => view! { <span class:late=late>{format!("{}까지{}", date_short(d), if late() { format!(", {}일 지남", today() - d) } else { String::new() })}</span> }.into_any(),
                                        _ => ().into_any(),
                                    }}
                                </small>
                            </span>
                        </label>
                    </li>
                }
            } />
        </ul>
    }
}

/// 고칠 수 없는 사람에게 보이는 양식.
#[component]
fn Plain(ed: Ed, node: String) -> impl IntoView {
    view! {
        <ul class="checks plain">
            {move || ed.doc.with(|d| d.node(&node).map(|n| n.todos.iter().filter(|t| !t.text.trim().is_empty()).map(|t| view! {
                <li><span>{t.text.clone()}<small>{(!t.who.is_empty()).then(|| view! { <b>{t.who.clone()}</b> })}{t.due.map(due_text)}</small></span></li>
            }).collect_view()))}
        </ul>
    }
}

/// `D-3`, `-3`, `3`, `오늘` 을 모두 알아듣는다.
fn read_due(s: &str) -> Option<Option<i32>> {
    let s = s.trim().replace(' ', "");
    if s.is_empty() {
        return Some(None);
    }
    due_parse(&s).or_else(|| s.trim_end_matches('일').parse().ok().filter(|v: &i32| v.abs() <= 3650)).map(Some)
}

/// 양식을 고치는 칸들.
#[component]
fn Template(ed: Ed, node: String) -> impl IntoView {
    let node = StoredValue::new(node);
    let count = Memo::new(move |_| ed.doc.with(|d| node.with_value(|id| d.node(id).map_or(0, |n| n.todos.len()))));
    let list = NodeRef::<html::Div>::new();
    let add = move |_| {
        ed.edit("", |d| if let Some(n) = node.with_value(|id| d.node_mut(id)) { n.todos.push(Todo::default()) });
        // 새 칸이 그려진 뒤 바로 적을 수 있게 한다.
        request_animation_frame(move || {
            let last = list.get_untracked().and_then(|l| l.query_selector(".todo:last-of-type input").ok().flatten());
            if let Some(e) = last {
                let _ = e.unchecked_into::<web_sys::HtmlElement>().focus();
            }
        });
    };
    view! {
        <div class="todos" node_ref=list>
            <For each=move || 0..count.get() key=|i| *i children=move |i| {
                let todo = Memo::new(move |_| ed.doc.with(|d| node.with_value(|id| d.node(id).and_then(|n| n.todos.get(i).cloned()))).unwrap_or_default());
                let set = move |tag: &str, f: Box<dyn FnOnce(&mut Todo)>| {
                    let id = node.get_value();
                    ed.edit(&format!("{tag}{i}{id}"), |d| if let Some(t) = d.node_mut(&id).and_then(|n| n.todos.get_mut(i)) { f(t) })
                };
                let draft = RwSignal::new(None::<String>);
                view! {
                    <div class="todo">
                        <Field class="what" placeholder="할 일" value=Signal::derive(move || todo.get().text)
                            on_input=move |v: String| { let id = node.get_value(); ed.edit(&format!("todo{i}{id}"), |d| d.rename_todo(&id, i, &v)) } />
                        <Field class="by" placeholder="담당" value=Signal::derive(move || todo.get().who) on_input=move |v: String| set("who", Box::new(move |t| t.who = v)) />
                        <span title="시작일을 기준으로 적어요. D-3은 사흘 전, D+7은 이레 뒤예요">
                            <Field class="due" placeholder="기한 D+3" label="기한 (시작일 기준)" value=Signal::derive(move || draft.get().unwrap_or_else(|| todo.get().due.map(due_text).unwrap_or_default()))
                                on_input=move |v: String| draft.set(Some(v))
                                on_done=move |_| if let Some(v) = draft.get_untracked() {
                                    match read_due(&v) {
                                        Some(due) => set("", Box::new(move |t| t.due = due)),
                                        None => ed.ui.say("기한은 D-3, D-day, D+7 처럼 시작일을 기준으로 적어 주세요"),
                                    }
                                    draft.set(None);
                                } />
                        </span>
                        <IconButton name="close" tip="이 할 일 빼기" on_click=move |_| ed.edit("", |d| if let Some(n) = node.with_value(|id| d.node_mut(id)) { if i < n.todos.len() { n.todos.remove(i); } }) />
                    </div>
                }
            } />
            <button class="link" on:click=add>"+ 할 일 더하기"</button>
        </div>
    }
}

/// 자세히 보기 안의 할 일.
#[component]
pub fn NodeWork(ed: Ed, node: String) -> impl IntoView {
    let run = current(ed);
    let id = StoredValue::new(node);
    let any = Memo::new(move |_| ed.doc.with(|d| id.with_value(|id| d.node(id).is_some_and(|n| !n.todos.is_empty()))));
    let writable = Memo::new(move |_| ed.mode.get() == Mode::Edit && ed.can_edit.get());
    let running = Memo::new(move |_| run.with(|r| r.as_ref().map(|r| r.name.clone())));
    view! {
        <Show when=move || any.get() || (writable.get() && running.get().is_none())>
            <section class="node-work">
                <h3>{move || running.get().map_or("할 일".to_string(), |n| format!("{n}의 할 일"))}</h3>
                {move || match (running.get().is_some(), writable.get()) {
                    (true, _) => view! { <Checks ed node=id.get_value() /> }.into_any(),
                    (_, true) => view! { <Template ed node=id.get_value() /> }.into_any(),
                    _ => view! { <Plain ed node=id.get_value() /> }.into_any(),
                }}
            </section>
        </Show>
    }
}

// ───────────────────────── 현황표 ─────────────────────────

/// 모든 진행을 단계별로 견주어 본다.
#[component]
fn Table(ed: Ed, open: RwSignal<bool>) -> impl IntoView {
    let save = move |_| {
        leptos::task::spawn_local(async move {
            let (csv, title) = ed.doc.with_untracked(|d| (d.work_csv(), d.title.clone()));
            let saved = match js::blob(csv.as_bytes(), "text/csv") {
                Ok(b) => js::download(b, &file_name(&format!("{title} 현황"), "csv")).await,
                Err(e) => Err(e),
            };
            if saved.is_err() {
                ed.ui.say("파일을 만들지 못했어요. 다시 해 주세요");
            }
        });
    };
    view! {
        <Dialog open title="진행 현황" class="status-table">
            <div class="scroll"><table>
                <thead><tr><th>"진행"</th>{move || ed.doc.with(|d| d.work_nodes().into_iter().map(|i| view! { <th>{name_of(&d.nodes[i])}</th> }).collect_view())}<th>"전체"</th></tr></thead>
                <tbody>
                    {move || ed.doc.with(|d| {
                        let nodes = d.work_nodes();
                        d.runs.iter().map(|r| {
                            let items = d.work_items(r);
                            let id = r.id.clone();
                            let all = tally(&items, today());
                            view! {
                                <tr>
                                    <th><button on:click=move |_| { ed.run.set(Some(id.clone())); open.set(false) }>{r.name.clone()}<small>{format!("{} 시작", date_short(r.start))}</small></button></th>
                                    {nodes.iter().map(|n| {
                                        let t = tally(items.iter().filter(|i| i.node == *n), today());
                                        view! { <td class:full=t.complete() class:behind=t.late.gt(&0)>{format!("{}/{}", t.done, t.all)}{(t.late > 0).then(|| view! { <small>{format!("{}개 지연", t.late)}</small> })}</td> }
                                    }).collect_view()}
                                    <td><b>{format!("{}%", all.percent())}</b></td>
                                </tr>
                            }
                        }).collect_view()
                    })}
                </tbody>
            </table></div>
            <div class="row end"><button class="b" on:click=save>{icon("export")}"엑셀용 파일(CSV)로 받기"</button></div>
        </Dialog>
    }
}
