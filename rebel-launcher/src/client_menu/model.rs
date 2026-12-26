use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Title,
    Solo,
    Create,
    EditWorld,
    DeleteConfirm,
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
    PlaySelected,
    RecreateSelected,
    EditSelected,
    DeleteSelected,
    ConfirmDelete,
    CommitEdit,
    Tab(CreateTab),
    ListPage(i8),
    SetLang(Lang),
    Fov,
    Scale,
    ToggleViewBobbing,
    Name,
    Seed,
    WorldSearch,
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
pub enum CreateTab { #[default] Game, World, More }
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
    Friends,
}
#[derive(Clone)]
pub struct Row {
    pub action: Option<Action>,
    pub label: Label,
    pub detail: String,
    pub place: Rect,
    pub icon: Option<Symbol>,
    pub enabled: bool,
    pub id: String,
    pub selected: bool,
    pub custom_label: Option<String>,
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
            id: String::new(),
            selected: false,
            custom_label: None,
        }
    }
    fn value(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }
    pub fn id(mut self,id:impl Into<String>)->Self{self.id=id.into();self}
    fn selected(mut self,selected:bool)->Self{self.selected=selected;self}
    fn custom(mut self,label:impl Into<String>)->Self{self.custom_label=Some(label.into());self}
    pub fn visible_label(&self,lang:Lang)->&str{self.custom_label.as_deref().unwrap_or_else(||self.label.get(lang))}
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
    pub view_bobbing: bool,
}
pub const FOV_STEPS: [u16; 10] = [30, 40, 45, 50, 60, 70, 80, 90, 100, 110];
pub const MENU_SCALES: [u16; 3] = [85, 100, 115];
impl Default for Options {
    fn default() -> Self {
        Self {
            lang: Lang::Ru,
            fov: 70,
            scale: 100,
            view_bobbing: true,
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
    pub fn toggle_view_bobbing(&mut self) {
        self.view_bobbing = !self.view_bobbing;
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
pub(super) fn binding_done()->Row{back().id("bindings.done")}
pub(super) fn binding_row(i:usize,ru:&'static str,en:&'static str,a:Option<Action>,detail:String)->Row{
    let id=match a{Some(Action::KeyChange(n))=>format!("bindings.key.{n}"),Some(Action::KeyPage(-1))=>"bindings.prev".into(),Some(Action::KeyPage(_))=>"bindings.next".into(),Some(Action::KeyReset)=>"bindings.reset".into(),_=>format!("bindings.disabled.{i}")};
    Row::new(grid(i),ru,en,a).value(detail).id(id)
}
fn back() -> Row {
    Row::new(
        rect(166., 299., 148., 30.),
        "Готово",
        "Done",
        Some(Action::Back),
    )
}
/// The ordinary Title does not close the application on Escape. A first
/// Singleplayer visit bypasses Select World only after a successful scan.
pub fn escape_action(page:Page)->Option<Action>{
    (page!=Page::Title).then_some(Action::Back)
}
pub fn singleplayer_target(world_count:usize)->Page{
    if world_count==0{Page::Create}else{Page::Solo}
}
impl CreateTab{
    pub fn step(self,reverse:bool)->Self{
        let tabs=[Self::Game,Self::World,Self::More];
        let i=tabs.iter().position(|&t|t==self).unwrap();
        tabs[(i+if reverse{2}else{1})%3]
    }
    pub fn numbered(i:usize)->Option<Self>{
        [Self::Game,Self::World,Self::More].get(i).copied()
    }
}
pub fn title(_: &Options) -> Vec<Row> {
    use Action::*;
    // Three main actions, centered icon row, then two equal footer actions.
    // Local art and spacing; not a reproduction of protected UI sprites.
    vec![
        Row::new(center(126.),"Одиночная игра","Singleplayer",Some(Open(Page::Solo))).id("title.singleplayer"),
        Row::new(center(164.),"Сетевая игра","Multiplayer",None).id("title.multiplayer"),
        Row::new(center(202.),"Minecraft Realms","Minecraft Realms",None).id("title.realms"),
        Row::new(rect(191.,240.,30.,30.),"Друзья","Friends",None).icon(Symbol::Friends).id("title.friends"),
        Row::new(rect(225.,240.,30.,30.),"Смена языка","Language...",Some(Open(Page::Language))).icon(Symbol::Language).id("title.language"),
        Row::new(rect(259.,240.,30.,30.),"Специальные возможности","Accessibility Settings...",Some(Open(Page::Accessibility))).icon(Symbol::Access).id("title.accessibility"),
        Row::new(rect(100.,278.,136.,30.),"Настройки...","Options...",Some(Open(Page::Settings))).id("title.settings"),
        Row::new(rect(244.,278.,136.,30.),"Выйти из игры","Quit Game",Some(Exit)).id("title.quit"),
    ]
}
pub const NAMED_PAGE: usize=4;
pub const SOLO_LIST:Rect=Rect::new(36.,110.,408.,136.);
/// An actual existing save row; filtering does not change its absolute index.
#[derive(Clone,Debug)]
pub struct WorldRow {pub name:String,pub detail:String,pub managed:bool}
pub fn world_matches(name:&str,folder:&str,query:&str)->bool{
    let q=query.to_lowercase();
    name.to_lowercase().contains(&q)||folder.to_lowercase().contains(&q)
}
pub fn list_scroll(start:usize,matching_count:usize,delta:i32)->usize{
    start.saturating_add_signed(delta as isize).min(matching_count.saturating_sub(NAMED_PAGE))
}
pub fn solo_filtered(options:&Options,named:&[WorldRow],matching:&[usize],start:usize,selected:Option<usize>,can_recreate:bool,query:&str)->Vec<Row>{
    use Action::*;
    let l=options.lang;
    let mut rows=vec![Row::new(rect(100.,77.,280.,27.),"Поиск...","Search...",Some(WorldSearch))
        .value(query).id("solo.search")];
    let displayed=matching.iter().skip(start).take(NAMED_PAGE);
    for (row,&i) in displayed.enumerate(){
        if let Some(world)=named.get(i){
            rows.push(Row::new(rect(42.,110.+row as f32*34.,390.,32.),"Мир","World",Some(Named(i)))
                .custom(world.name.as_str()).value(world.detail.as_str()).selected(selected==Some(i)).id(format!("solo.world.{i}")));
        }
    }
    let chosen=selected.filter(|i|matching.iter().skip(start).take(NAMED_PAGE).any(|v|v==i)).and_then(|i|named.get(i));
    let managed=chosen.is_some_and(|w|w.managed);
    let mut play=Row::new(rect(36.,251.,200.,30.),"Играть в выбранном мире","Play Selected World",Some(PlaySelected)).id("solo.play");
    play.enabled=chosen.is_some();
    rows.push(play);
    rows.push(Row::new(rect(244.,251.,200.,30.),"Создать новый мир","Create New World",Some(Open(Page::Create))).id("solo.create"));
    let mut edit=Row::new(rect(36.,288.,96.,30.),"Настроить","Edit",Some(EditSelected)).id("solo.edit");
    let mut delete=Row::new(rect(140.,288.,96.,30.),"Удалить","Delete",Some(DeleteSelected)).id("solo.delete");
    edit.enabled=managed;delete.enabled=managed;
    let recreate=Row::new(rect(244.,288.,96.,30.),"Пересоздать","Re-Create",Some(RecreateSelected)).id("solo.recreate");
    rows.extend([edit,delete,if managed&&can_recreate{recreate}else if chosen.is_some(){recreate.disabled().value(l.text("Недоступно","Unavailable"))}else{recreate.disabled()},
        Row::new(rect(348.,288.,96.,30.),"Назад","Back",Some(Back)).id("solo.back")]);
    rows
}
// Compatibility wrapper for menu-model tests, using the ordinary unfiltered list.
pub fn solo(o:&Options,named:&[WorldRow],start:usize,selected:Option<usize>,can_recreate:bool)->Vec<Row>{
    solo_filtered(o,named,&(0..named.len()).collect::<Vec<_>>(),start,selected,can_recreate,"")
}
pub fn create_seeded(o:&Options,name:&str,survival:bool,valid:bool,seed:&str,tab:CreateTab)->Vec<Row>{
    use Action::*;
    let l=o.lang;
    let mut rows=vec![
        Row::new(rect(36.,77.,132.,28.),"Игра","Game",Some(Tab(CreateTab::Game))).selected(tab==CreateTab::Game).id("create.tab.game"),
        Row::new(rect(174.,77.,132.,28.),"Мир","World",Some(Tab(CreateTab::World))).selected(tab==CreateTab::World).id("create.tab.world"),
        Row::new(rect(312.,77.,132.,28.),"Прочее","More",Some(Tab(CreateTab::More))).selected(tab==CreateTab::More).id("create.tab.more"),
    ];
    match tab{
        CreateTab::Game=>rows.extend([
            Row::new(rect(100.,115.,280.,37.),"Название мира","World Name",Some(Name)).value(name).id("create.name"),
            Row::new(rect(100.,160.,280.,34.),"Режим игры","Game Mode",Some(CycleMode)).value(if survival{l.text("Выживание","Survival")}else{l.text("Творческий","Creative")}).id("create.mode"),
            Row::new(rect(100.,201.,280.,34.),"Сложность","Difficulty",None).value(l.text("Нормальная · не настраивается","Normal · fixed")).id("create.difficulty"),
            Row::new(rect(100.,242.,280.,34.),"Использование читов","Allow Commands",None).id("create.commands"),
        ]),
        CreateTab::World=>rows.extend([
            Row::new(rect(36.,115.,200.,34.),"Тип мира","World Type",None).value(l.text("Нормальный · фиксирован","Default · fixed")).id("create.worldtype"),
            Row::new(rect(244.,115.,200.,34.),"Настроить","Customize",None).id("create.customize"),
            Row::new(rect(36.,157.,408.,38.),"Ключ для генератора мира","World Seed",Some(Seed)).value(if seed.is_empty(){l.text("Случайно","Random")}else{seed}).id("create.seed"),
            Row::new(rect(36.,203.,408.,32.),"Генерация строений","Generate Structures",None).id("create.structures"),
            Row::new(rect(36.,242.,408.,32.),"Бонусный сундук","Bonus Chest",None).id("create.bonus_chest"),
        ]),
        CreateTab::More=>rows.extend([
            Row::new(rect(100.,119.,280.,38.),"Игровые правила","Game Rules",None).id("create.gamerules"),
            Row::new(rect(100.,168.,280.,38.),"Эксперименты","Experiments",None).id("create.experiments"),
            Row::new(rect(100.,217.,280.,38.),"Наборы данных","Data Packs",None).id("create.datapacks"),
        ]),
    }
    let make=Row::new(rect(36.,288.,200.,30.),"Создать новый мир","Create New World",Some(Create)).id("create.commit");
    rows.push(if valid{make}else{make.disabled().value(l.text("Введите имя мира","Enter a world name"))});
    rows.push(Row::new(rect(244.,288.,200.,30.),"Отмена","Cancel",Some(Back)).id("create.back"));
    rows
}
pub fn create(o:&Options,name:&str,survival:bool,valid:bool)->Vec<Row>{create_seeded(o,name,survival,valid,"",CreateTab::Game)}
pub fn edit_world(_: &Options,name:&str,valid:bool)->Vec<Row>{
    let mut save=Row::new(rect(36.,288.,200.,30.),"Сохранить","Save",Some(Action::CommitEdit)).id("edit.save");
    save.enabled=valid;
    vec![
        Row::new(rect(100.,118.,280.,42.),"Название мира","World Name",Some(Action::Name)).value(name).id("edit.name"),
        save,Row::new(rect(244.,288.,200.,30.),"Отмена","Cancel",Some(Action::Back)).id("edit.cancel")
    ]
}
pub fn delete_confirm(_: &Options,_:&str)->Vec<Row>{
    vec![
        Row::new(rect(36.,288.,200.,30.),"Удалить","Delete",Some(Action::ConfirmDelete)).id("delete.confirm"),
        Row::new(rect(244.,288.,200.,30.),"Отмена","Cancel",Some(Action::Back)).id("delete.cancel"),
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
            ("Настройки графики…","Video Settings…",Some(Open(Graphics))),
            ("Управление…","Controls…",Some(Open(Controls))),
            ("Язык…","Language…",Some(Open(Language))),
            ("Наборы ресурсов…","Resource Packs…",Some(Open(Packs))),
            ("Звуки и музыка…","Music & Sounds…",None),
            ("Доступность…","Accessibility Settings…",Some(Open(Accessibility))),
            ("Внешний вид…","Skin Customization…",None),
        ],
        Graphics => &[
            ("Угол обзора","Field of View",Some(Fov)),
            ("Масштаб интерфейса","GUI Scale",Some(Scale)),
            ("Дальность прорисовки","Render Distance",None),
            ("Частота кадров","Max Framerate",None),
            ("VSync","VSync",None),
            ("Полноэкранный режим","Fullscreen Mode",None),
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
            ("Назначение клавиш…","Key Binds…",Some(Open(Bindings))),
            ("Мышь…","Mouse Settings…",None),
            ("Автопрыжок","Auto-Jump",None),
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
            ("Покачивание камеры", "View Bobbing", Some(ToggleViewBobbing)),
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
    if page == Accessibility {
        if let Some(row)=result.iter_mut().find(|r|r.action==Some(ToggleViewBobbing)){
            row.detail=if prefs.view_bobbing {prefs.lang.text("Вкл.","On")}else{prefs.lang.text("Выкл.","Off")}.into();
        }
    }
    if page == Language {
        result[usize::from(prefs.lang == Lang::En)].detail =
            prefs.lang.text("Выбрано", "Selected").into();
    }
    for (i,row) in result.iter_mut().enumerate(){
        row.id=match (page,row.action){
            (Settings,Some(Open(Graphics)))=>"settings.graphics".into(),
            (Settings,Some(Open(Controls)))=>"settings.controls".into(),
            (Settings,Some(Open(Language)))=>"settings.language".into(),
            (Settings,Some(Open(Packs)))=>"settings.packs".into(),
            (Settings,Some(Open(Accessibility)))=>"settings.accessibility".into(),
            (Accessibility,Some(ToggleViewBobbing))=>"accessibility.view_bobbing".into(),
            (Graphics,Some(Fov))=>"graphics.fov".into(),
            (Graphics,Some(Scale))=>"graphics.scale".into(),
            (Language,Some(SetLang(Lang::Ru)))=>"language.ru".into(),
            (Language,Some(SetLang(Lang::En)))=>"language.en".into(),
            (Controls,Some(Open(Bindings)))=>"controls.bindings".into(),
            (Packs,Some(OpenPackFolder))=>"packs.folder".into(),
            (_,Some(Back))=>format!("{}.done",screen_id(page)),
            _=>format!("{}.option.{i}",screen_id(page)),
        }
    }
    result
}
pub fn heading(p: Page) -> Label {
    let (ru, en) = match p {
        Page::Title => ("Главное меню", "Main Menu"),
        Page::Solo => ("Выбор мира", "Select World"),
        Page::Create => ("Создать новый мир", "Create New World"),
        Page::EditWorld => ("Настройка мира","Edit World"),
        Page::DeleteConfirm => ("Удаление мира","Delete World"),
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

pub fn screen_id(p:Page)->&'static str{
    match p{
        Page::Title=>"title",Page::Solo=>"solo",Page::Create=>"create",Page::EditWorld=>"editworld",Page::DeleteConfirm=>"deleteconfirm",
        Page::Settings=>"settings",Page::Graphics=>"graphics",Page::Sounds=>"sounds",Page::Controls=>"controls",Page::Language=>"language",
        Page::Accessibility=>"accessibility",Page::Packs=>"packs",Page::Appearance=>"appearance",Page::Chat=>"chat",Page::Online=>"online",
        Page::Multiplayer=>"multiplayer",Page::Pause=>"pause",Page::WorldOptions=>"worldoptions",Page::WorldMultiplayer=>"worldmultiplayer",
        Page::GameRules=>"gamerules",Page::Bindings=>"bindings",Page::Mouse=>"mouse",Page::Telemetry=>"telemetry",Page::LocalRules=>"localrules",
    }
}
#[cfg(test)]
mod normal_menu_tests{
    use super::*;
    #[test]fn no_practice_and_selection_gates_actions(){
        let opt=Options::default();
        let worlds=vec![WorldRow{name:"Real save".into(),detail:"Survival".into(),managed:true}];
        let rows=solo(&opt,&worlds,0,None,false);
        assert!(!rows.iter().find(|r|r.id=="solo.play").unwrap().enabled);
        assert!(!rows.iter().any(|r|matches!(r.action,Some(Action::Builtin(_)|Action::CratePractice|Action::SlabPractice|Action::StairPractice))));
        let chosen=solo(&opt,&worlds,0,Some(0),false);
        assert!(chosen.iter().find(|r|r.id=="solo.play").unwrap().enabled);
        assert!(chosen.iter().find(|r|r.id=="solo.world.0").unwrap().selected);
        assert!(!chosen.iter().find(|r|r.id=="solo.recreate").unwrap().enabled);
    }
}
