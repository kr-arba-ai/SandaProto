//! 첫 화면의 바탕: 커서에 반응하는 점들과, 끌고 튕기며 놀 수 있는 작은 절차 그림.

use crate::js;
use crate::state::ui;
use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use sanda_core::svg::{Look, DARK, LIGHT};
use sanda_core::{pt, Document, Pt, Rect, Rgb, Scene, PALETTE};
use wasm_bindgen::JsCast;
use web_sys::CanvasRenderingContext2d as Ctx;

const GAP: f32 = 30.0;
const REACH: f32 = 190.0;
/// (그림, 이름, 놓일 자리: 화면에 대한 비율)
const NODES: [(&str, &str, f32, f32); 6] = [
    ("🙋", "손님", 0.44, 0.30),
    ("🧾", "계산대", 0.60, 0.20),
    ("🧑‍🍳", "주방", 0.78, 0.33),
    ("☕", "바리스타", 0.62, 0.55),
    ("📦", "창고", 0.90, 0.62),
    ("🛎️", "픽업", 0.72, 0.80),
];
/// (색, 지나는 노드, 한 바퀴 도는 초)
const ROUTES: [(usize, &[usize], f32); 3] = [(0, &[0, 1, 2, 5], 9.0), (1, &[1, 3, 5, 0], 11.0), (2, &[4, 2, 3], 8.0)];

struct Body {
    glyph: &'static str,
    name: String,
    /// 카드의 반 너비와 반 높이
    half: Pt,
    home: Pt,
    p: Pt,
    v: Pt,
    /// 0에서 1로 자라며 나타난다.
    age: f32,
}

/// 절차 하나가 다니는 길. 단계마다 동시에 가는 구간이 여럿일 수 있다.
struct Way {
    color: Rgb,
    steps: Vec<Vec<(usize, usize)>>,
    secs: f32,
}

struct Ring {
    at: Pt,
    age: f32,
    color: Rgb,
}

/// 눌렀을 때 더 달리는 토큰. 끝까지 가면 사라진다.
struct Runner {
    route: usize,
    at: f32,
}

struct World {
    size: Pt,
    ratio: f32,
    bodies: Vec<Body>,
    ways: Vec<Way>,
    /// 문서를 그릴 때 카드와 선이 작아지는 비율
    scale: f32,
    /// 한 길에 도는 토큰 수
    tokens: usize,
    mouse: Option<Pt>,
    held: Option<(usize, Pt, Pt)>,
    rings: Vec<Ring>,
    runners: Vec<Runner>,
    time: f32,
    last: f64,
    calm: bool,
}

impl World {
    fn home(&self, i: usize) -> Pt {
        let float = if self.calm { 0.0 } else { 6.0 * self.scale };
        let t = self.time * 0.7 + i as f32 * 1.9;
        self.bodies[i].home + pt(t.sin() * float, (t * 1.3).cos() * float)
    }

    fn hit(&self, p: Pt) -> Option<usize> {
        self.bodies.iter().rposition(|b| (b.p.x - p.x).abs() < b.half.x && (b.p.y - p.y).abs() < b.half.y)
    }

    /// 로그인 화면의 카페.
    fn cafe(&mut self) {
        let from = pt(self.size.x * 0.68, self.size.y * 0.48);
        let fresh = self.bodies.is_empty();
        for (i, (glyph, name, x, y)) in NODES.into_iter().enumerate() {
            let home = pt(self.size.x * x, self.size.y * y);
            if fresh {
                // 처음에는 한곳에서 퍼져 나온다.
                let p = if self.calm { home } else { from };
                self.bodies.push(Body { glyph, name: name.into(), half: pt(58.0, 50.0), home, p, v: Pt::default(), age: 1.0 });
            }
            self.bodies[i].home = home;
        }
        self.ways = ROUTES
            .iter()
            .map(|(c, stops, secs)| Way { color: PALETTE[*c].2, steps: stops.windows(2).map(|w| vec![(w[0], w[1])]).collect(), secs: *secs })
            .collect();
    }

    /// 문서를 오른쪽(좁으면 아래쪽)에 편다. 이미 있던 이름은 있던 자리에서 새 자리로 흘러간다.
    fn lay(&mut self, d: &Document) {
        let wide = self.size.x > 760.0;
        let (min, max) = if wide {
            (pt(self.size.x * 0.46 + 40.0, 44.0), pt(self.size.x - 44.0, self.size.y - 44.0))
        } else {
            (pt(24.0, self.size.y - 220.0), pt(self.size.x - 24.0, self.size.y - 24.0))
        };
        let scene = Scene::build(d);
        let mut b = Rect { min: pt(f32::MAX, f32::MAX), max: pt(f32::MIN, f32::MIN) };
        for n in &scene.nodes {
            let r = n.rect();
            b.min = pt(b.min.x.min(r.min.x), b.min.y.min(r.min.y));
            b.max = pt(b.max.x.max(r.max.x), b.max.y.max(r.max.y));
        }
        let room = max - min;
        let k = (room.x / b.w().max(1.0)).min(room.y / b.h().max(1.0)).clamp(0.2, 1.25);
        let mid = (min + max) * 0.5;
        let old = std::mem::take(&mut self.bodies);
        let from = |name: &str| old.iter().find(|o| o.name == name);
        self.bodies = d
            .nodes
            .iter()
            .zip(&scene.nodes)
            .map(|(n, at)| {
                let home = mid + (at.c - b.center()) * k;
                let half = pt(at.rect().w() / 2.0 + 4.0, 29.0) * k;
                let (p, v, age) = from(&n.label).map_or((home, Pt::default(), if self.calm { 1.0 } else { 0.0 }), |o| (o.p, o.v, o.age));
                Body { glyph: "", name: n.label.clone(), half, home, p, v, age }
            })
            .collect();
        self.scale = k;
        self.tokens = 1;
        self.held = None;
        self.runners.clear();
        self.ways = d
            .procs
            .iter()
            .map(|p| Way {
                color: p.color,
                steps: p.steps.iter().map(|s| s.legs().iter().filter_map(|(a, b)| Some((d.index(a)?, d.index(b)?))).filter(|(a, b)| a != b).collect::<Vec<_>>()).filter(|l| !l.is_empty()).collect(),
                secs: p.steps.len() as f32 * 1.7,
            })
            .filter(|w: &Way| !w.steps.is_empty())
            .collect();
    }

    /// 60분의 1초만큼 나아간다.
    fn step(&mut self) {
        const DT: f32 = 1.0 / 60.0;
        self.time += DT;
        let homes: Vec<Pt> = (0..self.bodies.len()).map(|i| self.home(i)).collect();
        let off: Vec<Pt> = self.bodies.iter().zip(&homes).map(|(b, h)| b.p - *h).collect();
        for i in 0..self.bodies.len() {
            // 이어진 노드가 끌려가면 조금 따라간다.
            let mut pull = Pt::default();
            for (a, b) in self.ways.iter().flat_map(|w| w.steps.iter().flatten()) {
                let other = if *a == i { *b } else if *b == i { *a } else { continue };
                pull = pull + off[other] * 0.012;
            }
            let b = &mut self.bodies[i];
            b.age = (b.age + DT * 2.6).min(1.0);
            match (self.held, self.mouse) {
                (Some((h, grip, _)), Some(m)) if h == i => {
                    let to = m + grip;
                    b.v = (to - b.p) * 0.35;
                    b.p = b.p + b.v;
                }
                _ => {
                    b.v = (b.v + off[i] * -0.045 + pull) * 0.87;
                    b.p = b.p + b.v;
                }
            }
        }
        self.rings.iter_mut().for_each(|r| r.age += DT / 0.8);
        self.rings.retain(|r| r.age < 1.0);
        self.runners.iter_mut().for_each(|r| r.at += DT / 2.6);
        self.runners.retain(|r| r.at < 1.0);
    }

    /// 두 노드를 잇는 곡선. 길마다 조금씩 비켜 놓는다.
    fn curve(&self, way: usize, (from, to): (usize, usize)) -> [Pt; 4] {
        let side = (way as f32 - (self.ways.len() as f32 - 1.0) / 2.0) * 15.0 * self.scale;
        let lane = pt(0.0, side.clamp(-24.0, 24.0));
        let (a, b) = (self.bodies[from].p + lane, self.bodies[to].p + lane);
        let d = b - a;
        if d.x < 0.0 && d.y.abs() < d.x.abs() * 0.35 {
            // 되돌아가는 길은 아래로 휘어 오던 길과 겹치지 않는다.
            let dip = pt(0.0, (d.x.abs() * 0.45).min(120.0));
            [a, a + pt(d.x * 0.15, 0.0) + dip, b - pt(d.x * 0.15, 0.0) + dip, b]
        } else if d.x.abs() > d.y.abs() * 0.8 {
            [a, a + pt(d.x * 0.5, 0.0), b - pt(d.x * 0.5, 0.0), b]
        } else {
            [a, a + pt(0.0, d.y * 0.5), b - pt(0.0, d.y * 0.5), b]
        }
    }

    fn draw(&self, c: &Ctx, look: &Look) {
        let f = |v: f32| v as f64;
        let _ = c.set_transform(f(self.ratio), 0.0, 0.0, f(self.ratio), 0.0, 0.0);
        c.clear_rect(0.0, 0.0, f(self.size.x), f(self.size.y));
        self.dots(c, look);
        if self.bodies.is_empty() {
            return;
        }
        let k = self.scale.clamp(0.5, 1.0);
        let paths: Vec<Vec<Vec<[Pt; 4]>>> =
            self.ways.iter().enumerate().map(|(i, w)| w.steps.iter().map(|s| s.iter().map(|l| self.curve(i, *l)).collect()).collect()).collect();
        c.set_line_cap("round");
        for (w, path) in self.ways.iter().zip(&paths) {
            c.set_line_width(f(11.0 * k));
            c.set_stroke_style_str(&look.accent(w.color).hex());
            c.begin_path();
            for q in path.iter().flatten() {
                c.move_to(f(q[0].x), f(q[0].y));
                c.bezier_curve_to(f(q[1].x), f(q[1].y), f(q[2].x), f(q[2].y), f(q[3].x), f(q[3].y));
            }
            c.stroke();
        }
        let token = |way: usize, at: f32, size: f32| {
            let path = &paths[way];
            // 정거장마다 잠깐 머문다.
            let x = at.clamp(0.0, 0.9999) * path.len() as f32;
            let s = ((x.fract() - 0.16) / 0.68).clamp(0.0, 1.0);
            let s = s * s * (3.0 - 2.0 * s);
            let u = 1.0 - s;
            for q in &path[x as usize] {
                let p = q[0] * (u * u * u) + q[1] * (3.0 * u * u * s) + q[2] * (3.0 * u * s * s) + q[3] * (s * s * s);
                c.begin_path();
                let _ = c.arc(f(p.x), f(p.y), f(size * k), 0.0, std::f64::consts::TAU);
                c.set_fill_style_str("#ffffff");
                c.fill();
                c.set_line_width(f(5.0 * k));
                c.set_stroke_style_str(&look.accent(self.ways[way].color).hex());
                c.stroke();
            }
        };
        for (i, w) in self.ways.iter().enumerate() {
            for n in 0..self.tokens {
                let shift = if self.tokens > 1 { i as f32 * 0.23 } else { 0.0 };
                token(i, (self.time / w.secs + n as f32 / self.tokens as f32 + shift).fract(), 9.5);
            }
        }
        self.runners.iter().filter(|x| x.route < self.ways.len()).for_each(|x| token(x.route, x.at, 13.0));
        for r in &self.rings {
            c.set_global_alpha(f(1.0 - r.age));
            c.set_line_width(f(6.0 * (1.0 - r.age) + 1.0));
            c.set_stroke_style_str(&r.color.hex());
            c.begin_path();
            let _ = c.arc(f(r.at.x), f(r.at.y), f(50.0 + 130.0 * (1.0 - (1.0 - r.age).powi(3))), 0.0, std::f64::consts::TAU);
            c.stroke();
            c.set_global_alpha(1.0);
        }
        for (i, b) in self.bodies.iter().enumerate() {
            self.card(c, look, i, b);
        }
    }

    fn card(&self, c: &Ctx, look: &Look, i: usize, b: &Body) {
        let f = |v: f32| v as f64;
        let glyph = b.glyph;
        let held = self.held.is_some_and(|h| h.0 == i);
        let near = self.held.is_none() && self.mouse.and_then(|m| self.hit(m)) == Some(i);
        let k = if held { 1.1 } else if near { 1.05 } else { 1.0 };
        // 튕기듯 자라며 나타난다.
        let k = k * (1.0 + 2.2 * (b.age - 1.0).powi(3) + 1.2 * (b.age - 1.0).powi(2)).max(0.0);
        c.save();
        let _ = c.translate(f(b.p.x), f(b.p.y));
        // 빨리 끌수록 끌리는 쪽으로 기운다.
        let _ = c.rotate(f((b.v.x * 0.012).clamp(-0.22, 0.22)));
        let _ = c.scale(f(k), f(k));
        let (w, h) = (f(b.half.x), f(b.half.y));
        let r = if glyph.is_empty() { 18.0 * f(self.scale) } else { 24.0 };
        c.begin_path();
        c.move_to(-w + r, -h);
        for (x1, y1, x2, y2) in [(w, -h, w, h), (w, h, -w, h), (-w, h, -w, -h), (-w, -h, w, -h)] {
            let _ = c.arc_to(x1, y1, x2, y2, r);
        }
        c.close_path();
        c.set_shadow_color(if look.dark { "#000000aa" } else { "#10131a33" });
        c.set_shadow_blur(if held { 44.0 } else { 22.0 });
        c.set_shadow_offset_y(if held { 22.0 } else { 9.0 });
        // 어두운 띠 위의 카드는 밝게 띄운다.
        let (paper, ink) = if glyph.is_empty() { (LIGHT.panel, LIGHT.ink) } else { (look.panel, look.ink) };
        c.set_fill_style_str(&paper.hex());
        c.fill();
        c.set_shadow_color("transparent");
        c.set_text_align("center");
        c.set_fill_style_str(&ink.hex());
        if glyph.is_empty() {
            c.set_font(&format!("700 {}px {}", 17.0 * self.scale, sanda_core::svg::FONT));
            let _ = c.fill_text(&b.name, 0.0, f(6.0 * self.scale));
        } else {
            c.set_font(&format!("36px {}", sanda_core::svg::FONT));
            let _ = c.fill_text(glyph, 0.0, 8.0);
            c.set_font(&format!("700 15px {}", sanda_core::svg::FONT));
            let _ = c.fill_text(&b.name, 0.0, 34.0);
        }
        c.restore();
    }

    fn dots(&self, c: &Ctx, look: &Look) {
        let idle = look.border.hex();
        c.set_fill_style_str(&idle);
        let mut lit = vec![];
        let (nx, ny) = ((self.size.x / GAP) as i32 + 1, (self.size.y / GAP) as i32 + 1);
        for iy in 0..=ny {
            for ix in 0..=nx {
                let p = pt(ix as f32 * GAP, iy as f32 * GAP);
                let near = self.mouse.map_or(0.0, |m| 1.0 - m.dist(p) / REACH);
                if near > 0.0 {
                    lit.push((p, near, ((ix + iy).rem_euclid(3)) as usize));
                } else {
                    c.fill_rect((p.x - 1.0) as f64, (p.y - 1.0) as f64, 2.0, 2.0);
                }
            }
        }
        let Some(m) = self.mouse else { return };
        for (p, near, i) in lit {
            let away = p - m;
            let q = p + away * (near * near * 26.0 / away.len().max(1.0));
            c.set_fill_style_str(&look.border.mix(look.accent(PALETTE[i].2), near.sqrt()).hex());
            c.begin_path();
            let _ = c.arc(q.x as f64, q.y as f64, (1.2 + near * near * 5.5) as f64, 0.0, std::f64::consts::TAU);
            c.fill();
        }
    }
}

/// 바탕 그림판. `doc` 을 주면 그 문서의 절차가, 주지 않으면 카페가 놓인다. 어느 쪽이든 끌고 누를 수 있다.
#[component]
pub fn Backdrop(#[prop(optional, into)] doc: Option<Signal<Document>>, #[prop(optional)] dark: bool) -> impl IntoView {
    let ui = ui();
    let root = NodeRef::<html::Canvas>::new();
    let world = StoredValue::new_local(World {
        size: pt(0.0, 0.0),
        ratio: 1.0,
        bodies: vec![],
        ways: vec![],
        scale: 1.0,
        tokens: 2,
        mouse: None,
        held: None,
        rings: vec![],
        runners: vec![],
        time: 2.0,
        last: 0.0,
        calm: js::calm(),
    });
    let place = move |e: &web_sys::PointerEvent| {
        let r = root.try_get_untracked().flatten()?.get_bounding_client_rect();
        Some(pt(e.client_x() as f32 - r.left() as f32, e.client_y() as f32 - r.top() as f32))
    };
    // 글과 단추 위를 지날 때도 점이 따라오게 창 전체에서 듣는다.
    let moved = window_event_listener(ev::pointermove, move |e| {
        if let Some(p) = place(&e) {
            world.update_value(|w| w.mouse = Some(p));
        }
    });
    let gone = window_event_listener(ev::pointerup, move |e| {
        world.update_value(|w| {
            // 끌지 않고 누르기만 했으면 그 노드를 지나는 노선에 토큰을 보낸다.
            if let Some((i, _, from)) = w.held.take() {
                if w.mouse.is_some_and(|m| m.dist(from) < 6.0) {
                    let at = w.bodies[i].p;
                    for r in 0..w.ways.len() {
                        let way = &w.ways[r];
                        let n = way.steps.len();
                        let leaves = way.steps.iter().position(|s| s.iter().any(|l| l.0 == i));
                        let ends = way.steps.iter().any(|s| s.iter().any(|l| l.1 == i));
                        if leaves.is_none() && !ends {
                            continue;
                        }
                        w.rings.push(Ring { at, age: r as f32 * 0.12, color: way.color });
                        w.runners.push(Runner { route: r, at: leaves.unwrap_or(0) as f32 / n as f32 });
                    }
                }
            }
            if e.pointer_type() != "mouse" {
                w.mouse = None;
            }
        })
    });
    let left = window_event_listener(ev::blur, move |_| world.update_value(|w| (w.mouse, w.held) = (None, None)));
    on_cleanup(move || {
        moved.remove();
        gone.remove();
        left.remove();
    });

    fn turn(root: NodeRef<html::Canvas>, world: StoredValue<World, LocalStorage>, look: impl Fn() -> Look + Copy + 'static, doc: Option<Signal<Document>>) {
        let Some(e) = root.try_get_untracked().flatten() else { return };
        let drawn = world.try_update_value(|w| {
            let size = pt(e.client_width() as f32, e.client_height() as f32);
            let ratio = js::window().device_pixel_ratio().clamp(1.0, 2.0) as f32;
            if size != w.size || ratio != w.ratio {
                (w.size, w.ratio) = (size, ratio);
                e.set_width((size.x * ratio) as u32);
                e.set_height((size.y * ratio) as u32);
                if let Some(d) = doc.and_then(|d| d.try_get_untracked()) {
                    w.lay(&d);
                } else if size.x > 900.0 && size.y > 520.0 {
                    w.cafe();
                } else {
                    w.bodies.clear();
                    w.ways.clear();
                    w.runners.clear();
                }
            }
            let now = js::now();
            let steps = if w.last == 0.0 { 1.0 } else { ((now - w.last) / (1000.0 / 60.0)).round().clamp(0.0, 4.0) };
            if steps > 0.0 {
                w.last = now;
            }
            let time = w.time;
            (0..steps as usize).for_each(|_| w.step());
            if w.calm {
                w.time = time;
            }
            if let Some(c) = e.get_context("2d").ok().flatten() {
                w.draw(c.unchecked_ref::<Ctx>(), &look());
            }
        });
        if drawn.is_some() {
            request_animation_frame(move || turn(root, world, look, doc));
        }
    }
    Effect::new(move |_| {
        if root.get().is_some() {
            let look = move || if dark || ui.dark.try_get_untracked().unwrap_or(false) { DARK } else { LIGHT };
            request_animation_frame(move || turn(root, world, look, doc));
        }
    });
    if let Some(doc) = doc {
        Effect::new(move |_| doc.with(|d| world.update_value(|w| if w.size.x > 0.0 { w.lay(d) })));
    }
    let hot = RwSignal::new("");
    view! {
        <canvas class="backdrop" aria-hidden="true" node_ref=root style:cursor=move || hot.get()
            on:pointerdown=move |e| {
                let Some(p) = place(&e) else { return };
                world.update_value(|w| {
                    w.mouse = Some(p);
                    if let Some(i) = w.hit(p) {
                        w.held = Some((i, w.bodies[i].p - p, p));
                        hot.set("grabbing");
                    }
                });
                if world.with_value(|w| w.held.is_some()) {
                    e.prevent_default();
                    if let Some(c) = root.get_untracked() { let _ = c.set_pointer_capture(e.pointer_id()); }
                }
            }
            on:pointermove=move |e| if let Some(p) = place(&e) {
                let now = world.with_value(|w| if w.held.is_some() { "grabbing" } else if w.hit(p).is_some() { "grab" } else { "" });
                if hot.get_untracked() != now { hot.set(now) }
            }
            on:pointerup=move |_| hot.set("grab")></canvas>
    }
}
