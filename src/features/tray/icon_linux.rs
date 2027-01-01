//! The icon by the clock, and its menu. The desktop draws both, and asks for what is in them:
//! https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/ and
//! https://github.com/AyatanaIndicators/libdbusmenu/blob/master/libdbusmenu-glib/dbus-menu.xml

use super::menu::{items, Checked, Choice};
use crate::design_system::mark;
use crate::platform::bus::{self, Bus, Kind, Message, Writer};
use std::io::Result;
use std::sync::{Arc, Mutex, PoisonError};

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const ITEM: &str = "org.kde.StatusNotifierItem";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const MENU_PATH: &str = "/Menu";

/// Who shows the icons of all programs. GNOME only has that with an extension.
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

/// The sizes of the icon for usual and for sharp screens. The desktop takes the closest.
const SIZES: [u32; 4] = [16, 22, 32, 48];

/// What the user does with the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Clicked,
    /// On a desktop that does not show the menu itself.
    AskedForMenu((i32, i32)),
    /// The ticks should be as they are now.
    MenuOpens,
    Chosen(Choice),
}

type Item = (Choice, &'static str, bool);

pub struct TrayIcon(Arc<Shared>);

struct Shared {
    bus: Bus,
    menu: Mutex<Menu>,
}

#[derive(Default)]
struct Menu {
    items: Vec<Item>,
    /// Goes up with each change.
    version: u32,
}

impl TrayIcon {
    /// Shows the icon now, or as soon as something on the desktop shows icons. Calls `tell` from
    /// another thread.
    pub fn new(checked: &Checked, tell: impl Fn(Event) + Send + 'static) -> Result<Self> {
        let (bus, mut inbox) = bus::connect()?;
        let name = format!("{ITEM}-{}-1", std::process::id());
        bus.take_name(&name)?;
        bus.watch_name(WATCHER)?;
        register(&bus, &name)?;
        let menu = Mutex::new(Menu { items: items(checked), version: 1 });
        let shared = Arc::new(Shared { bus, menu });
        let to_answer = shared.clone();
        std::thread::spawn(move || {
            while let Ok(message) = inbox.wait() {
                let result = match message.kind {
                    Some(Kind::Call) => to_answer.answer(&message, &tell),
                    Some(Kind::Signal) if is_start_of_watcher(&message) => register(&to_answer.bus, &name),
                    _ => Ok(()),
                };
                if result.is_err() {
                    return;
                }
            }
        });
        Ok(TrayIcon(shared))
    }

    /// Shows the ticks as they are now.
    pub fn update(&self, checked: &Checked) {
        let items = items(checked);
        let mut menu = self.0.menu();
        if menu.items == items {
            return;
        }
        *menu = Menu { items, version: menu.version + 1 };
        // Without the desktop, there is nobody to tell.
        let _ = self.0.bus.signal((MENU_PATH, MENU, "LayoutUpdated"), "ui", |body| {
            body.number(menu.version);
            body.signed(0);
        });
    }
}

fn register(bus: &Bus, name: &str) -> Result<()> {
    let register = (WATCHER, "/StatusNotifierWatcher", WATCHER, "RegisterStatusNotifierItem");
    bus.call(register, "s", |body| body.text(name))
}

/// The bus tells the name, who had it, and who has it now.
fn is_start_of_watcher(message: &Message) -> bool {
    let names = message.body("sss").and_then(|mut body| Some([body.text()?, body.text()?, body.text()?]));
    message.member == "NameOwnerChanged" && names.is_some_and(|[name, _, now]| name == WATCHER && !now.is_empty())
}

impl Shared {
    fn menu(&self) -> std::sync::MutexGuard<'_, Menu> {
        self.menu.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn answer(&self, call: &Message, tell: &impl Fn(Event)) -> Result<()> {
        let bus = &self.bus;
        match (call.path.as_str(), call.interface.as_str(), call.member.as_str()) {
            (ITEM_PATH | MENU_PATH, PROPERTIES, "Get") => {
                let name = call.body("ss").and_then(|mut body| (body.text()?, body.text()?).1.into());
                match name.and_then(|name| property(&call.path, name)) {
                    Some(property) => bus.answer(call, "v", |body| property.write(body)),
                    None => bus.refuse(call),
                }
            }
            (ITEM_PATH | MENU_PATH, PROPERTIES, "GetAll") => bus.answer(call, "a{sv}", |body| {
                body.list(8, |all| {
                    for (name, property) in properties(&call.path) {
                        all.record();
                        all.text(name);
                        property.write(all);
                    }
                });
            }),
            (ITEM_PATH, ITEM, "Activate" | "SecondaryActivate") => {
                tell(Event::Clicked);
                bus.answer(call, "", |_| {})
            }
            (ITEM_PATH, ITEM, "ContextMenu") => {
                let at = call.body("ii").and_then(|mut body| Some((body.signed()?, body.signed()?)));
                at.into_iter().for_each(|at| tell(Event::AskedForMenu(at)));
                bus.answer(call, "", |_| {})
            }
            (ITEM_PATH, ITEM, "Scroll") => bus.answer(call, "", |_| {}),
            (MENU_PATH, MENU, member) => self.answer_about_menu(call, member, tell),
            _ => bus.refuse(call),
        }
    }

    fn answer_about_menu(&self, call: &Message, member: &str, tell: &impl Fn(Event)) -> Result<()> {
        let bus = &self.bus;
        match member {
            "GetLayout" => {
                let parent = call.body("iias").and_then(|mut body| body.signed()).unwrap_or_default();
                let menu = self.menu();
                bus.answer(call, "u(ia{sv}av)", |body| {
                    body.number(menu.version);
                    let item = item(&menu.items, parent);
                    entry(body, parent, item, if parent == 0 { &menu.items } else { &[] });
                })
            }
            "GetGroupProperties" => {
                let mut wanted = Vec::new();
                let _ =
                    call.body("aias").and_then(|mut body| body.list(4, |ids| ids.signed().map(|id| wanted.push(id))));
                let menu = self.menu();
                let all = (1..=menu.items.len() as i32).filter(|id| wanted.is_empty() || wanted.contains(id));
                bus.answer(call, "a(ia{sv})", |body| {
                    body.list(8, |list| {
                        for id in all {
                            list.record();
                            list.signed(id);
                            facts(list, item(&menu.items, id), false);
                        }
                    });
                })
            }
            "GetProperty" => {
                let asked = call.body("is").and_then(|mut body| Some((body.signed()?, body.text()?)));
                let menu = self.menu();
                let item = asked.and_then(|(id, name)| Some((item(&menu.items, id)?, name)));
                match item {
                    Some((item, "label")) => bus.answer(call, "v", |body| Property::Text(item.1).write(body)),
                    _ => bus.refuse(call),
                }
            }
            "Event" => {
                let event = call.body("isvu").and_then(|mut body| Some((body.signed()?, body.text()?)));
                event.into_iter().for_each(|(id, event)| self.happened(id, event, tell));
                bus.answer(call, "", |_| {})
            }
            "EventGroup" => {
                let _ = call.body("a(isvu)").and_then(|mut body| {
                    body.list(8, |list| {
                        list.record()?;
                        let (id, event) = (list.signed()?, list.text()?);
                        list.skip_any()?;
                        list.number()?;
                        self.happened(id, event, tell);
                        Some(())
                    })
                });
                // The numbers of the items that are not there.
                bus.answer(call, "ai", |body| body.list(4, |_| {}))
            }
            "AboutToShow" => {
                tell(Event::MenuOpens);
                bus.answer(call, "b", |body| body.flag(false))
            }
            "AboutToShowGroup" => {
                tell(Event::MenuOpens);
                bus.answer(call, "aiai", |body| {
                    body.list(4, |_| {});
                    body.list(4, |_| {});
                })
            }
            _ => bus.refuse(call),
        }
    }

    fn happened(&self, id: i32, event: &str, tell: &impl Fn(Event)) {
        let choice = item(&self.menu().items, id).map(|item| item.0);
        match (event, choice) {
            ("clicked", Some(choice)) => tell(Event::Chosen(choice)),
            ("opened", None) => tell(Event::MenuOpens),
            _ => {}
        }
    }
}

/// The number 0 is the menu itself.
fn item(items: &[Item], id: i32) -> Option<&Item> {
    items.get(usize::try_from(id).ok()?.checked_sub(1)?)
}

/// An item of the menu with what is in it, which is nothing for all but the menu itself.
fn entry(body: &mut Writer, id: i32, item: Option<&Item>, within: &[Item]) {
    body.record();
    body.signed(id);
    facts(body, item, !within.is_empty());
    body.list(1, |list| {
        for (place, item) in within.iter().enumerate() {
            list.any("(ia{sv}av)", |body| entry(body, place as i32 + 1, Some(item), &[]));
        }
    });
}

fn facts(body: &mut Writer, item: Option<&Item>, is_menu: bool) {
    let mut facts = Vec::new();
    if is_menu {
        facts.push(("children-display", Property::Text("submenu")));
    }
    if let Some((_, text, is_ticked)) = item {
        facts.push(("label", Property::Text(text)));
        if *is_ticked {
            facts.extend([("toggle-type", Property::Text("checkmark")), ("toggle-state", Property::Number(1))]);
        }
    }
    body.list(8, |list| {
        for (name, property) in facts {
            list.record();
            list.text(name);
            property.write(list);
        }
    });
}

enum Property {
    Text(&'static str),
    Path(&'static str),
    Flag(bool),
    Number(i32),
    /// A number that is never below zero.
    Version(u32),
    Pictures,
    NoPictures,
    Hint,
    Texts,
}

impl Property {
    fn write(&self, body: &mut Writer) {
        match *self {
            Property::Text(text) => body.any("s", |value| value.text(text)),
            Property::Path(path) => body.any("o", |value| value.text(path)),
            Property::Flag(is_true) => body.any("b", |value| value.flag(is_true)),
            Property::Number(number) => body.any("i", |value| value.signed(number)),
            Property::Version(number) => body.any("u", |value| value.number(number)),
            Property::Pictures => body.any("a(iiay)", |value| value.list(8, pictures)),
            Property::NoPictures => body.any("a(iiay)", |value| value.list(8, |_| {})),
            Property::Hint => body.any("(sa(iiay)ss)", |value| {
                value.record();
                value.text("");
                value.list(8, |_| {});
                value.text("Zervitor");
                value.text("");
            }),
            Property::Texts => body.any("as", |value| value.list(4, |_| {})),
        }
    }
}

fn property(path: &str, name: &str) -> Option<Property> {
    properties(path).into_iter().find(|(known, _)| *known == name).map(|(_, property)| property)
}

fn properties(path: &str) -> Vec<(&'static str, Property)> {
    if path == MENU_PATH {
        return vec![
            ("Version", Property::Version(3)),
            ("TextDirection", Property::Text("ltr")),
            ("Status", Property::Text("normal")),
            ("IconThemePath", Property::Texts),
        ];
    }
    vec![
        ("Category", Property::Text("Hardware")),
        ("Id", Property::Text("zervitor")),
        ("Title", Property::Text("Zervitor")),
        ("Status", Property::Text("Active")),
        ("WindowId", Property::Number(0)),
        ("IconName", Property::Text("")),
        ("IconPixmap", Property::Pictures),
        ("OverlayIconName", Property::Text("")),
        ("OverlayIconPixmap", Property::NoPictures),
        ("AttentionIconName", Property::Text("")),
        ("AttentionIconPixmap", Property::NoPictures),
        ("AttentionMovieName", Property::Text("")),
        ("ToolTip", Property::Hint),
        ("ItemIsMenu", Property::Flag(false)),
        ("Menu", Property::Path(MENU_PATH)),
    ]
}

/// The icon in all sizes, each with alpha first and colours not multiplied by it.
fn pictures(list: &mut Writer) {
    for size in SIZES {
        let mut pixels = mark(size).into_pixels().take();
        for p in pixels.as_chunks_mut::<4>().0 {
            let alpha = u32::from(p[3]);
            let plain = |v: u8| (u32::from(v) * 255 / alpha.max(1)).min(255) as u8;
            *p = [p[3], plain(p[0]), plain(p[1]), plain(p[2])];
        }
        list.record();
        list.signed(size as i32);
        list.signed(size as i32);
        list.bytes(&pixels);
    }
}
