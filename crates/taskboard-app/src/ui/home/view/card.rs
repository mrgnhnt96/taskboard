//! An agent waiting's card: its head (fold, where it's from, title, age, terminal, Later, ⋯) and,
//! open, its question in full with the answers as a numbered table.
use super::*;

/// The few line icons the cards draw, on a 24-unit grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ico {
    /// A terminal window with its prompt.
    Term,
    /// Three dots.
    More,
    /// An arrow out to the right: this answer sends at once.
    Send,
    /// A check, on a filled box.
    Check,
    /// A check in a ring: nothing waits.
    Clear,
}

/// An [`Ico`] `size` px square in `color`.
pub(super) fn ico(kind: Ico, size: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let k = b.size.width.as_f32() / 24.;
            let o = b.origin;
            let u = move |x: f32, y: f32| point(o.x + px(x * k), o.y + px(y * k));
            let line = |pts: &[(f32, f32)], w: f32, window: &mut Window| {
                let mut p = PathBuilder::stroke(px(w * k));
                p.move_to(u(pts[0].0, pts[0].1));
                for (x, y) in &pts[1..] {
                    p.line_to(u(*x, *y));
                }
                if let Ok(p) = p.build() {
                    window.paint_path(p, color);
                }
            };
            let disc = |c: (f32, f32), r: f32, window: &mut Window| {
                let mut p = PathBuilder::fill();
                p.move_to(u(c.0 + r, c.1));
                for i in 1..=16 {
                    let a = std::f32::consts::TAU * i as f32 / 16.;
                    p.line_to(u(c.0 + r * a.cos(), c.1 + r * a.sin()));
                }
                p.close();
                if let Ok(p) = p.build() {
                    window.paint_path(p, color);
                }
            };
            match kind {
                Ico::Term => {
                    line(&[(3., 5.), (21., 5.), (21., 19.), (3., 19.), (3., 5.)], 1.8, window);
                    line(&[(7., 10.), (10., 12.5), (7., 15.)], 1.8, window);
                    line(&[(12., 15.), (17., 15.)], 1.8, window);
                }
                Ico::More => {
                    for x in [5.5, 12., 18.5] {
                        disc((x, 12.), 1.8, window);
                    }
                }
                Ico::Send => {
                    line(&[(5., 12.), (19., 12.)], 2., window);
                    line(&[(13., 6.), (19., 12.), (13., 18.)], 2., window);
                }
                Ico::Check => line(&[(5.5, 12.5), (10., 17.), (18.5, 7.5)], 2.6, window),
                Ico::Clear => {
                    let ring: Vec<(f32, f32)> = (0..=32).map(|i| i as f32 * std::f32::consts::TAU / 32.).map(|a| (12. + 9. * a.cos(), 12. + 9. * a.sin())).collect();
                    line(&ring, 2., window);
                    line(&[(8., 12.5), (11., 15.5), (16.5, 9.)], 2., window);
                }
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/// A square icon button, 28px: muted, darker on hover. `label` is what a screen reader says.
pub(super) fn icon_button(t: &Theme, id: impl Into<ElementId>, kind: Ico, label: impl Into<SharedString>) -> Stateful<Div> {
    let (hover, down, text) = (t.hover_overlay, t.border, t.text);
    crate::ui::focus::stop(t, div().id(id))
        .node(Role::Button, label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.))
        .rounded(px(radius::CONTROL))
        .text_color(t.muted)
        .cursor_pointer()
        .hover(move |s| s.bg(hover).text_color(text))
        .active(move |s| s.bg(down))
        .child(ico(kind, 16., t.muted))
}

/// The terminal a card opens: its own button when that's the terminal, otherwise its task's.
pub(super) fn term_act(a: &Ask) -> Option<Act> {
    match &a.act {
        Some(act @ (Act::Focus(_) | Act::AskAgain(_))) => Some(act.clone()),
        _ => body_focus(a).filter(|_| a.task.is_some()),
    }
}

/// The card answers from its table: an agent's question with options, or an alert's suggested answers.
pub(super) fn has_choices(a: &Ask) -> bool {
    a.answer && !a.human && !approves(a) && (a.asks.iter().any(|q| q.options.iter().any(|(l, _)| !l.is_empty())) || !a.actions.is_empty())
}

/// What the buttons under a card offer besides the terminal, which has its own place.
pub(super) fn extras(a: &Ask, term: Option<&Act>) -> Vec<(String, Do)> {
    groups::finish_vm(a).into_iter().filter(|(_, d)| !matches!(d, Do::Act(x) if Some(x) == term)).collect()
}

/// Waiting this long reads as old: its age turns the Needs you color.
pub(super) fn is_old(at: &str) -> bool {
    chrono::DateTime::parse_from_rfc3339(at).is_ok_and(|t| chrono::Utc::now().signed_duration_since(t).num_hours() >= 8)
}

/// One line of what a shut card asks.
fn peek(a: &Ask) -> String {
    let text = if a.text.is_empty() || a.text == a.title {
        a.asks.iter().map(|q| q.question.as_str()).filter(|q| !q.is_empty()).collect::<Vec<_>>().join(" ")
    } else {
        a.text.clone()
    };
    text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_string()
}

/// "webapp · Checkout redesign" above a title: where it's from, the goal in its color.
pub(super) fn above(t: &Theme, project: &str, goal: Option<&str>) -> Option<Div> {
    let goal = goal.filter(|g| !g.is_empty());
    if project.is_empty() && goal.is_none() {
        return None;
    }
    let sep = !project.is_empty() && goal.is_some();
    Some(
        div()
            .flex()
            .flex_wrap()
            .text_size(px(size::META))
            .text_color(t.muted)
            .when(!project.is_empty(), |d| d.child(project.to_string()))
            .when(sep, |d| d.child("\u{a0}·\u{a0}"))
            .when_some(goal, |d, g| d.child(div().text_color(t.goal).child(g.to_string()))),
    )
}

/// The fold button at the start of a card or row: a chevron, right shut and down open.
pub(super) fn fold_button(t: &Theme, key: &str, open: bool, note: bool, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let k = key.to_string();
    let hover = t.hover_overlay;
    crate::ui::focus::stop(t, div().id(SharedString::from(format!("home-fold-{key}"))))
        .node(Role::Button, if open { "Fold" } else { "Unfold" })
        .aria_expanded(open)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(height::SMALL))
        .rounded(px(radius::INNER))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |m, _, window, cx| {
            cx.stop_propagation();
            m.home.cursor = Some(k.clone());
            open_head(m, k.clone(), note, window, cx);
        }))
        .child(chevron(open, t.muted))
}

/// A thin accent bar down a card's or row's left edge: the one ↑ and ↓ are on.
pub(super) fn mark_bar(t: &Theme) -> Div {
    div().absolute().top_0().bottom_0().left_0().w(px(3.)).bg(t.accent)
}

/// What a card is drawn with.
pub(super) struct Card {
    pub nested: bool,
    pub open: bool,
    pub marked: bool,
    pub paused: bool,
}

/// An agent waiting's card.
pub(super) fn ask_card(m: &mut MainWindow, t: &Theme, a: &Ask, c: Card, window: &mut Window, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let key = a.key();
    let group = SharedString::from(format!("q-{key}"));
    let term = term_act(a);
    let choices = has_choices(a);
    let opens = has_body(a);
    let note = a.human || approves(a);
    let reveal = |d: Stateful<Div>| if c.marked { d } else { d.invisible().group_hover(group.clone(), |s| s.visible()) };

    let fold = if opens { fold_button(t, &key, c.open, note, cx).into_any_element() } else { div().flex_none().size(px(height::SMALL)).into_any_element() };
    let title = div()
        .id(SharedString::from(format!("home-title-{key}")))
        .min_w_0()
        .text_size(px(size::CARD_TITLE))
        .line_height(relative(1.3))
        .font_weight(FontWeight::BOLD)
        .text_color(t.text)
        .child(a.title.clone())
        .when_some(link_of(a), |d, act| {
            crate::ui::focus::stop(t, d).cursor_pointer().hover(|s| s.underline()).on_click(cx.listener(move |m, _, _, cx| {
                cx.stop_propagation();
                run_act(m, &act, cx);
            }))
        });
    let shut_peek = (!c.open).then(|| peek(a)).filter(|p| !p.is_empty());
    let words = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(160.))
        .gap(px(2.))
        .pt(px(2.))
        .when(!c.nested, |d| d.children(above(t, &a.project, a.goal.as_ref().map(|(_, n)| n.as_str()))))
        .child(title)
        .children(shut_peek.map(|p| div().text_size(px(size::BODY)).text_color(t.muted).truncate().child(p)));

    let age = div()
        .flex_none()
        .min_w(px(32.))
        .flex()
        .justify_end()
        .text_size(px(size::META))
        .text_color(if is_old(&a.at) { t.warn_fg } else { t.muted })
        .child(a.time.clone());
    let term_btn = term.clone().filter(|_| choices).map(|act| {
        let b = icon_button(t, ask_id(a, "term"), Ico::Term, act.label()).tooltip(kit::tip(format!("{} (T)", act.label())));
        let b = if c.paused { kit::disabled(b) } else { b.on_click(cx.listener(move |m, _, _, cx| {
            cx.stop_propagation();
            run_act(m, &act, cx);
        })) };
        reveal(b)
    });
    let later = a.snooze.then(|| {
        let b = if c.paused { kit::disabled(ghost(t, SharedString::from(format!("{LATER_MENU}{key}")), "Later ▾")) } else { menu_btn(t, &key, LATER_MENU, "Later ▾", true, cx) };
        reveal(b)
    });
    let more = more_btn(t, &key, cx);
    let tail = div().flex_none().flex().items_center().gap(px(space::S1)).child(age).children(term_btn).children(later).child(more);

    let head = div().flex().flex_wrap().items_start().gap(px(space::S2)).pt(px(space::S3)).pr(px(space::S3)).pl(px(space::S2)).when(!c.open || !opens, |d| d.pb(px(space::S3))).child(fold).child(words).child(tail);

    let body = (c.open && opens).then(|| {
        let frame = div().flex().flex_col().gap(px(space::S3)).pt(px(space::S2)).pr(px(space::S4)).pb(px(space::S4)).pl(px(40.));
        let frame = if a.answer && !note { question(t, a, frame, c.paused, cx) } else { body(m, t, a, frame, window, cx) };
        let foot: Vec<AnyElement> = term
            .clone()
            .filter(|_| !choices && !note)
            .map(|act| {
                let b = kit::btn_primary(t, ask_id(a, "focus"), act.label()).child(ico(Ico::Term, 14., t.on_accent));
                let b = if c.paused { kit::disabled(b) } else { b.on_click(cx.listener(move |m, _, _, cx| run_act(m, &act, cx))) };
                b.into_any_element()
            })
            .into_iter()
            .chain(extras(a, term.as_ref()).into_iter().enumerate().map(|(n, (label, act))| {
                let off = (c.paused && posts(&act)) || note && matches!(act, Do::Done(_));
                do_btn(t, &key, n, label, act, off, false, cx).into_any_element()
            }))
            .collect();
        // A to-do and a design approval keep their own buttons in their forms.
        let foot = if note { vec![] } else { foot };
        frame.when(!foot.is_empty(), |d| d.child(div().flex().flex_wrap().items_center().gap(px(space::S2)).children(foot)))
    });

    let k = key.clone();
    div()
        .id(SharedString::from(format!("home-card-{key}")))
        .node(Role::ListItem, a.title.clone())
        .aria_expanded(c.open)
        .group(group.clone())
        .relative()
        .flex()
        .flex_col()
        .rounded(px(radius::CONTAINER))
        .border_1()
        .border_color(if c.marked { t.border_2 } else { t.border })
        .bg(t.card)
        .overflow_hidden()
        .debug_selector(|| "needs-you.queue.agents-waiting.row".into())
        .on_mouse_down(MouseButton::Right, cx.listener(move |m, e: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            m.home.cursor = Some(k.clone());
            m.menu = Some((format!("{MORE_MENU}{k}"), e.position));
            cx.notify();
        }))
        .child(head)
        .children(body)
        .when(c.marked, |d| d.child(mark_bar(t)))
}

/// How a choice shows it's picked.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    /// Its number: pressing it sends.
    Key,
    /// A round key: one of a question's answers.
    Radio,
    /// A box: as many as you like.
    Check,
}

/// What pressing choice `qo` (question, option; `None` for an alert's suggested answer) does:
/// it answers, or toggles its pick until Send.
pub(super) fn choose(m: &mut MainWindow, a: &Ask, qo: Option<(usize, usize)>, label: &str, cx: &mut Context<MainWindow>) {
    let r = a.task.as_ref().map(|(r, _)| r.clone()).unwrap_or_default();
    if paused(m) || sending(&r).is_some() {
        return;
    }
    match qo {
        Some((q, o)) if a.picker && one_click(&a.asks) => pick(m, &a.id, &r, &format!("pick-{q}-{o}"), vec![vec![o]], cx),
        Some((q, o)) if a.picker => {
            let next = toggle_pick(&a.asks, &picked(&r), q, o);
            PICKED.with(|p| p.borrow_mut().insert(r.clone(), next));
            cx.notify();
        }
        Some((q, o)) => answer(m, &a.id, &r, &format!("opt-{q}-{o}"), label, cx),
        None => answer(m, &a.id, &r, &format!("opt-{label}"), label, cx),
    }
}

/// The card's choices in table order, numbered from 1: (question and option, label, what it means).
pub(super) fn choices_of(a: &Ask) -> Vec<(Option<(usize, usize)>, String, String)> {
    if a.asks.is_empty() {
        return a.actions.iter().map(|(l, _)| (None, l.clone(), String::new())).collect();
    }
    a.asks
        .iter()
        .enumerate()
        .flat_map(|(q, x)| x.options.iter().enumerate().filter(|(_, (l, _))| !l.is_empty()).map(move |(o, (l, d))| (Some((q, o)), l.clone(), d.clone())))
        .collect()
}

/// Key `n` (1–9) on the marked card: that choice, as a click on it.
pub(super) fn press_number(m: &mut MainWindow, a: &Ask, n: usize, cx: &mut Context<MainWindow>) {
    if let Some((qo, label, _)) = choices_of(a).into_iter().nth(n.wrapping_sub(1)) {
        choose(m, a, qo, &label, cx);
    }
}

/// A question opened: what it asks in full, then its answers as a table, then Send for a picker.
pub(super) fn question(t: &Theme, a: &Ask, body: Div, paused: bool, cx: &mut Context<MainWindow>) -> Div {
    let key = a.key();
    let r = a.task.as_ref().map(|(r, _)| r.clone()).unwrap_or_default();
    // While an answer is on its way the pressed choice says Sending… and every choice waits, so a
    // second press sends nothing.
    let chosen = picked(&r);
    let one = one_click(&a.asks);
    let busy = sending(&r);
    let wait = paused || busy.is_some();
    let said = (!a.text.is_empty() && a.text != a.title)
        .then(|| div().max_w(px(680.)).text_size(px(size::CARD_TITLE)).line_height(relative(1.5)).text_color(t.text).child(ref_text(t, ask_id(a, "text"), &a.text, cx)));
    let shared = Rc::new(a.clone());
    let mut n = 0;
    let mut row = |qo: Option<(usize, usize)>, label: String, desc: String, mark: Mark, first: bool| {
        n += 1;
        let part = match qo {
            Some((q, o)) if a.picker => format!("pick-{q}-{o}"),
            Some((q, o)) => format!("opt-{q}-{o}"),
            None => format!("opt-{label}"),
        };
        let checked = qo.is_some_and(|p| chosen.contains(&p));
        let shown = if busy.as_deref() == Some(part.as_str()) { format!("{label} · Sending…") } else { label.clone() };
        let gname = SharedString::from(format!("c-{key}-{part}"));
        let dim = |d: Div| if wait { d.opacity(opacity::DISABLED) } else { d };
        let mark_el = match mark {
            Mark::Key => div()
                .size(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::INNER))
                .border_1()
                .border_color(t.control_line)
                .font_family(t.mono_font.clone())
                .text_size(px(size::CAPTION))
                .text_color(t.muted)
                .child(n.to_string()),
            Mark::Radio => div()
                .size(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(if checked { t.accent } else { t.control_line })
                .when(checked, |d| d.border_2().child(div().size(px(8.)).rounded_full().bg(t.accent_btn)))
                .when(!checked, |d| d.font_family(t.mono_font.clone()).text_size(px(size::CAPTION)).text_color(t.muted).child(n.to_string())),
            Mark::Check => div()
                .size(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::INNER))
                .border_1()
                .when(checked, |d| d.bg(t.accent_btn).border_color(t.accent_btn).child(ico(Ico::Check, 14., t.on_accent)))
                .when(!checked, |d| d.border_color(t.control_line).font_family(t.mono_font.clone()).text_size(px(size::CAPTION)).text_color(t.muted).child(n.to_string())),
        };
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(div().text_size(px(size::BODY)).font_weight(FontWeight::BOLD).text_color(t.text).child(shown))
            .when(!desc.is_empty(), |d| d.child(div().text_size(px(size::BODY)).text_color(t.text_2).child(desc.clone())));
        let hover = t.hover_overlay;
        let el = crate::ui::focus::stop(t, div().id(ask_id(a, &part)))
            .group(gname.clone())
            .relative()
            .flex()
            .items_start()
            .min_h(px(height::ROW))
            .px(px(space::S3))
            .py(px(10.))
            .when(!first, |d| d.border_t_1().border_color(t.divider))
            .when(checked, |d| d.bg(t.accent_soft))
            .child(dim(div().w(px(32.)).flex_none().child(mark_el)))
            .child(words)
            .when(mark == Mark::Key, |d| d.child(dim(div().flex_none().self_center().pl(px(space::S3)).child(ico(Ico::Send, 16., t.muted)))));
        if wait {
            return el.cursor_default().into_any_element();
        }
        let a = shared.clone();
        el.cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(div().absolute().top_0().bottom_0().left_0().w(px(3.)).bg(t.accent).invisible().group_hover(gname, |s| s.visible()))
            .on_click(cx.listener(move |m, _, _, cx| {
                cx.stop_propagation();
                choose(m, &a, qo, &label, cx);
            }))
            .into_any_element()
    };
    let table = |rows: Vec<AnyElement>| div().flex().flex_col().rounded(px(radius::CONTROL)).border_1().border_color(t.border).overflow_hidden().children(rows);
    let mut out = body.children(said);
    // A task that missed the time it parked itself until: its plan under the missed time.
    if a.asks.is_empty() && !a.line.is_empty() && a.line != a.text {
        out = out.child(div().text_size(px(size::BODY)).text_color(t.text_2).child(a.line.clone()));
    }
    if a.asks.is_empty() {
        let rows: Vec<AnyElement> = a.actions.iter().enumerate().map(|(i, (l, _))| row(None, l.clone(), String::new(), Mark::Key, i == 0)).collect();
        if !rows.is_empty() {
            out = out.child(table(rows));
        }
    }
    for (q, x) in a.asks.iter().enumerate() {
        let mark = match (a.picker, one, x.multi) {
            (true, false, true) => Mark::Check,
            (true, false, false) => Mark::Radio,
            _ => Mark::Key,
        };
        if !x.question.is_empty() {
            out = out.child(div().pt(px(space::S1)).text_size(px(size::ROW_TITLE)).font_weight(FontWeight::BOLD).text_color(t.text).child(x.question.clone()));
        }
        let rows: Vec<AnyElement> =
            x.options.iter().enumerate().filter(|(_, (l, _))| !l.is_empty()).enumerate().map(|(i, (o, (l, d)))| row(Some((q, o)), l.clone(), d.clone(), mark, i == 0)).collect();
        if !rows.is_empty() {
            out = out.child(table(rows));
        }
    }
    let files = a.files_key();
    if has_choices(a) {
        out = attach::zone(out, t, &files, cx).child(attach::bar(t, &files, cx));
    }
    if a.picker && !one {
        let answers = pick_answers(&a.asks, &chosen);
        let label = if busy.as_deref() == Some("pick-send") { "Sending…" } else { "Send" };
        let b = kit::btn_primary(t, ask_id(a, "pick-send"), label);
        let why = match (&answers, a.asks.len()) {
            (Some(_), _) => None,
            (None, 1) => Some("None picked".to_string()),
            (None, n) => Some(format!("{} of {n} answered", (0..n).filter(|q| chosen.iter().any(|p| p.0 == *q)).count())),
        };
        let send = match answers {
            Some(answers) if !wait => {
                let (r, aid) = (r.clone(), a.id.clone());
                b.on_click(cx.listener(move |m, _, _, cx| pick(m, &aid, &r, "pick-send", answers.clone(), cx)))
            }
            _ => kit::disabled(b),
        };
        out = out.child(
            div().flex().flex_wrap().items_center().gap(px(space::S2)).child(send).children(why.map(|w| div().text_size(px(size::META)).text_color(t.muted).child(w))),
        );
    }
    out
}
