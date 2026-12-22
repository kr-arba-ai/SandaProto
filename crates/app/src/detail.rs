//! 자세히 보기: 노드 하나의 긴 설명, 그림, 링크와 그 노드를 지나는 단계들.

use crate::panel::step_text;
use crate::state::*;
use crate::ui::*;
use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use sanda_core::*;

/// `**굵게**` 와 웹 주소만 알아본다. 글은 글로만 넣으므로 태그가 끼어들 수 없다.
fn inline(line: &str) -> Vec<AnyView> {
    let mut out = vec![];
    for (i, part) in line.split("**").enumerate() {
        let bold = i % 2 == 1;
        let mut words = vec![];
        let mut plain = String::new();
        for w in part.split_inclusive(' ') {
            let url = w.trim_end();
            if safe_link(url) {
                words.push(std::mem::take(&mut plain).into_any());
                words.push(view! { <a href=url.to_string() target="_blank" rel="noopener noreferrer">{url.to_string()}</a> }.into_any());
                plain += &w[url.len()..];
            } else {
                plain += w;
            }
        }
        words.push(plain.into_any());
        out.push(if bold { view! { <b>{words}</b> }.into_any() } else { words.into_any() });
    }
    out
}

/// `[ ] ` 나 `[x] ` 로 시작하는 목록이면 (체크됨, 나머지 글).
fn tick(item: &str) -> Option<(bool, &str)> {
    item.strip_prefix("[ ] ").map(|t| (false, t)).or(item.strip_prefix("[x] ").or(item.strip_prefix("[X] ")).map(|t| (true, t)))
}

/// `at` 번째 줄의 체크를 뒤집는다.
fn flip(text: &str, at: usize) -> String {
    let turn = |l: &str| if l.contains("[ ] ") { l.replacen("[ ] ", "[x] ", 1) } else { l.replacen("[x] ", "[ ] ", 1).replacen("[X] ", "[ ] ", 1) };
    text.split('\n').enumerate().map(|(i, l)| if i == at { turn(l) } else { l.to_string() }).collect::<Vec<_>>().join("\n")
}

/// 빈 줄은 문단, `# ` 는 소제목, `- ` 는 목록, `- [ ] ` 는 체크 목록. 체크를 누르면 몇 번째 줄인지 알린다.
fn prose(text: &str, can_tick: bool, on_tick: Callback<usize>) -> Vec<AnyView> {
    let mut out: Vec<AnyView> = vec![];
    let mut list: Vec<AnyView> = vec![];
    let mut para: Vec<AnyView> = vec![];
    for (at, line) in text.lines().chain([""]).enumerate() {
        let line = line.trim();
        let item = line.strip_prefix("- ").or(line.strip_prefix("• "));
        if item.is_none() && !list.is_empty() {
            out.push(view! { <ul>{std::mem::take(&mut list)}</ul> }.into_any());
        }
        let head = line.strip_prefix("# ");
        if (line.is_empty() || item.is_some() || head.is_some()) && !para.is_empty() {
            out.push(view! { <p>{std::mem::take(&mut para)}</p> }.into_any());
        }
        match (item, head) {
            (Some(t), _) if tick(t).is_some() => {
                let (done, t) = tick(t).unwrap_or_default();
                list.push(view! { <li class="tick" class:done=done><label><input type="checkbox" prop:checked=done prop:disabled=!can_tick on:change=move |_| on_tick.run(at) /><span>{inline(t)}</span></label></li> }.into_any())
            }
            (Some(t), _) => list.push(view! { <li>{inline(t)}</li> }.into_any()),
            (_, Some(t)) => out.push(view! { <h4>{inline(t)}</h4> }.into_any()),
            _ if !line.is_empty() => {
                if !para.is_empty() {
                    para.push(view! { <br/> }.into_any());
                }
                para.extend(inline(line));
            }
            _ => {}
        }
    }
    out
}

/// 옆에서 펴지는 종이 한 장.
#[component]
pub fn Detail(ed: Ed) -> impl IntoView {
    let writing = RwSignal::new(false);
    let node = Memo::new(move |_| {
        let id = ed.detail.get()?;
        ed.doc.with(|d| d.node(&id).cloned())
    });
    let id = Memo::new(move |_| node.with(|n| n.as_ref().map(|n| n.id.clone())));
    let can_write = move || ed.mode.get() == Mode::Edit && ed.can_edit.get();
    // 비어 있으면 바로 적을 수 있게 연다.
    Effect::new(move |_| {
        if id.get().is_some() {
            writing.set(can_write() && node.with_untracked(|n| n.as_ref().is_some_and(|n| n.detail.is_empty() && n.todos.is_empty())));
        }
    });
    let esc = window_event_listener(ev::keydown, move |e| {
        if e.key() == "Escape" && ed.detail.get_untracked().is_some() {
            ed.close_detail();
        }
    });
    on_cleanup(move || esc.remove());
    let area = NodeRef::<html::Div>::new();
    Effect::new(move |_| {
        if let (true, Some(e)) = (writing.get(), area.get()) {
            request_animation_frame(move || {
                use wasm_bindgen::JsCast;
                if let Some(t) = e.query_selector("textarea").ok().flatten() {
                    let _ = t.unchecked_into::<web_sys::HtmlElement>().focus();
                }
            });
        }
    });
    let head = move || {
        node.get().map(|n| {
            let mut lines = n.label.lines();
            let title = lines.next().unwrap_or("이름 없음").to_string();
            let sub = lines.collect::<Vec<_>>().join(" ");
            view! {
                <div class="who">
                    {n.icon.map(|i| view! { <span class="glyph">{i}</span> })}
                    <div><h2>{title}</h2>{(!sub.is_empty()).then(|| view! { <p>{sub}</p> })}</div>
                </div>
            }
        })
    };
    let picture = move || {
        let key = node.get()?.image?;
        let data = ed.doc.with(|d| d.assets.get(&key).cloned()).filter(|d| safe_image(d))?;
        Some(view! { <img alt="" src=data /> })
    };
    // 이 노드를 지나는 단계. 따로 적지 않아도 저절로 채워진다.
    let passing = move || {
        let id = id.get()?;
        let look = ed.ui.look();
        let rows = ed.doc.with(|d| {
            let mut v = vec![];
            for p in &d.procs {
                for (i, s) in p.steps.iter().enumerate().filter(|(_, s)| s.node_ids().contains(&&id)) {
                    v.push((p.id, i, look.accent(p.color).hex(), p.name.clone(), step_text(d, s)));
                }
            }
            v
        });
        (!rows.is_empty()).then(|| view! {
            <section class="passing">
                <h3>"이곳을 지나는 단계"</h3>
                {rows.into_iter().map(|(p, i, c, name, text)| view! {
                    <button style=format!("--c:{c}") title="이 단계 보기" on:click=move |_| ed.preview_step(p, i)><i>{i + 1}</i><span>{text}<small>{name}</small></span></button>
                }).collect_view()}
            </section>
        })
    };
    view! {
        <Show when=move || node.with(|n| n.is_some())>
            <aside class="detail" on:pointerdown=|e| e.stop_propagation()>
                <header>
                    {head}
                    <Show when=can_write>
                        <button class="b small" on:click=move |_| writing.update(|w| *w = !*w)>{move || if writing.get() { "다 썼어요" } else { "고치기" }}</button>
                    </Show>
                    <IconButton name="close" tip="닫기 (Esc)" on_click=move |_| ed.close_detail() />
                </header>
                <div class="sheet">
                    {picture}
                    <Show when=move || writing.get() && can_write() fallback=move || view! {
                        <div class="prose">{move || node.get().map(|n| prose(&n.detail, ed.can_edit.get(), Callback::new(move |at| {
                            let Some(id) = id.get_untracked() else { return };
                            ed.edit("", |d| if let Some(n) = d.node_mut(&id) { n.detail = flip(&n.detail, at) })
                        })))}</div>
                    }>
                        <div class="write" node_ref=area>
                            <Field multiline=true label="세부 내용" placeholder="왜 필요한지, 무엇을 조심해야 하는지, 자세한 방법을 적어 주세요" value=Signal::derive(move || node.get().map(|n| n.detail).unwrap_or_default())
                                on_input=move |v: String| if let Some(id) = id.get_untracked() {
                                    ed.edit(&format!("detail{id}"), |d| if let Some(n) = d.node_mut(&id) { n.detail = v })
                                } />
                            <small>"# 소제목, - 목록, - [ ] 체크, **굵게**, 웹 주소를 쓸 수 있어요"</small>
                        </div>
                    </Show>
                    {move || id.get().map(|id| view! { <crate::work::NodeWork ed node=id /> })}
                    {move || node.get().and_then(|n| n.link).filter(|l| safe_link(l)).map(|l| view! { <a class="b" href=l target="_blank" rel="noopener noreferrer">"링크 열기 ↗"</a> })}
                    {passing}
                </div>
            </aside>
        </Show>
    }
}

/// 지금 단계가 닿는 노드 가운데 더 볼 것이 있는 첫 노드.
pub fn at_hand(ed: Ed) -> Option<(String, String)> {
    let now = ed.plan.with(|p| p.current(ed.t.get()));
    ed.doc.with(|d| {
        let steps = now.iter().filter_map(|(p, s)| d.procs.get(*p)?.steps.get(*s));
        let ids: Vec<&String> = steps.flat_map(|s| s.node_ids()).collect();
        // 도착하는 쪽을 먼저 본다.
        let n = ids.into_iter().rev().filter_map(|id| d.node(id)).find(|n| crate::canvas::has_more(n))?;
        Some((n.id.clone(), n.label.lines().next().unwrap_or("").to_string()))
    })
}

/// 편집 중에 고른 노드의 세부 내용을 편다.
pub fn open(ed: Ed, id: String) {
    crate::js::blur();
    ed.detail.set(Some(id));
}
