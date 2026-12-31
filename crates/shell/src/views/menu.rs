//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::jumps;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;
use smooth_core::tasks::{extra, Extra};

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';
/// Leaves the place of the icon empty.
const NONE: char = '\0';
/// Names the lines below it.
const TITLE: char = '\u{1}';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
/// The last so many of these are about the icon.
const LOOKS: usize = 2;
/// What is needed less often: how to start it and where it is, and its icon.
fn seldom(st: &State, id: &str) -> Vec<(char, String, Act)> {
    let mut v = vec![];
    if !id.starts_with("steam:") {
        v.push((g::SHIELD, tr("Run as administrator").to_string(), Act::Admin(id.into())));
    }
    v.extend(search::place(st, id).map(|(glyph, label, act)| (glyph, label.to_string(), act)));
    v.push(if st.cfg.bar.icons.contains_key(id) { (g::RESTART, tr("Original icon").into(), Act::ResetIcon(id.into())) } else { (g::PICTURE, tr("Change icon…").into(), Act::ChooseIcon(id.into())) });
    v.push((g::HIDE, tr("Hide from the bar").into(), Act::HideApp(id.into())));
    v
}
fn items(st: &State, ctx: Ctx, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) if extra(id).is_some() => {
            let gone = i(g::UNPIN, "Remove from the bar", Act::Unpin(id.clone()));
            match extra(id) {
                Some(Extra::Bin) => vec![i(g::WINDOW, tr("Open"), Act::App(id.clone())), bad(g::DELETE, "Empty the Recycle Bin", Act::BinEmpty), None, gone],
                Some(Extra::Folder(p)) => {
                    let icon = if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) };
                    vec![i(g::FOLDER, "Open the folder", Act::Url(p.into())), i(g::COPY, tr("Copy the path"), Act::Copy(p.into())), None, icon, gone]
                }
                Some(Extra::Space) => vec![i(g::ADD, "Add another spacer", Act::SpacePin), None, gone],
                _ => vec![i(g::ADD, "Add another divider", Act::LinePin), None, gone],
            }
        }
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, ctx.monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            // Above the rest, as on the taskbar of Windows.
            let most = (((ctx.h - 420.0) / ROW) as usize).clamp(3, 10);
            let offers = jumps::fit(&st.jumps, most, &["New window", tr("New window")]);
            for group in &offers {
                let tasks = group.title.is_empty();
                if !tasks {
                    v.push(i(TITLE, &group.title, Act::None));
                }
                for j in &group.jumps {
                    let glyph = match () {
                        _ if j.exe.is_empty() => g::FILE,
                        _ if j.args.is_empty() => g::FOLDER,
                        _ if jumps::has_private(&[jumps::Group { title: String::new(), jumps: vec![j.clone()] }]) => g::HIDE,
                        _ if tasks => g::RIGHT,
                        _ => g::CLOCK,
                    };
                    v.push(i(glyph, &j.label, if j.exe.is_empty() { Act::Document(id.clone(), j.args.clone()) } else { Act::Jump(j.exe.clone(), j.args.clone()) }));
                }
                v.push(None);
            }
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            let mut rest = seldom(st, id);
            let folded = !offers.is_empty();
            if !folded {
                // Room enough for all of it.
                v.extend(rest.drain(..rest.len() - LOOKS).map(|(glyph, label, act)| i(glyph, &label, act)));
            }
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            if folded {
                v.push(i(g::MORE, "More\u{2026}", Act::Open(What::Menu(Menu::More(id.clone())))));
            } else {
                v.extend(rest.into_iter().map(|(glyph, label, act)| i(glyph, &label, act)));
            }
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::More(id) => {
            let mut v: Vec<_> = seldom(st, id).into_iter().map(|(glyph, label, act)| i(glyph, &label, act)).collect();
            if v.len() > LOOKS {
                v.insert(v.len() - LOOKS, None);
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(i(g::FOLDER, "Add to a folder\u{2026}", Act::Open(What::Menu(Menu::AddTo(id.clone())))));
            if let Some(f) = st.folder.filter(|f| st.cfg.search.folders.get(*f).is_some_and(|f| f.apps.contains(id))) {
                v.push(i(g::CLOSE, "Remove from this folder", Act::FolderPut(f, id.clone(), false)));
            }
            let hidden = st.cfg.search.hidden.contains(id);
            v.push(i(if hidden { g::APPS } else { g::HIDE }, if hidden { "Show in all apps" } else { "Hide from all apps" }, Act::AppHidden(id.clone(), !hidden)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::AddTo(id) => {
            let folders = &st.cfg.search.folders;
            let mut v: Vec<_> = folders
                .iter()
                .enumerate()
                .map(|(k, f)| {
                    let on = f.apps.contains(id);
                    i(if on { g::CHECK } else { g::FOLDER }, &f.name, Act::FolderPut(k, id.clone(), !on))
                })
                .collect();
            if !v.is_empty() {
                v.push(None);
            }
            v.push(i(g::ADD, super::start::NEW_FOLDER, Act::FolderNew(Some(id.clone()))));
            v
        }
        Menu::Folder(k) => vec![
            i(g::EDIT, "Rename", Act::FolderRename(*k)),
            None,
            // The apps themselves stay where they are.
            bad(g::DELETE, "Delete folder", Act::FolderDelete(*k)),
        ],
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Gumdrop"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::EDIT, "Customize bar", Act::Open(What::Settings(Page::Bar))),
                i(g::APPS, tr("Apps & Widgets"), Act::Open(What::Settings(Page::Items))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Desk(page) => {
            use smooth_platform::desk::{Do, Sort};
            let Some(at) = st.desk else { return vec![] };
            let k = at.look;
            let line = |on: bool, label: &str, d: Do| i(if on { g::CHECK } else { NONE }, label, Act::Desk(d));
            match page {
                Some(DeskPage::View) => vec![
                    line(k.size >= 72, "Large icons", Do::Size(96)),
                    line((40..72).contains(&k.size), "Medium icons", Do::Size(48)),
                    line(k.size < 40, "Small icons", Do::Size(32)),
                    None,
                    line(k.auto, "Auto arrange icons", Do::Auto(!k.auto)),
                    line(k.grid, "Align icons to grid", Do::Grid(!k.grid)),
                    None,
                    line(k.icons, "Show desktop icons", Do::Icons),
                ],
                Some(DeskPage::Sort) => [(Sort::Name, "Name"), (Sort::Size, "Size"), (Sort::Kind, "Item type"), (Sort::Changed, "Date modified")].into_iter().map(|(s, n)| line(k.sort == Some(s), n, Do::Sort(s))).collect(),
                None => {
                    let mut v = vec![
                        i(g::APPS, "View", Act::Open(What::Menu(Menu::Desk(Some(DeskPage::View))))),
                        i(g::LIST, "Sort by", Act::Open(What::Menu(Menu::Desk(Some(DeskPage::Sort))))),
                        i(g::REFRESH, "Refresh", Act::Desk(Do::Refresh)),
                        None,
                    ];
                    if k.files {
                        v.push(i(g::PASTE, tr("Paste"), Act::Desk(Do::Paste)));
                    }
                    v.extend([
                        i(g::FOLDER, "New folder", Act::Desk(Do::Folder)),
                        i(g::FILE, "New text document", Act::Desk(Do::Text)),
                        i(g::CODE, "Open in Terminal", Act::Desk(Do::Terminal)),
                        None,
                        i(g::SCREEN, "Display settings", Act::Url("ms-settings:display".into())),
                        i(g::BRUSH, "Personalize", Act::Url("ms-settings:personalization".into())),
                        i(g::SETTINGS, "Gumdrop settings", Act::Open(What::Settings(Page::General))),
                        None,
                        i(g::MORE, "Show more options", Act::Desk(Do::Windows(at.x, at.y))),
                    ]);
                    v
                }
            }
        }
        Menu::Language => {
            let now = st.cfg.general.language.as_str();
            let line = |code: &str, label: &str| {
                let chosen = code.to_string();
                let act = Act::Set(std::rc::Rc::new(move |c: &mut smooth_core::config::Config| c.general.language = chosen.clone()));
                i(if now == code { g::CHECK } else { NONE }, label, act)
            };
            let mut v = vec![line(smooth_core::i18n::AUTO, tr("Auto"))];
            v.extend(smooth_core::i18n::locales().iter().map(|l| line(l.code, l.name())));
            v
        }
        Menu::Part => std::iter::once(None)
            .chain(smooth_core::config::Part::ALL.iter().map(|p| Some(*p)))
            .map(|p| {
                let (glyph, name) = super::look::part(p);
                i(if p == st.part { g::CHECK } else { glyph }, name, Act::Part(p))
            })
            .collect(),
        Menu::Power => {
            let mut v = vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ];
            if st.hibernates {
                v.insert(2, i(g::DISK, "Hibernate", Act::Session(Session::Hibernate)));
            }
            v
        }
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Mail(u) => {
            let (seen, star) = st.mail.get(*u).map_or((true, false), |b| (b.seen, b.star));
            vec![
                i(g::MAIL, tr("Open"), Act::MailOpen(Some(*u))),
                i(g::GLOBE, "Open in the browser", Act::MailBrowse(Some(*u))),
                None,
                i(if seen { g::MAIL } else { g::OPENED }, if seen { "Mark as unread" } else { "Mark as read" }, Act::MailSeen(*u, !seen)),
                i(if star { g::STARRED } else { g::STAR }, if star { "Remove star" } else { "Add star" }, Act::MailStar(*u, !star)),
                i(g::ARCHIVE, "Archive", Act::MailAway(*u, false)),
                bad(g::DELETE, tr("Delete"), Act::MailAway(*u, true)),
            ]
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Mark up"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))]);
                    if st.reads == Some(true) {
                        v.push(i(g::TEXT, "Copy text", Act::Words(p.clone())));
                    }
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        if i.glyph == TITLE {
            ui.text(&i.label, r.inset(11.0, 0.0), 11.5, 600, c.dim);
            continue;
        }
        // Another menu takes the place of this one.
        let leads = matches!(i.act, Act::Open(What::Menu(_)));
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        let place = q.cut_left(16.0);
        if i.glyph != NONE {
            ui.p.icon(i.glyph, place, 14.0, if i.bad { c.bad } else { c.dim });
        }
        q.cut_left(12.0);
        if leads {
            ui.p.icon(g::RIGHT, q.cut_right(12.0), 9.0, c.faint);
        }
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
