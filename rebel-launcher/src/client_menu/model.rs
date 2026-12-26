use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Title,
    Solo,
    Create,
    Settings,
    Graphics,
    Sounds,
    Controls,
    Language,
    Accessibility,
    Packs,
    Appearance,
    Chat,
    Online,
    Multiplayer,
    Pause,
    WorldOptions,
    WorldMultiplayer,
    GameRules,
    Bindings,
    Mouse,
    Telemetry,
    LocalRules,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Open(Page),
    KeyChange(usize), KeyPage(i8), KeyReset,
    Back,
    Exit,
    Stay,
    Save,
    Leave,
    Builtin(usize),
    Named(usize),
    ListPage(i8),
    SetLang(Lang),
    Fov,
    Scale,
    Name,
    Seed,
    CycleMode,
    Create,
    LoadRules,
    ResetRules,
    OpenPackFolder,
    CratePractice,
    SlabPractice,
    StairPractice,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lang {
    #[default]
    Ru,
    En,
}
impl Lang {
    pub fn unavailable(self) -> &'static str {
        self.text("В разработке", "In development")
    }
    pub fn text<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Ru => ru,
            Self::En => en,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label {
    pub ru: &'static str,
    pub en: &'static str,
}
impl Label {
    pub const fn new(ru: &'static str, en: &'static str) -> Self {
        Self { ru, en }
    }
    pub fn get(self, lang: Lang) -> &'static str {
        lang.text(self.ru, self.en)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Language,
    Access,
}
#[derive(Clone)]
pub struct Row {
    pub action: Option<Action>,
    pub label: Label,
    pub detail: String,
    pub place: Rect,
    pub icon: Option<Symbol>,
    pub enabled: bool,
}
impl Row {
    fn new(place: Rect, ru: &'static str, en: &'static str, action: Option<Action>) -> Self {
        Self {
            action,
            label: Label::new(ru, en),
            detail: String::new(),
            place,
            icon: None,
            enabled: action.is_some(),
        }
    }
    fn value(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
    fn icon(mut self, icon: Symbol) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }
    pub fn visible_status(&self, lang: Lang) -> &str {
        if self.action.is_none() && self.detail.is_empty() {
            lang.unavailable()
        } else {
            &self.detail
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    pub lang: Lang,
    pub fov: u16,
    pub scale: u16,
}
pub const FOV_STEPS: [u16; 10] = [30, 40, 45, 50, 60, 70, 80, 90, 100, 110];
pub const MENU_SCALES: [u16; 3] = [85, 100, 115];
impl Default for Options {
    fn default() -> Self {
        Self {
            lang: Lang::Ru,
            fov: 70,
            scale: 100,
        }
    }
}
impl Options {
    pub fn advance_fov(&mut self) {
        self.fov = advance(&FOV_STEPS, self.fov);
    }
    pub fn advance_scale(&mut self) {
        self.scale = advance(&MENU_SCALES, self.scale);
    }
}
fn advance(steps: &[u16], value: u16) -> u16 {
    steps[(steps.iter().position(|v| *v == value).map_or(0, |i| i + 1)) % steps.len()]
}
pub const WIDTH: f32 = 480.;
pub const HEIGHT: f32 = 340.;
pub struct Layout {
    pub origin: Vec2,
    pub scale: f32,
}
impl Layout {
    pub fn new(w: f32, h: f32, scale_percent: u16) -> Self {
        let fit = ((w - 12.) / WIDTH).min((h - 12.) / HEIGHT).max(0.01);
        let scale = (fit * 0.865 * (f32::from(scale_percent) / 100.)).min(1.95);
        Self {
            scale,
            origin: (vec2(w, h) - vec2(WIDTH, HEIGHT) * scale) / 2.,
        }
    }
    pub fn point(&self, x: f32, y: f32) -> Vec2 {
        self.origin + vec2(x, y) * self.scale
    }
    pub fn rect(&self, p: Rect) -> Rect {
        let q = self.point(p.x, p.y);
        Rect::new(q.x, q.y, p.w * self.scale, p.h * self.scale)
    }
}
pub struct Nav(Vec<Page>);
impl Nav {
    pub fn new(root: Page) -> Self {
        Self(vec![root])
    }
    pub fn open(&mut self, p: Page) {
        if self.page() != p {
            self.0.push(p);
        }
    }
    pub fn back(&mut self) -> bool {
        self.0.len() > 1 && self.0.pop().is_some()
    }
    pub fn page(&self) -> Page {
        *self.0.last().unwrap()
    }
}
pub fn row_at(rows: &[Row], layout: &Layout, p: Vec2) -> Option<usize> {
    rows.iter()
        .position(|row| row.enabled && layout.rect(row.place).contains(p))
}
pub fn release_action(
    rows: &[Row],
    layout: &Layout,
    armed: Option<usize>,
    point: Vec2,
) -> Option<Action> {
    let hovered = row_at(rows, layout, point)?;
    (Some(hovered) == armed)
        .then_some(rows[hovered].action)
        .flatten()
}
pub fn tab(rows: &[Row], selected: Option<usize>, reverse: bool) -> Option<usize> {
    let indices: Vec<_> = (0..rows.len()).filter(|&i| rows[i].enabled).collect();
    let len = indices.len();
    if len == 0 {
        return None;
    }
    let current = selected.and_then(|i| indices.iter().position(|j| i == *j));
    let next = match (current, reverse) {
        (Some(i), true) => (i + len - 1) % len,
        (Some(i), false) => (i + 1) % len,
        (None, true) => len - 1,
        (None, false) => 0,
    };
    Some(indices[next])
}
pub fn directional(rows: &[Row], selected: Option<usize>, dx: f32, dy: f32) -> Option<usize> {
    let Some(c) = selected.filter(|&i| rows.get(i).is_some_and(|r| r.enabled)) else {
        return tab(rows, None, false);
    };
    let origin = rows[c].place.center();
    (0..rows.len())
        .filter_map(|i| {
            if !rows[i].enabled {
                return None;
            }
            let d = rows[i].place.center() - origin;
            let axis = d.x * dx + d.y * dy;
            (axis > 1.).then_some((i, axis + (d.x * dy - d.y * dx).abs() * 2.2))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
        .or(Some(c))
}
const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w, h)
}
fn grid(i: usize) -> Rect {
    rect(
        36. + (i % 2) as f32 * 208.,
        77. + (i / 2) as f32 * 35.,
        200.,
        30.,
    )
}
fn center(y: f32) -> Rect {
    rect(100., y, 280., 29.)
}
pub(super) fn binding_done()->Row{back()}
pub(super) fn binding_row(i:usize,ru:&'static str,en:&'static str,a:Option<Action>,detail:String)->Row{Row::new(grid(i),ru,en,a).value(detail)}
fn back() -> Row {
    Row::new(
        rect(166., 299., 148., 30.),
        "Готово",
        "Done",
        Some(Action::Back),
    )
}
pub fn title(_: &Options) -> Vec<Row> {
    use Action::*;
    vec![
        Row::new(
            center(149.),
            "Одиночная игра",
            "Singleplayer",
            Some(Open(Page::Solo)),
        ),
        Row::new(
            center(186.),
            "Сетевая игра",
            "Multiplayer",
            Some(Open(Page::Multiplayer)),
        ),
        Row::new(center(223.), "Realms", "Realms", None),
        Row::new(
            rect(100., 265., 31., 30.),
            "Язык",
            "Language",
            Some(Open(Page::Language)),
        )
        .icon(Symbol::Language),
        Row::new(
            rect(138., 265., 98., 30.),
            "Настройки…",
            "Options…",
            Some(Open(Page::Settings)),
        ),
        Row::new(rect(244., 265., 98., 30.), "Выйти", "Quit Game", Some(Exit)),
        Row::new(
            rect(349., 265., 31., 30.),
            "Доступность",
            "Accessibility",
            Some(Open(Page::Accessibility)),
        )
        .icon(Symbol::Access),
        Row::new(rect(386., 149., 76., 29.), "Друзья", "Friends", None),
    ]
}
pub const NAMED_PAGE: usize = 4;
pub fn solo(options: &Options, builtins: [bool; 3], named: &[String], list: usize) -> Vec<Row> {
    use Action::*;
    let l = options.lang;
    let labels = [
        ("Творческий", "Creative"),
        ("Выживание", "Survival"),
        ("Учебный Рудник", "Ore practice"),
    ];
    let mut rows: Vec<_> = labels
        .into_iter()
        .enumerate()
        .map(|(i, (ru, en))| {
            Row::new(grid(i), ru, en, Some(Builtin(i))).value(if builtins[i] {
                l.text("Продолжить", "Continue")
            } else {
                l.text("Открыть шаблон", "Open starter world")
            })
        })
        .collect();
    rows.push(Row::new(
        grid(3),
        "Создать новый мир",
        "Create New World",
        Some(Open(Page::Create)),
    ));
    for (i, name) in named
        .iter()
        .skip(list * NAMED_PAGE)
        .take(NAMED_PAGE)
        .enumerate()
    {
        rows.push(
            Row::new(
                grid(i + 4),
                "Открыть мир",
                "Play World",
                Some(Named(list * NAMED_PAGE + i)),
            )
            .value(name.as_str()),
        );
    }
    if list > 0 {
        rows.push(Row::new(
            grid(8),
            "Предыдущая страница",
            "Previous page",
            Some(ListPage(-1)),
        ));
    }
    if (list + 1) * NAMED_PAGE < named.len() {
        rows.push(Row::new(
            grid(9),
            "Следующая страница",
            "Next page",
            Some(ListPage(1)),
        ));
    }
    rows.push(Row::new(
        rect(12., 299., 148., 30.),
        "Учебный сундук",
        "Practice Chest",
        Some(CratePractice),
    ));
    rows.push(Row::new(
        center(256.),
        "Ступени",
        "Practice Stairs",
        Some(StairPractice),
    ));
    rows.push(Row::new(
        rect(320., 299., 148., 30.),
        "Полублоки",
        "Practice Slabs",
        Some(SlabPractice),
    ));
    rows.push(back());
    rows
}
pub fn create(options:&Options,name:&str,survival:bool,valid:bool)->Vec<Row>{create_seeded(options,name,survival,valid,"")}
pub fn create_seeded(options: &Options, name: &str, survival: bool, valid: bool,seed:&str) -> Vec<Row> {
    use Action::*;
    let l = options.lang;
    let make = Row::new(grid(8), "Создать", "Create", Some(Create));
    vec![
        Row::new(grid(0), "Имя мира", "World Name", Some(Name)).value(name),
        Row::new(grid(1), "Режим игры", "Game Mode", Some(CycleMode)).value(if survival {
            l.text("Выживание", "Survival")
        } else {
            l.text("Творческий", "Creative")
        }),
        Row::new(grid(2), "Сложность", "Difficulty", None),
        Row::new(grid(3), "Зерно генератора", "World Seed", Some(Seed)).value(if seed.is_empty(){l.text("Случайно","Random")}else{seed}),
        Row::new(grid(4), "Тип мира", "World Type", None),
        Row::new(
            grid(5),
            "Генерировать структуры",
            "Generate Structures",
            None,
        ),
        Row::new(grid(6), "Разрешить команды", "Allow Commands", None),
        Row::new(grid(7), "Наборы данных", "Data Packs", None),
        if valid {
            make
        } else {
            make.disabled()
                .value(l.text("Укажи корректное имя", "Enter a valid world name"))
        },
        back(),
    ]
}
type Entry = (&'static str, &'static str, Option<Action>);
fn grid_rows(entries: &[Entry]) -> Vec<Row> {
    entries
        .iter()
        .enumerate()
        .map(|(i, &(ru, en, a))| Row::new(grid(i), ru, en, a))
        .chain([back()])
        .collect()
}
pub fn options_page(page: Page, prefs: &Options) -> Vec<Row> {
    use Action::*;
    use Page::*;
    let entries: &[Entry] = match page {
        Pause => &[
            ("Продолжить игру", "Back to Game", Some(Stay)),
            (
                "Настройки мира…",
                "World Options…",
                Some(Open(WorldOptions)),
            ),
            (
                "Сохранить и выйти в меню",
                "Save and Quit to Title",
                Some(Save),
            ),
            ("Выйти без сохранения", "Quit Without Saving", Some(Leave)),
            ("Друзья", "Friends", None),
        ],
        Settings => &[
            ("Графика…", "Video Settings…", Some(Open(Graphics))),
            ("Звуки…", "Music & Sounds…", Some(Open(Sounds))),
            ("Управление…", "Controls…", Some(Open(Controls))),
            ("Язык…", "Language…", Some(Open(Language))),
            (
                "Доступность…",
                "Accessibility Settings…",
                Some(Open(Accessibility)),
            ),
            ("Наборы ресурсов…", "Resource Packs…", Some(Open(Packs))),
            (
                "Внешний вид…",
                "Skin Customization…",
                Some(Open(Appearance)),
            ),
            ("Настройки чата…", "Chat Settings…", Some(Open(Chat))),
            ("Онлайн…", "Online…", Some(Open(Online))),
            ("Телеметрия…", "Telemetry…", Some(Open(Telemetry))),
            (
                "Локальные правила Рудника…",
                "Local practice rules…",
                Some(Open(LocalRules)),
            ),
        ],
        Graphics => &[
            ("Угол обзора", "Field of View", Some(Fov)),
            ("Масштаб меню", "Menu Scale", Some(Scale)),
            ("VSync", "VSync", None),
            ("Дальность прорисовки", "Render Distance", None),
            ("Дальность симуляции", "Simulation Distance", None),
            ("Предел FPS", "Max Framerate", None),
            ("Полноэкранный режим", "Fullscreen Mode", None),
            ("Качество графики", "Graphics Quality", None),
            ("Сглаживание", "Anti-aliasing", None),
            ("Яркость", "Brightness", None),
            ("Облака", "Clouds", None),
            ("Частицы", "Particles", None),
        ],
        Sounds => &[
            ("Общая громкость", "Master Volume", None),
            ("Музыка", "Music", None),
            ("Музыкальные блоки", "Jukebox / Note Blocks", None),
            ("Погода", "Weather", None),
            ("Блоки", "Blocks", None),
            ("Враждебные существа", "Hostile Creatures", None),
            ("Дружелюбные существа", "Friendly Creatures", None),
            ("Игроки", "Players", None),
            ("Окружение", "Ambient / Environment", None),
            ("Интерфейс", "Interface", None),
            ("Устройство вывода", "Audio Device", None),
            ("Субтитры", "Subtitles", None),
        ],
        Controls => &[
            ("Назначение клавиш…", "Key Binds…", Some(Open(Bindings))),
            ("Мышь…", "Mouse Settings…", Some(Open(Mouse))),
            ("Автопрыжок", "Auto-Jump", None),
            ("Режим приседания", "Sneak Mode", None),
            ("Режим бега", "Sprint Mode", None),
        ],
        Language => &[
            (
                "Русский (Россия)",
                "Русский (Россия)",
                Some(SetLang(Lang::Ru)),
            ),
            ("English (US)", "English (US)", Some(SetLang(Lang::En))),
            ("Другие языки", "Other languages", None),
            ("Шрифт Unicode", "Force Unicode Font", None),
        ],
        Accessibility => &[
            ("Диктор", "Narrator", None),
            ("Субтитры", "Subtitles", None),
            ("Высокая контрастность", "High Contrast", None),
            ("Движение панорамы", "Panorama Motion", None),
            ("Наклон от урона", "Damage Tilt", None),
            ("Мерцание неба", "Sky Flashes", None),
            ("Эффекты искажения", "Distortion Effects", None),
            ("Эффекты угла обзора", "FOV Effects", None),
            ("Время уведомлений", "Notification Time", None),
            ("Длительность подсказок", "Tooltip Delay", None),
        ],
        Packs => &[
            (
                "Открыть папку наборов",
                "Open Pack Folder",
                Some(OpenPackFolder),
            ),
            ("Модели, GUI и анимация", "Models, GUI & Animations", None),
        ],
        Appearance => &[
            ("Плащ", "Cape", None),
            ("Куртка", "Jacket", None),
            ("Левый рукав", "Left Sleeve", None),
            ("Правый рукав", "Right Sleeve", None),
            ("Левая штанина", "Left Pants Leg", None),
            ("Правая штанина", "Right Pants Leg", None),
            ("Головной убор", "Hat", None),
            ("Основная рука", "Main Hand", None),
        ],
        Chat => &[
            ("Показ чата", "Chat Visibility", None),
            ("Цвета", "Colors", None),
            ("Ссылки", "Web Links", None),
            ("Подтверждать ссылки", "Prompt on Links", None),
            ("Прозрачность", "Chat Opacity", None),
            ("Масштаб чата", "Chat Scale", None),
            ("Ширина", "Width", None),
            ("Высота в фокусе", "Focused Height", None),
            ("Высота вне фокуса", "Unfocused Height", None),
            ("Интервал строк", "Line Spacing", None),
            ("Фон текста", "Text Background", None),
        ],
        Online => &[
            ("Друзья", "Friends", None),
            ("Присутствие", "Presence", None),
            ("Приглашения", "Invitations", None),
            ("Уведомления", "Notifications", None),
            ("Заблокированные игроки", "Blocked Players", None),
            ("Приватность Xbox", "Xbox Settings", None),
        ],
        Multiplayer => &[
            ("Список серверов", "Server List", None),
            ("Подключиться", "Join Server", None),
            ("Прямое подключение", "Direct Connection", None),
            ("Добавить сервер", "Add Server", None),
            ("Изменить", "Edit", None),
            ("Удалить", "Delete", None),
            ("Обновить список", "Refresh", None),
        ],
        WorldOptions => &[
            ("Режим мира по умолчанию", "Default Game Mode", None),
            ("Личный режим игры", "Personal Game Mode", None),
            ("Разрешить команды", "Allow Commands", None),
            ("Сложность", "Difficulty", None),
            ("Правила игры…", "Edit Game Rules…", Some(Open(GameRules))),
            ("Ограничения", "Restrictions", None),
            (
                "Сетевая игра…",
                "Multiplayer…",
                Some(Open(WorldMultiplayer)),
            ),
        ],
        WorldMultiplayer => &[
            ("Локальная сеть", "LAN", None),
            ("Порт", "Port", None),
            ("Доступ к командам", "Command Access", None),
            ("Принудительный режим", "Force Game Mode", None),
        ],
        GameRules => &[
            ("Цикл дня и ночи", "Daylight Cycle", None),
            ("Появление мобов", "Mob Spawning", None),
            ("Сохранение инвентаря", "Keep Inventory", None),
            ("Огонь", "Fire Tick", None),
            ("Погода", "Weather Cycle", None),
        ],
        Bindings => &[
            ("Переназначить клавиши", "Remap Key Binds", None),
            ("Сбросить назначения", "Reset Bindings", None),
        ],
        Mouse => &[
            ("Чувствительность", "Sensitivity", None),
            ("Инверсия мыши", "Invert Mouse", None),
            ("Скорость прокрутки", "Scroll Sensitivity", None),
            ("Необработанный ввод", "Raw Input", None),
        ],
        Telemetry => &[
            ("Данные использования", "Usage Data", None),
            ("Просмотреть журнал", "View Data", None),
        ],
        LocalRules => &[
            (
                "Загрузить локальный пакет",
                "Load Local Package",
                Some(LoadRules),
            ),
            (
                "Вернуть встроенные правила",
                "Use Built-in Rules",
                Some(ResetRules),
            ),
        ],
        _ => &[],
    };
    let mut result = grid_rows(entries);
    if page == Pause {
        result.pop();
    }
    if page == Graphics {
        result[0].detail = format!("{}°", prefs.fov);
        result[1].detail = format!("{}%", prefs.scale);
    }
    if page == Language {
        result[usize::from(prefs.lang == Lang::En)].detail =
            prefs.lang.text("Выбрано", "Selected").into();
    }
    result
}
pub fn heading(p: Page) -> Label {
    let (ru, en) = match p {
        Page::Title => ("Главное меню", "Main Menu"),
        Page::Solo => ("Одиночная игра", "Singleplayer"),
        Page::Create => ("Создание мира", "Create New World"),
        Page::Settings => ("Настройки", "Options"),
        Page::Graphics => ("Графика", "Video Settings"),
        Page::Sounds => ("Звуки и музыка", "Music & Sounds"),
        Page::Controls => ("Управление", "Controls"),
        Page::Language => ("Язык", "Language"),
        Page::Accessibility => ("Доступность", "Accessibility Settings"),
        Page::Packs => ("Наборы ресурсов", "Resource Packs"),
        Page::Appearance => ("Внешний вид", "Skin Customization"),
        Page::Chat => ("Настройки чата", "Chat Settings"),
        Page::Online => ("Онлайн", "Online Options"),
        Page::Multiplayer => ("Сетевая игра", "Multiplayer"),
        Page::WorldOptions => ("Настройки мира", "World Options"),
        Page::Pause => ("Пауза", "Game Menu"),
        Page::WorldMultiplayer => ("Мир: сетевая игра", "World Multiplayer"),
        Page::GameRules => ("Правила мира", "Game Rules"),
        Page::Bindings => ("Клавиши", "Key Binds"),
        Page::Mouse => ("Мышь", "Mouse Settings"),
        Page::Telemetry => ("Телеметрия", "Telemetry"),
        Page::LocalRules => ("Правила Рудника", "Local Practice Rules"),
    };
    Label::new(ru, en)
}

#[cfg(test)]
mod crate_entry_tests {
    use super::*;

    #[test]
    fn chest_lesson_is_reachable_without_displacing_worlds_or_done() {
        let named = (0..5).map(|i| format!("Example {i}")).collect::<Vec<_>>();
        for list in [0, 1] {
            let rows = solo(&Options::default(), [false; 3], &named, list);
            let demo = rows.iter().position(|row| row.label.ru == "Учебный сундук");
            assert!(demo.is_some_and(|demo| rows[demo].enabled && rows[demo].action.is_some()));
            let demo = demo.unwrap();
            for i in 0..rows.len() {
                if i != demo {
                    assert!(rows[i].place.intersect(rows[demo].place).is_none());
                }
            }
            for (w, h) in [(550., 420.), (1280., 720.), (1920., 1080.)] {
                for scale in [85, 100, 115] {
                    let layout = Layout::new(w, h, scale);
                    let at = layout.rect(rows[demo].place).center();
                    assert_eq!(row_at(&rows, &layout, at), Some(demo));
                }
            }
        }
    }
}
