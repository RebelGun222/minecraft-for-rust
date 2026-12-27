//! Version-pinned factual bindings, with gameplay and UI capabilities kept distinct.
//! No options.txt, Java profile, packs or saves are opened here.
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::Path,
    sync::LazyLock,
};

#[derive(Deserialize)]
pub struct Spec<'a> {
    pub id: &'a str,
    #[serde(borrow)]
    pub default: Option<&'a str>,
    pub group_context: &'a str,
}
#[derive(Deserialize)]
struct Catalog<'a> {
    #[serde(borrow)]
    bindings: Vec<Spec<'a>>,
}
pub const REFERENCE: &str = include_str!("../data/controls-java-26.4.json");
static SPECS: LazyLock<Vec<Spec<'static>>> = LazyLock::new(|| {
    serde_json::from_str::<Catalog>(REFERENCE)
        .expect("checked input reference")
        .bindings
});
pub fn reference() -> &'static [Spec<'static>] {
    &SPECS
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Button {
    None,
    Key(KeyCode),
    Mouse(MouseButton),
}
impl Button {
    pub fn pressed(self) -> bool {
        match self {
            Self::Key(k) => is_key_pressed(k),
            Self::Mouse(k) => is_mouse_button_pressed(k),
            Self::None => false,
        }
    }
    pub fn down(self) -> bool {
        match self {
            Self::Key(k) => is_key_down(k),
            Self::Mouse(k) => is_mouse_button_down(k),
            Self::None => false,
        }
    }
    pub fn code(self) -> Option<&'static str> {
        CODES.iter().find(|(_, b)| *b == self).map(|p| p.0)
    }
    pub fn name(self) -> &'static str {
        self.code()
            .map(|s| {
                s.strip_prefix("key.keyboard.")
                    .or_else(|| s.strip_prefix("key."))
                    .unwrap_or(s)
            })
            .unwrap_or("—")
    }
    pub fn from_code(s: &str) -> Option<Button> {
        CODES.iter().find(|p| p.0 == s).map(|p| p.1)
    }
    pub fn next_press() -> Option<Button> {
        CODES.iter().find(|(_, b)| b.pressed()).map(|p| p.1)
    }
}
macro_rules! keylist {($($key:ident:$s:literal),*) => {&[
 $( (concat!("key.keyboard.",$s), Button::Key(KeyCode::$key)), )*
 ("key.mouse.left",Button::Mouse(MouseButton::Left)),("key.mouse.right",Button::Mouse(MouseButton::Right)),("key.mouse.middle",Button::Mouse(MouseButton::Middle))
]};}
const CODES: &[(&str, Button)] = keylist! {
 A:"a",B:"b",C:"c",D:"d",E:"e",F:"f",G:"g",H:"h",I:"i",J:"j",K:"k",L:"l",M:"m",
 N:"n",O:"o",P:"p",Q:"q",R:"r",S:"s",T:"t",U:"u",V:"v",W:"w",X:"x",Y:"y",Z:"z",
 Key0:"0",Key1:"1",Key2:"2",Key3:"3",Key4:"4",Key5:"5",Key6:"6",Key7:"7",Key8:"8",Key9:"9",
 Space:"space",LeftShift:"left.shift",RightShift:"right.shift",LeftControl:"left.control",RightControl:"right.control",
 LeftAlt:"left.alt",RightAlt:"right.alt",Left:"left",Right:"right",Up:"up",Down:"down",Tab:"tab",Enter:"enter",
 Slash:"slash",Backslash:"backslash",Minus:"minus",Equal:"equal",LeftBracket:"left.bracket",RightBracket:"right.bracket",
 GraveAccent:"grave.accent",Semicolon:"semicolon",Apostrophe:"apostrophe",Comma:"comma",Period:"period",Backspace:"backspace",
 PageUp:"page.up",PageDown:"page.down",Home:"home",End:"end",Delete:"delete",Insert:"insert",
 F1:"f1",F2:"f2",F3:"f3",F4:"f4",F5:"f5",F6:"f6",F7:"f7",F8:"f8",F9:"f9",F10:"f10",F11:"f11",F12:"f12"
};
macro_rules! actions {($($name:ident:$id:literal),*) => {
 #[repr(usize)] #[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Action {$($name,)*}
 pub const ACTIONS:&[(Action,&str)]=&[$((Action::$name,concat!("key.",$id)),)*];
};}
actions! {
 Forward:"forward",Back:"back",Left:"left",Right:"right",Jump:"jump",
 Attack:"attack",Use:"use",Inventory:"inventory",Hot1:"hotbar.1",Hot2:"hotbar.2",Hot3:"hotbar.3",
 Hot4:"hotbar.4",Hot5:"hotbar.5",Hot6:"hotbar.6",Hot7:"hotbar.7",Hot8:"hotbar.8",Hot9:"hotbar.9",Perspective:"togglePerspective",Sneak:"sneak"
}
impl Action {
    pub fn from_id(id: &str) -> Option<Self> {
        ACTIONS.iter().find(|(_, s)| *s == id).map(|p| p.0)
    }
    pub fn id(self) -> &'static str {
        ACTIONS[self as usize].1
    }
    pub fn hotbar(k: KeyCode) -> Option<Self> {
        use KeyCode::*;
        Some(match k {
            Key1 => Self::Hot1,
            Key2 => Self::Hot2,
            Key3 => Self::Hot3,
            Key4 => Self::Hot4,
            Key5 => Self::Hot5,
            Key6 => Self::Hot6,
            Key7 => Self::Hot7,
            Key8 => Self::Hot8,
            Key9 => Self::Hot9,
            _ => return None,
        })
    }
    pub fn label(self, ru: bool) -> &'static str {
        let (r, e) = match self {
            Self::Forward => ("Вперёд", "Forward"),
            Self::Back => ("Назад", "Back"),
            Self::Left => ("Влево", "Left"),
            Self::Right => ("Вправо", "Right"),
            Self::Jump => ("Прыжок", "Jump"),
            Self::Attack => ("Атака / добыча", "Attack / break"),
            Self::Use => ("Использовать", "Use / place"),
            Self::Inventory => ("Инвентарь", "Inventory"),
            Self::Hot1 => ("Ячейка 1", "Slot 1"),
            Self::Hot2 => ("Ячейка 2", "Slot 2"),
            Self::Hot3 => ("Ячейка 3", "Slot 3"),
            Self::Hot4 => ("Ячейка 4", "Slot 4"),
            Self::Hot5 => ("Ячейка 5", "Slot 5"),
            Self::Hot6 => ("Ячейка 6", "Slot 6"),
            Self::Hot7 => ("Ячейка 7", "Slot 7"),
            Self::Hot8 => ("Ячейка 8", "Slot 8"),
            Self::Hot9 => ("Ячейка 9", "Slot 9"),
            Self::Perspective => ("Сменить вид", "Toggle perspective"),
            Self::Sneak => ("Красться", "Sneak"),
        };
        if ru { r } else { e }
    }
}
/// A physical action has independent edge and sustained state. A short OS
/// tap may be pressed=true, down=false before the next simulation tick.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(crate) struct ActionSample {pub(crate) pressed:bool,pub(crate) down:bool}
impl ActionSample {
    pub(crate) fn without_edge(self)->Self{Self{pressed:false,..self}}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bindings([Button; ACTIONS.len()]);
impl Default for Bindings {
    fn default() -> Self {
        static DEFAULT: LazyLock<Bindings> = LazyLock::new(|| {
            let mut v = Bindings([Button::None; ACTIONS.len()]);
            for &(a, id) in ACTIONS {
                let spec = reference()
                    .iter()
                    .find(|s| s.id == id)
                    .expect("registered action");
                v.0[a as usize] = Button::from_code(spec.default.expect("default binding"))
                    .expect("supported default");
            }
            v
        });
        *DEFAULT
    }
}
impl Bindings {
    pub fn get(self, a: Action) -> Button {
        self.0[a as usize]
    }
    pub fn set(&mut self, a: Action, b: Button) {
        self.0[a as usize] = b
    }
    pub fn conflict(self, a: Action) -> bool {
        let k = self.get(a);
        k != Button::None && ACTIONS.iter().any(|&(b, _)| a != b && self.get(b) == k)
    }
    pub fn down(self, a: Action) -> bool {
        self.get(a).down()
    }
    pub fn pressed(self, a: Action) -> bool {
        self.get(a).pressed()
    }
    pub(crate) fn sample(self,a:Action)->ActionSample{
        self.sample_with(a,|button|ActionSample{pressed:button.pressed(),down:button.down()})
    }
    pub(crate) fn sample_with(self,a:Action,read:impl FnOnce(Button)->ActionSample)->ActionSample{
        let button=self.get(a);if button==Button::None{ActionSample::default()}else{read(button)}
    }
    pub fn axis(self, p: Action, n: Action) -> f32 {
        (self.down(p) as i32 - self.down(n) as i32) as f32
    }
    pub fn slot_pressed(self, k: KeyCode) -> bool {
        Action::hotbar(k).is_some_and(|a| self.pressed(a))
    }
}
thread_local! {static ACTIVE:RefCell<Bindings>=RefCell::new(Bindings::default());}
pub fn active() -> Bindings {
    ACTIVE.with(|p| *p.borrow())
}
pub fn select(b: Bindings) {
    ACTIVE.with(|p| *p.borrow_mut() = b)
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FileV1 {
    version: u32,
    bindings: BTreeMap<String, Option<String>>,
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Unsupported Atomic controls file",
    )
}
pub fn read(path: &Path) -> io::Result<Bindings> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Bindings::default()),
        Err(e) => return Err(e),
    };
    if !meta.file_type().is_file() || meta.len() > 16384 {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(16385).read_to_end(&mut bytes)?;
    if bytes.len() > 16384 {
        return Err(invalid());
    }
    let f: FileV1 = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if f.version != 1 {
        return Err(invalid());
    };
    let mut b = Bindings::default();
    for (id, code) in f.bindings {
        let a = Action::from_id(&id).ok_or_else(invalid)?;
        let key = match code {
            None => Button::None,
            Some(c) => Button::from_code(&c).ok_or_else(invalid)?,
        };
        b.set(a, key)
    }
    Ok(b)
}
pub fn write(path: &Path, b: Bindings) -> io::Result<()> {
    read(path)?;
    let base = Bindings::default();
    let mut map = BTreeMap::new();
    for &(a, id) in ACTIONS {
        let v = b.get(a);
        if v != base.get(a) {
            map.insert(id.into(), v.code().map(str::to_owned));
        }
    }
    let mut f = tempfile::NamedTempFile::new_in(path.parent().ok_or_else(invalid)?)?;
    serde_json::to_writer_pretty(
        f.as_file_mut(),
        &FileV1 {
            version: 1,
            bindings: map,
        },
    )?;
    f.write_all(b"\n")?;
    f.as_file().sync_all()?;
    f.persist(path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_reference_has_literal_keys_and_contexts_not_guessed_hotkeys() {
        let t = reference();
        assert_eq!(t.len(), 64);
        let unique: std::collections::BTreeSet<_> = t.iter().map(|s| s.id).collect();
        assert_eq!(unique.len(), 64);
        let spec = |k| t.iter().find(|s| s.id == k).unwrap();
        assert_eq!(spec("key.smoothCamera").default, None);
        assert_eq!(
            spec("key.togglePerspective").default,
            Some("key.keyboard.f5")
        );
        assert_eq!(
            spec("key.repeatRecipeOrTrade").default,
            Some("key.keyboard.r")
        );
        assert_eq!(
            spec("key.otherPlayers").group_context,
            "world-open-to-multiplayer"
        );
        assert_eq!(spec("key.attack").default, Some("key.mouse.left"));
        assert_eq!(spec("key.use").default, Some("key.mouse.right"));
        for &(a, id) in ACTIONS {
            assert_eq!(Some(a), Action::from_id(id));
            assert_eq!(Bindings::default().get(a).code(), spec(id).default);
        }
        assert_eq!(
            CODES
                .iter()
                .map(|(_, b)| *b)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            CODES.len()
        );
    }
    #[test]
    fn remap_reopen_unbind_restore_conflict_no_other_files() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("client-bindings.json");
        let w = tmp.path().join("survival.json");
        fs::write(&w, b"original-byte-canary").unwrap();
        let defaults = read(&p).unwrap();
        assert!(!p.exists());
        let mut b = defaults;
        b.set(Action::Forward, Button::Key(KeyCode::Up));
        b.set(Action::Inventory, Button::Key(KeyCode::I));
        b.set(Action::Use, Button::Mouse(MouseButton::Left));
        b.set(Action::Hot3, Button::None);
        assert!(b.conflict(Action::Use));
        assert!(b.conflict(Action::Attack));
        assert!(!b.conflict(Action::Hot3));
        write(&p, b).unwrap();
        assert_eq!(read(&p).unwrap(), b);
        assert_eq!(b.get(Action::Forward), Button::Key(KeyCode::Up));
        assert_eq!(b.get(Action::Hot3), Button::None);
        assert_eq!(b.get(Action::Attack), defaults.get(Action::Attack));
        write(&p, defaults).unwrap();
        assert_eq!(read(&p).unwrap(), defaults);
        assert_eq!(fs::read(w).unwrap(), b"original-byte-canary");
    }
    #[test]
    fn perspective_is_editable_and_its_rebind_survives_reopen() {
        let action = Action::from_id("key.togglePerspective").expect("perspective is live");
        let mut bindings = Bindings::default();
        assert_eq!(bindings.get(action), Button::Key(KeyCode::F5));
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("bindings.json");
        bindings.set(action, Button::Key(KeyCode::P));
        write(&path, bindings).unwrap();
        assert_eq!(read(&path).unwrap().get(action), Button::Key(KeyCode::P));
        assert!(!ACTIONS.iter().any(|&(a, _)| bindings.get(a) == Button::Key(KeyCode::F5)));
        let debug = reference().iter().find(|s| s.id == "key.debug.debugOptions").unwrap();
        assert_eq!((debug.group_context, debug.default), ("debug", Some("key.keyboard.f6")));
    }
    #[test]
    fn refuse_future_malformed_or_oversized_prefs_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("client-bindings.json");
        for data in [
            br#"{"version":2,"bindings":{}}"#.as_slice(),
            br#"{"version":1,"bindings":{"key.fly":null}}"#,
            br#"{"version":1,"bindings":{"key.forward":"key.unknown"}}"#,
            b"nope",
            &vec![b' '; 16385],
        ] {
            fs::write(&p, data).unwrap();
            assert!(read(&p).is_err());
            assert!(write(&p, Bindings::default()).is_err());
            assert_eq!(fs::read(&p).unwrap(), data);
        }
    }
}
