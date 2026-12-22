//! 로그인과 문서 목록. 서버로 열면 작업공간이, 파일로 열면 이 브라우저의 보관함이 보인다.

use crate::canvas::peer_color;
use crate::export::file_name;
use crate::js;
use crate::state::*;
use crate::ui::*;
use crate::world::Backdrop;
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use sanda_core::svg::{Poster, Shot, DARK, LIGHT};
use sanda_core::*;
use sanda_wire as wire;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

type Failure = (u16, String);

/// 서버에 부탁한다. 실패하면 (상태 코드, 사람이 읽을 까닭)을 돌려준다.
pub async fn call(method: &str, path: &str, body: Option<String>) -> Result<String, Failure> {
    let offline = |_| (0, "서버에 연결하지 못했어요. 잠시 뒤 다시 해 주세요".to_string());
    let init = web_sys::RequestInit::new();
    init.set_method(method);
    if let Some(b) = body {
        let h = web_sys::Headers::new().map_err(offline)?;
        h.set("content-type", "application/json").map_err(offline)?;
        init.set_headers(&h);
        init.set_body(&b.into());
    }
    let r = JsFuture::from(js::window().fetch_with_str_and_init(path, &init)).await.map_err(offline)?;
    let r: web_sys::Response = r.unchecked_into();
    let text = JsFuture::from(r.text().map_err(offline)?).await.map_err(offline)?.as_string().unwrap_or_default();
    if r.ok() { Ok(text) } else { Err((r.status(), text)) }
}

fn json<T: serde::Serialize>(v: &T) -> Option<String> {
    serde_json::to_string(v).ok()
}

// ───────────────────────── 보관하는 곳 ─────────────────────────

#[derive(Clone, PartialEq, Debug)]
pub enum Shelf {
    /// 이 브라우저
    Local,
    /// 서버의 작업공간
    Space(String),
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Kept {
    id: String,
    updated: i64,
}

fn kept() -> Vec<Kept> {
    js::load("sanda.docs").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn keep(list: &[Kept]) -> bool {
    serde_json::to_string(list).is_ok_and(|t| js::save("sanda.docs", &t))
}

fn now_secs() -> i64 {
    (js::now() / 1000.0) as i64
}

fn local_key(id: &str) -> String {
    format!("sanda.doc.{id}")
}

pub fn local_text(id: &str) -> Option<String> {
    js::load(&local_key(id))
}

pub fn save_local(id: &str, text: &str) -> bool {
    let mut list = kept();
    list.retain(|k| k.id != id);
    list.insert(0, Kept { id: id.into(), updated: now_secs() });
    js::save(&local_key(id), text) && keep(&list)
}

/// 처음 연 사람에게는 예제를 채워 둔다.
fn seed() {
    if js::load("sanda.docs").is_none() {
        for (i, e) in examples::ALL.iter().enumerate().rev() {
            save_local(&format!("ex{i}"), e.script);
        }
    }
}

fn new_id() -> String {
    format!("{:x}{:x}", js::now() as u64, (js_sys::Math::random() * 1e9) as u64)
}

fn local_list() -> Vec<wire::DocInfo> {
    seed();
    let title = |id: &str| local_text(id).map(|t| script::parse(&t).0.title);
    kept().into_iter().filter_map(|k| Some(wire::DocInfo { title: title(&k.id)?, id: k.id, updated: k.updated, updated_by: String::new() })).collect()
}

async fn create(shelf: &Shelf, text: String) -> Result<String, Failure> {
    match shelf {
        Shelf::Local => {
            let id = new_id();
            if save_local(&id, &text) {
                Ok(id)
            } else {
                js::forget(&local_key(&id));
                Err((0, "이 브라우저에 저장할 자리가 없어요. 안 쓰는 문서를 지우거나 파일로 내려받아 주세요".into()))
            }
        }
        Shelf::Space(s) => {
            let r = call("POST", &format!("/api/spaces/{s}/docs"), json(&wire::Text { text })).await?;
            Ok(serde_json::from_str::<wire::Created>(&r).map_err(|e| (0, e.to_string()))?.id)
        }
    }
}

pub async fn read_doc(server: bool, id: &str) -> Result<String, Failure> {
    if server {
        let r = call("GET", &format!("/api/docs/{id}"), None).await?;
        Ok(serde_json::from_str::<wire::Text>(&r).map_err(|e| (0, e.to_string()))?.text)
    } else {
        local_text(id).ok_or((404, "이 브라우저에 없는 문서예요".into()))
    }
}

/// 산다 파일이나, 내보낸 HTML에서 문서를 꺼낸다.
pub fn from_file(text: &str) -> Option<String> {
    let text = match text.find("id=\"sanda-doc\"") {
        Some(at) => {
            let rest = &text[at..];
            page::decode(&rest[rest.find('>')? + 1..rest.find("</script>")?])
        }
        None => text.to_string(),
    };
    let d = script::parse(&text).0;
    (!d.nodes.is_empty() || !d.procs.is_empty() || !d.title.is_empty()).then_some(text)
}

// ───────────────────────── 로그인 ─────────────────────────

#[component]
pub fn Login(done: Callback<()>) -> impl IntoView {
    let id = RwSignal::new(String::new());
    let pw = RwSignal::new(String::new());
    let wrong = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let gone = RwSignal::new(false);
    let submit = move |e: ev::SubmitEvent| {
        e.prevent_default();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        wrong.set(String::new());
        spawn_local(async move {
            let body = json(&wire::Login { id: id.get_untracked().trim().into(), password: pw.get_untracked() });
            let r = call("POST", "/api/login", body).await;
            busy.set(false);
            match r {
                Ok(_) => {
                    // 색이 화면을 덮는 동안 기다렸다가 넘어간다.
                    gone.set(true);
                    if !js::calm() {
                        js::pause(520).await;
                    }
                    done.run(())
                }
                Err((_, m)) => wrong.set(m),
            }
        });
    };
    // 로그인도 하나의 절차다. 칸을 채울 때마다 토큰이 다음 자리로 간다.
    let at = Memo::new(move |_| match () {
        _ if busy.get() || gone.get() => 2,
        _ if id.with(|v| v.trim().is_empty()) => 0,
        _ if pw.with(|v| v.is_empty()) => 1,
        _ => 2,
    });
    let stop = move |i: usize| move || at.get() >= i;
    view! {
        <main class="login" class:gone=gone>
            <Backdrop />
            <form on:submit=submit>
                <h1 class="brand">"산다"</h1>
                <p>"그림으로 그린 절차가 "<br/>"살아 움직여요."</p>
                <div class="rail" class:shake=move || wrong.with(|w| !w.is_empty()) style=move || format!("--at:{}", at.get())>
                    <i class="token"></i>
                    <label class:done=stop(1)>"아이디"<input name="username" autocomplete="username" autofocus prop:value=move || id.get() on:input=move |e| { wrong.set(String::new()); id.set(event_target_value(&e)) } /></label>
                    <label class:done=stop(2)>"비밀번호"<input name="password" type="password" autocomplete="current-password" prop:value=move || pw.get() on:input=move |e| { wrong.set(String::new()); pw.set(event_target_value(&e)) } /></label>
                    <div><button class="b primary big" type="submit" prop:disabled=move || busy.get()>"로그인"{icon("right")}</button></div>
                </div>
                <p class="wrong" role="alert">{move || wrong.get()}</p>
            </form>
            <p class="nudge">"노드를 끌거나 눌러 보세요"</p>
        </main>
    }
}

// ───────────────────────── 목록 ─────────────────────────

/// 문서를 그림 하나로. 다른 그림과 섞이지 않게 data URI로 만든다.
fn picture(d: &Document, dark: bool, animated: bool) -> String {
    let scene = Scene::build(d);
    let plan = Plan::build(d, &scene, Scope::All);
    let shot = Shot { look: if dark { DARK } else { LIGHT }, scope: Scope::All, title: false, captions: false, numbers: None, ground: false };
    let p = Poster::new(d, &scene, &plan, &shot);
    let svg = if animated && plan.total > 0.0 { p.animated() } else { p.still(None) };
    format!("data:image/svg+xml,{}", String::from(js_sys::encode_uri_component(&svg)))
}

fn ago(t: i64) -> String {
    let s = (now_secs() - t).max(0);
    match s {
        0..60 => "방금".into(),
        60..3600 => format!("{}분 전", s / 60),
        3600..86400 => format!("{}시간 전", s / 3600),
        _ => format!("{}일 전", s / 86400),
    }
}

pub async fn load_home(home: RwSignal<Option<wire::Home>>) -> Result<(), Failure> {
    let r = call("GET", "/api/home", None).await?;
    let h = serde_json::from_str::<wire::Home>(&r).map_err(|e| (0, e.to_string()))?;
    if home.try_get_untracked().flatten().as_ref() != Some(&h) {
        home.try_set(Some(h));
    }
    Ok(())
}

/// 적는 대로 움직이는 그림이 되는 칸. 비어 있으면 스스로 예시를 적어 보인다.
#[component]
fn Composer(#[prop(into)] make: Callback<String>) -> impl IntoView {
    const DEMOS: [&str; 4] = [
        "손님 -> 계산대 -> 주방, 음료대 -> 손님",
        "신청 -> 팀장 -> 재무팀 -> 지급 / 신청 -> 총무팀",
        "바다 -> 구름 -> 산 -> 강 -> 바다",
        "브라우저 -> 서버 -> 데이터베이스 -> 서버 -> 브라우저",
    ];
    let text = RwSignal::new(String::new());
    let calm = js::calm();
    // 예시: (몇 번째, 몇 글자)
    let demo = RwSignal::new((0usize, if calm { usize::MAX } else { 0 }));
    if !calm {
        let timer = set_interval_with_handle(
            move || {
                if text.with_untracked(|t| t.is_empty()) {
                    demo.update(|(i, n)| {
                        *n += 1;
                        // 다 적고 나면 움직임을 볼 시간을 준다.
                        if *n > DEMOS[*i].chars().count() + 75 {
                            (*i, *n) = ((*i + 1) % DEMOS.len(), 0);
                        }
                    })
                }
            },
            std::time::Duration::from_millis(80),
        )
        .ok();
        on_cleanup(move || if let Some(t) = timer { t.clear() });
    }
    let typed = move || {
        let (i, n) = demo.get();
        DEMOS[i].chars().take(n).collect::<String>()
    };
    // 이름을 적는 도중에는 그림을 다시 그리지 않는다. 그릴 때마다 움직임이 처음부터 시작하기 때문이다.
    let settled = RwSignal::new(String::new());
    Effect::new(move |_| {
        let now = text.get();
        js::after(260, move || {
            if text.try_get_untracked().is_some_and(|t| t == now) && settled.try_get_untracked().is_some_and(|s| s != now) {
                settled.set(now);
            }
        });
    });
    let shown = Memo::new(move |_| {
        if text.with(|t| !t.is_empty()) && settled.with(|s| !s.is_empty()) {
            return quick(&settled.get());
        }
        let (i, n) = demo.get();
        let whole = DEMOS[i];
        if n >= whole.chars().count() {
            return quick(whole);
        }
        // 화살표나 쉼표까지 적은 이름만 그린다.
        let t = typed();
        let cut = t.rfind([' ']).map_or("", |c| &t[..c]);
        quick(cut.trim_end_matches([' ', '-', '>', ',', '/']))
    });
    let go = move || {
        let t = text.get_untracked();
        let d = quick(if t.trim().is_empty() { DEMOS[demo.get_untracked().0] } else { &t });
        make.run(script::write(&d));
    };
    view! {
        <section class="hero">
            <Backdrop dark=true doc=shown />
            <form on:submit=move |e: ev::SubmitEvent| { e.prevent_default(); go() }>
                <h2>"한 줄로 적으면"<br/>"바로 움직여요"</h2>
                <div class="line">
                    <input aria-label="절차를 한 줄로 적기" spellcheck="false" autocomplete="off" placeholder=typed prop:value=move || text.get() on:input=move |e| text.set(event_target_value(&e)) />
                    <button class="b primary" type="submit">"만들기"{icon("right")}</button>
                </div>
                <p><kbd>"->"</kbd>"다음으로 "<kbd>","</kbd>"동시에 "<kbd>"/"</kbd>"다른 절차"</p>
            </form>
        </section>
    }
}

/// 문서 하나씩 공유받은 것을 모아 보이는 자리. 진짜 작업공간은 아니다.
const GIVEN: &str = "@shared";

/// 문서 목록 화면. `home` 이 있으면 서버, 없으면 이 브라우저.
#[component]
pub fn Library(server: bool, home: RwSignal<Option<wire::Home>>, open_doc: Callback<String>, log_out: Callback<()>) -> impl IntoView {
    let ui = ui();
    let picked = RwSignal::new(js::load("sanda.space").unwrap_or_default());
    let local = RwSignal::new(if server { vec![] } else { local_list() });
    let space = Memo::new(move |_| {
        home.with(|h| {
            let h = h.as_ref()?;
            if picked.with(|p| p == GIVEN) && !h.shared.is_empty() {
                return Some(wire::Space { id: GIVEN.into(), name: "공유받은 문서".into(), role: wire::Role::Viewer, members: vec![], docs: h.shared.clone() });
            }
            let s = &h.spaces;
            s.iter().find(|s| s.id == picked.get()).or(s.first()).cloned()
        })
    });
    let shelf = move || match space.get_untracked() {
        Some(s) if server => Shelf::Space(s.id),
        _ => Shelf::Local,
    };
    let docs = Memo::new(move |_| if server { space.get().map(|s| s.docs).unwrap_or_default() } else { local.get() });
    let can_edit = move || !server || space.with(|s| s.as_ref().is_some_and(|s| s.role.can_edit()));
    let owner = move || space.with(|s| s.as_ref().is_some_and(|s| s.role == wire::Role::Owner));
    let sharing = RwSignal::new(false);
    let share = RwSignal::new(Shared::Space(String::new()));
    let given = move || space.with(|s| s.as_ref().is_some_and(|s| s.id == GIVEN));

    let refresh = move || {
        if picked.try_get_untracked().is_none() {
            return;
        }
        if !server {
            return local.set(local_list());
        }
        spawn_local(async move {
            if let Err((401, _)) = load_home(home).await {
                log_out.run(());
            }
        });
    };
    let act = move |method: &'static str, path: String, body: Option<String>, said: &'static str| {
        spawn_local(async move {
            match call(method, &path, body).await {
                Ok(_) if !said.is_empty() => ui.say(said),
                Ok(_) => {}
                Err((_, m)) => ui.say(m),
            }
            refresh();
        });
    };
    if server {
        refresh();
        // 방금 고친 문서는 서버가 곧(1초 안에) 저장하므로 한 번 더 본다.
        js::after(1300, refresh);
        // 다른 사람이 문서를 더하거나 나를 초대하면 곧 보이게 한다.
        let timer = set_interval_with_handle(refresh, std::time::Duration::from_secs(5)).ok();
        on_cleanup(move || if let Some(t) = timer { t.clear() });
    }

    let add = move |text: String| {
        let s = shelf();
        spawn_local(async move {
            match create(&s, text).await {
                Ok(id) => open_doc.run(id),
                Err((_, m)) => ui.say(m),
            }
        });
    };
    let import = move |f: web_sys::File| {
        spawn_local(async move {
            match js::read_text(&f).await.as_deref().and_then(from_file) {
                Some(t) => add(t),
                None => ui.say("산다 파일(.sanda)이나 산다에서 내보낸 HTML만 열 수 있어요"),
            }
        });
    };
    let new_space = move |_| {
        spawn_local(async move {
            match call("POST", "/api/spaces", json(&wire::Named { name: "새 작업공간".into() })).await {
                Ok(r) => {
                    if let Ok(c) = serde_json::from_str::<wire::Created>(&r) {
                        picked.set(c.id.clone());
                        js::save("sanda.space", &c.id);
                    }
                    refresh();
                }
                Err((_, m)) => ui.say(m),
            }
        });
    };
    let copy_to = move |id: String, to: Shelf, said: &'static str| {
        close_pops();
        spawn_local(async move {
            let r = match read_doc(server, &id).await {
                Ok(t) => {
                    // 복사본은 새로 쓸 양식이므로 앞사람의 진행 기록은 가져가지 않는다.
                    let mut d = script::parse(&t).0;
                    let text = if d.runs.is_empty() { t } else { d.runs.clear(); script::write(&d) };
                    create(&to, text).await
                }
                Err(e) => Err(e),
            };
            match r {
                Ok(_) => ui.say(said),
                Err((_, m)) => ui.say(m),
            }
            refresh();
        });
    };
    let save_file = move |id: String| {
        close_pops();
        spawn_local(async move {
            if let Ok(t) = read_doc(server, &id).await {
                let title = script::parse(&t).0.title;
                if let Ok(b) = js::blob(t.as_bytes(), "text/plain") {
                    let _ = js::download(b, &file_name(&title, "sanda")).await;
                }
            }
        });
    };
    let delete = move |d: wire::DocInfo| {
        close_pops();
        let id = d.id.clone();
        ui.ask.set(Some((format!("‘{}’ 문서를 지울까요? 되돌릴 수 없어요.", if d.title.is_empty() { "제목 없음" } else { &d.title }), Callback::new(move |_| {
            if server {
                act("DELETE", format!("/api/docs/{id}"), None, "지웠어요");
            } else {
                let mut l = kept();
                l.retain(|k| k.id != id);
                keep(&l);
                js::forget(&local_key(&id));
                refresh();
            }
        }))));
    };
    let mine = move || home.with(|h| h.as_ref().map(|h| h.me.clone()));
    let over = RwSignal::new(false);
    view! {
        <main class="library" class:dropping=over
            on:dragover=move |e: ev::DragEvent| { e.prevent_default(); over.set(true) }
            on:dragleave=move |_| over.set(false)
            on:drop=move |e: ev::DragEvent| {
                e.prevent_default();
                over.set(false);
                if let Some(f) = e.data_transfer().and_then(|d| d.files()).and_then(|f| f.get(0)) { import(f) }
            }>
            <aside class="nav">
                <h1 class="brand">"산다"</h1>
                <Show when=move || server fallback=|| view! { <p class="hint">"문서는 이 브라우저에만 저장돼요. 다른 곳에서 쓰려면 파일로 내려받으세요."</p> }>
                    <h2>"작업공간"</h2>
                    <ul>
                        {move || home.with(|h| h.as_ref().map(|h| h.spaces.clone())).unwrap_or_default().into_iter().map(|s| {
                            let id = s.id.clone();
                            let me = s.id.clone();
                            view! {
                                <li><button class:on=move || space.with(|x| x.as_ref().is_some_and(|x| x.id == me)) on:click=move |_| { picked.set(id.clone()); js::save("sanda.space", &id); }>
                                    <span>{s.name.clone()}</span>{(s.members.len() > 1).then(|| view! { <small>{format!("{}명", s.members.len())}</small> })}
                                </button></li>
                            }
                        }).collect_view()}
                        <Show when=move || home.with(|h| h.as_ref().is_some_and(|h| !h.shared.is_empty()))>
                            <li><button class:on=given on:click=move |_| { picked.set(GIVEN.into()); js::save("sanda.space", GIVEN); }>
                                <span>"공유받은 문서"</span><small>{move || home.with(|h| h.as_ref().map(|h| format!("{}개", h.shared.len())))}</small>
                            </button></li>
                        </Show>
                    </ul>
                    <button class="b" on:click=new_space>{icon("plus")}"작업공간 만들기"</button>
                </Show>
                <span class="grow"></span>
                <div class="row me">
                    {move || mine().map(|u| view! { <Avatar user=u /> })}
                    <span class="grow">{move || mine().map(|u| u.name)}</span>
                    <IconButton name="sun" tip="밝게 / 어둡게" on_click=move |_| ui.toggle_dark() />
                    <Show when=move || server><button class="link" on:click=move |_| log_out.run(())>"로그아웃"</button></Show>
                </div>
            </aside>
            <section class="shelf">
                <header>
                    {move || match (server, space.with(|s| s.as_ref().map(|s| s.id.clone())), owner()) {
                        (true, Some(id), true) => {
                            let name = Memo::new(move |_| space.get().map(|s| s.name).unwrap_or_default());
                            let draft = StoredValue::new(None::<String>);
                            view! { <Field class="space-name" label="작업공간 이름" value=name on_input=move |v: String| draft.set_value(Some(v))
                                on_done=move |_| if let Some(n) = draft.get_value() { draft.set_value(None); act("PUT", format!("/api/spaces/{id}"), json(&wire::Named { name: n }), "") } /> }.into_any()
                        }
                        (true, ..) => view! { <h2>{move || space.get().map(|s| s.name)}</h2> }.into_any(),
                        _ => view! { <h2>"내 문서"</h2> }.into_any(),
                    }}
                    <Show when=move || server && space.with(|s| s.is_some()) && !given()>
                        <span class="people">{move || space.get().map(|s| s.members.into_iter().take(6).map(|m| view! { <Avatar user=m.user /> }).collect_view())}</span>
                        <button class="b" on:click=move |_| { share.set(Shared::Space(space.get_untracked().map(|s| s.id).unwrap_or_default())); sharing.set(true) }>{icon("share")}"공유"</button>
                        <Pop glyph="more" label="" tip="작업공간 메뉴" button="ib">
                            {move || space.get().map(|s| if s.role == wire::Role::Owner {
                                view! { <button class="item danger" on:click=move |_| {
                                    close_pops();
                                    let path = format!("/api/spaces/{}", s.id);
                                    ui.ask.set(Some((format!("‘{}’ 작업공간과 그 안의 문서 {}개를 모두 지울까요? 되돌릴 수 없어요.", s.name, s.docs.len()), Callback::new(move |_| act("DELETE", path.clone(), None, "작업공간을 지웠어요")))));
                                }>"작업공간 지우기"</button> }.into_any()
                            } else {
                                view! { <button class="item danger" on:click=move |_| {
                                    close_pops();
                                    let Some(me) = mine() else { return };
                                    let path = format!("/api/spaces/{}/members/{}", s.id, me.id);
                                    ui.ask.set(Some((format!("‘{}’ 작업공간에서 나갈까요?", s.name), Callback::new(move |_| act("DELETE", path.clone(), None, "나왔어요")))));
                                }>"이 작업공간에서 나가기"</button> }.into_any()
                            })}
                        </Pop>
                    </Show>
                    <span class="grow"></span>
                    <Show when=can_edit fallback=move || view! { <span class="muted">{move || if given() { "다른 사람이 문서 하나씩 공유해 준 것들이에요" } else { "문서를 만들거나 지울 수 없는 작업공간이에요" }}</span> }>
                        <button class="b" on:click=move |_| js::pick_file(".sanda,.txt,.html", import)>{icon("file")}"파일 열기"</button>
                        <Pop label="예제로 시작" tip="예제를 새 문서로 만들기" button="b">
                            {examples::ALL.map(|e| view! { <button class="item two" on:click=move |_| { close_pops(); add(e.script.into()) }><b>{e.name}</b><small>{e.about}</small></button> }).collect_view()}
                        </Pop>
                        <button class="b primary" on:click=move |_| add(String::new())>{icon("plus")}"새 문서"</button>
                    </Show>
                </header>
                <Show when=can_edit><Composer make=add /></Show>
                <div class="cards">
                    <For each=move || docs.get() key=|d| (d.id.clone(), d.updated, d.title.clone()) children=move |d| {
                        let id = StoredValue::new(d.id.clone());
                        let info = StoredValue::new(d.clone());
                        let title = if d.title.is_empty() { "제목 없음".to_string() } else { d.title.clone() };
                        view! {
                            <article class="card">
                                <button class="open" aria-label=format!("{title} 열기") on:click=move |_| open_doc.run(id.get_value())><Thumb server id=d.id.clone() /></button>
                                <div class="row">
                                    <div class="grow"><h3>{title.clone()}</h3><small>{ago(d.updated)}{(!d.updated_by.is_empty()).then(|| format!(" · {}", d.updated_by))}</small></div>
                                    <Pop glyph="more" label="" tip="문서 메뉴" button="ib">
                                        <Show when=move || server && owner()><button class="item" on:click=move |_| { close_pops(); share.set(Shared::Doc(id.get_value())); sharing.set(true) }>"이 문서만 공유"</button></Show>
                                        <Show when=can_edit><button class="item" on:click=move |_| copy_to(id.get_value(), shelf(), "복제했어요")>"복제"</button></Show>
                                        {move || home.with(|h| h.as_ref().map(|h| h.spaces.iter().filter(|s| s.role.can_edit() && space.with(|x| x.as_ref().is_none_or(|x| x.id != s.id))).map(|s| {
                                            let to = Shelf::Space(s.id.clone());
                                            view! { <button class="item" on:click=move |_| copy_to(id.get_value(), to.clone(), "복사했어요")>{format!("‘{}’에 복사", s.name)}</button> }
                                        }).collect_view()))}
                                        <button class="item" on:click=move |_| save_file(id.get_value())>"파일로 내려받기"</button>
                                        <Show when=can_edit><button class="item danger" on:click=move |_| delete(info.get_value())>"지우기"</button></Show>
                                        <Show when=given><button class="item danger" on:click=move |_| {
                                            close_pops();
                                            let Some(me) = mine() else { return };
                                            let path = format!("/api/docs/{}/members/{}", id.get_value(), me.id);
                                            ui.ask.set(Some(("이 문서를 공유받은 목록에서 뺄까요? 다시 보려면 새로 공유받아야 해요.".into(), Callback::new(move |_| act("DELETE", path.clone(), None, "뺐어요")))));
                                        }>"목록에서 빼기"</button></Show>
                                    </Pop>
                                </div>
                            </article>
                        }
                    } />
                </div>
                <Show when=move || docs.with(|d| d.is_empty()) && (!server || home.with(|h| h.is_some()))>
                    <div class="empty"><h3>"아직 문서가 없어요"</h3><p>"새 문서를 만들거나, 산다 파일을 여기에 끌어다 놓으세요."</p></div>
                </Show>
            </section>
            <ShareDialog home target=share open=sharing />
        </main>
    }
}

#[component]
pub fn Avatar(user: wire::User) -> impl IntoView {
    let n = user.id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    // user1~10은 이름이 비슷하므로 끝의 숫자까지 보여 준다.
    let digits: String = user.name.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    let short = format!("{}{digits}", user.name.chars().next().unwrap_or('?'));
    view! { <span class="avatar" title=user.name.clone() style=format!("--c:{}", peer_color(n % 97))>{short}</span> }
}

#[component]
fn Thumb(server: bool, id: String) -> impl IntoView {
    let ui = ui();
    let doc = RwSignal::new(None::<Document>);
    let hover = RwSignal::new(false);
    spawn_local(async move {
        if let Ok(t) = read_doc(server, &id).await {
            doc.try_set(Some(script::parse(&t).0));
        }
    });
    // 첫 절차의 색이 그 문서의 색이 된다.
    let tint = move || doc.with(|d| d.as_ref().and_then(|d| d.procs.first()).map(|p| format!("--c:{}", ui.look().accent(p.color).hex())));
    let tilt = move |e: web_sys::PointerEvent| {
        let Some(t) = e.current_target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
        let r = t.get_bounding_client_rect();
        let s = web_sys::HtmlElement::style(&t);
        let part = |v: i32, a: f64, len: f64| ((v as f64 - a) / len.max(1.0) - 0.5).clamp(-0.5, 0.5);
        let _ = s.set_property("--x", &format!("{:.3}", part(e.client_x(), r.left(), r.width())));
        let _ = s.set_property("--y", &format!("{:.3}", part(e.client_y(), r.top(), r.height())));
    };
    view! {
        <span class="thumb" style=tint on:pointermove=tilt on:pointerenter=move |_| hover.set(true) on:pointerleave=move |_| hover.set(false)>
            {move || doc.with(|d| d.as_ref().map(|d| if d.nodes.is_empty() {
                view! { <i>"빈 문서"</i> }.into_any()
            } else {
                view! { <img alt="" draggable="false" src=picture(d, ui.dark.get(), hover.get()) /> }.into_any()
            }))}
        </span>
    }
}

/// 무엇을 공유하는가.
#[derive(Clone, PartialEq, Debug)]
pub enum Shared {
    Space(String),
    Doc(String),
}

const ROLES: [(&str, wire::Role); 3] = [("editor", wire::Role::Editor), ("checker", wire::Role::Checker), ("viewer", wire::Role::Viewer)];

#[component]
fn RolePick(value: wire::Role, #[prop(into)] on_pick: Callback<wire::Role>) -> impl IntoView {
    view! {
        <select aria-label="권한" on:change=move |e| {
            let v = event_target_value(&e);
            if let Some(r) = ROLES.iter().find(|r| r.0 == v) { on_pick.run(r.1) }
        }>
            {ROLES.map(|(id, r)| view! { <option value=id selected=r == value>{r.label()}</option> }).collect_view()}
        </select>
    }
}

/// 작업공간이나 문서 하나에 사람을 부르고 권한을 정한다. 사람은 아이디를 아는 때에만 찾을 수 있다.
#[component]
pub fn ShareDialog(home: RwSignal<Option<wire::Home>>, target: RwSignal<Shared>, open: RwSignal<bool>) -> impl IntoView {
    let ui = ui();
    // 문서일 때만 쓴다.
    let doc = RwSignal::new(None::<wire::DocShare>);
    let role = RwSignal::new(wire::Role::Editor);
    let who = RwSignal::new(String::new());
    let found = RwSignal::new(None::<wire::User>);
    let wrong = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let load = move || async move {
        let Some(at) = target.try_get_untracked() else { return };
        let done = match &at {
            Shared::Space(_) => load_home(home).await,
            Shared::Doc(id) => call("GET", &format!("/api/docs/{id}/members"), None).await.and_then(|r| {
                let share = serde_json::from_str(&r).map_err(|e| (0, e.to_string()))?;
                if target.try_get_untracked().as_ref() == Some(&at) {
                    doc.set(Some(share));
                }
                Ok(())
            }),
        };
        if let Err((_, m)) = done {
            ui.say(m);
        }
    };
    let clear = move || {
        who.set(String::new());
        found.set(None);
        wrong.set(String::new());
    };
    Effect::new(move |_| {
        if open.get() {
            clear();
            doc.set(None);
            role.set(wire::Role::Editor);
            spawn_local(load());
        }
    });
    let space = Memo::new(move |_| match target.get() {
        Shared::Space(id) => home.with(|h| h.as_ref()?.spaces.iter().find(|s| s.id == id).cloned()),
        _ => None,
    });
    let owner = Memo::new(move |_| space.with(|s| s.as_ref().is_some_and(|s| s.role == wire::Role::Owner)) || doc.with(|d| d.as_ref().is_some_and(|d| d.manage)));
    let members = Memo::new(move |_| space.get().map(|s| s.members).or(doc.get().map(|d| d.members)).unwrap_or_default());
    let act = move |method: &'static str, path: String, body: Option<String>| {
        let base = match target.get_untracked() {
            Shared::Space(id) => format!("/api/spaces/{id}/members"),
            Shared::Doc(id) => format!("/api/docs/{id}/members"),
        };
        spawn_local(async move {
            if let Err((_, m)) = call(method, &format!("{base}{path}"), body).await {
                ui.say(m);
            }
            load().await;
        });
    };
    let find = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let id = who.get_untracked().trim().to_string();
        if id.is_empty() {
            return wrong.set("함께할 사람의 아이디를 적어 주세요".into());
        }
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            let r = call("GET", &format!("/api/users/{}", String::from(js_sys::encode_uri_component(&id))), None).await;
            busy.try_set(false);
            // 기다리는 동안 다른 아이디를 적었으면 버린다.
            if who.try_get_untracked().is_none_or(|w| w.trim() != id) {
                return;
            }
            match r.and_then(|r| serde_json::from_str::<wire::User>(&r).map_err(|e| (0, e.to_string()))) {
                Ok(u) if members.with_untracked(|m| m.iter().any(|m| m.user.id == u.id)) => wrong.set(format!("{} 님은 이미 함께하고 있어요", u.name)),
                Ok(u) => found.set(Some(u)),
                Err((_, m)) => wrong.set(m),
            }
        });
    };
    let invite = move |_| {
        let Some(u) = found.get_untracked() else { return };
        act("POST", String::new(), json(&wire::Invite { user: u.id, role: role.get_untracked() }));
        ui.say(format!("{} 님과 함께해요", u.name));
        clear();
    };
    let about = move || match (space.get(), doc.get()) {
        (Some(s), _) => format!("‘{}’ 안의 모든 문서를 함께 봐요. 문서 하나만 보여 주려면 그 문서를 열어 공유하세요.", s.name),
        (_, Some(d)) if d.manage => format!("‘{}’ 문서만 함께 봐요. ‘{}’ 작업공간의 {}명은 이미 볼 수 있어요.", if d.title.is_empty() { "제목 없음" } else { &d.title }, d.space, d.space_people),
        (_, Some(d)) => format!("이 문서의 공유는 ‘{}’ 작업공간의 소유자만 바꿀 수 있어요.", d.space),
        _ => String::new(),
    };
    view! {
        <Dialog open title="공유" class="share">
            <p class="muted">{about}</p>
            <Show when=move || owner.get()>
                <form class="row invite" on:submit=find>
                    <input class="grow" aria-label="함께할 사람의 아이디" placeholder="함께할 사람의 아이디" autocomplete="off" autocapitalize="off" spellcheck="false"
                        prop:value=move || who.get() on:input=move |e| { who.set(event_target_value(&e)); found.set(None); wrong.set(String::new()) } />
                    <button class="b" type="submit" prop:disabled=move || busy.get()>"찾기"</button>
                </form>
                <p class="wrong" role="alert">{move || wrong.get()}</p>
                {move || found.get().map(|u| view! {
                    <div class="row found">
                        <Avatar user=u.clone() />
                        <span class="grow"><b>{u.name.clone()}</b><small>{u.id.clone()}</small></span>
                        <RolePick value=role.get_untracked() on_pick=move |r| role.set(r) />
                        <button class="b primary" on:click=invite>"초대"</button>
                    </div>
                })}
            </Show>
            <ul class="members">
                {move || members.get().into_iter().map(|m| {
                    let (a, b) = (m.user.id.clone(), m.user.id.clone());
                    let fixed = m.role == wire::Role::Owner || !owner.get();
                    view! {
                        <li><Avatar user=m.user.clone() /><span class="grow">{m.user.name.clone()}</span>
                            {if fixed { view! { <span class="muted">{m.role.label()}</span> }.into_any() } else { view! {
                                <RolePick value=m.role on_pick=move |role| act("POST", String::new(), json(&wire::Invite { user: a.clone(), role })) />
                                <button class="link danger" on:click=move |_| act("DELETE", format!("/{b}"), None)>"내보내기"</button>
                            }.into_any() }}
                        </li>
                    }
                }).collect_view()}
            </ul>
        </Dialog>
    }
}
