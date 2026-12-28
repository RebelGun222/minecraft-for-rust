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
    KeyChange(usize), KeyResetOne(usize), KeyReset,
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
    Fov, SetFov(u16),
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
    #[cfg(feature="candidate-pack-stack264")] PackSearch,
    #[cfg(feature="candidate-pack-stack264")] PackFocus(usize,usize),
    #[cfg(feature="candidate-pack-stack264")] PackOp(usize,usize,i8),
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
    pub fov_value: Option<u16>,
}
impl Row {
    pub fn show_fov(&mut self, value:u16, lang:Lang) {
        self.fov_value=Some(value);
        self.detail=match value {
            70=>lang.text("Нормально","Normal").to_owned(),110=>lang.text("Quake-про","Quake Pro").to_owned(),
            n=>n.to_string()
        };
    }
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
            fov_value: None,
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
// Pinned 26.4 donor: 80 integer increments over [30,110], not ten presets.
pub fn fov_handle_x264(r:Rect,scale:f32,value:u16)->f32{
    let inset=(4.*scale).min(r.w*0.5);
    r.x+inset+((value.clamp(30,110)-30)as f32/80.)*(r.w-2.*inset)
}
pub fn fov_at_x264(r:Rect,scale:f32,x:f32)->u16{
    let first=fov_handle_x264(r,scale,30);let last=fov_handle_x264(r,scale,110);
    if last<=first||!x.is_finite(){return 70}
    30+(((x-first)/(last-first)).clamp(0.,1.)*80.).round() as u16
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
pub(super) fn binding_change(y:f32,ru:&'static str,en:&'static str,a:usize,detail:String)->Row{
    Row::new(rect(278.,y,91.,19.),ru,en,Some(Action::KeyChange(a))).value(detail)
}
pub(super) fn binding_reset_one(y:f32,a:usize,changed:bool)->Row{
    let mut reset=Row::new(rect(375.,y,61.,19.),"Сброс","Reset",Some(Action::KeyResetOne(a)));
    reset.enabled=changed;
    reset
}
pub(super) fn binding_reset_all(changed:bool)->Row{
    let mut reset=Row::new(rect(88.,299.,148.,30.),"Сбросить настройки","Reset Keys",Some(Action::KeyReset)).id("bindings.reset");
    reset.enabled=changed;
    reset
}
pub(super) fn binding_done()->Row{
    Row::new(rect(244.,299.,148.,30.),"Готово","Done",Some(Action::Back)).id("bindings.done")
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
// The ordinary options tree is an explicit, semantic control list. A disabled
// original category does not lead to a synthetic submenu of fake settings.
type OptionEntry = (&'static str, &'static str, &'static str, Option<Action>);
fn option_rows(page: Page, entries: &[OptionEntry]) -> Vec<Row> {
    let mut rows:Vec<_>=entries.iter().enumerate().map(|(i,&(id,ru,en,action))|
        Row::new(grid(i),ru,en,action).id(format!("{}.{}",screen_id(page),id))
    ).collect();
    rows.push(back().id(format!("{}.done",screen_id(page))));
    rows
}
pub fn options_page(page: Page, prefs: &Options) -> Vec<Row> {
    use Action::*;
    use Page::*;
    // 26.3 final documented Online in Options regardless of origin.
    // Horizon 26.4 pinned source is a secondary composition witness only.
    let entries: &[OptionEntry] = match page {
        Settings => &[
            ("fov","Поле зрения","FOV",Some(Fov)),
            ("online","Онлайн...","Online...",Some(Open(Online))),
            ("appearance","Внешний вид...","Skin Customization...",None),
            ("sounds","Музыка и звуки...","Music & Sounds...",None),
            ("graphics","Настройки графики...","Video Settings...",Some(Open(Graphics))),
            ("controls","Управление...","Controls...",Some(Open(Controls))),
            ("language","Язык...","Language...",Some(Open(Language))),
            ("chat","Настройки чата...","Chat Settings...",None),
            ("packs","Наборы ресурсов...","Resource Packs...",Some(Open(Packs))),
            ("accessibility","Специальные возможности...","Accessibility Settings...",Some(Open(Accessibility))),
            ("telemetry","Собираемые данные...","Telemetry Data...",None),
            ("credits","Титры и атрибуции...","Credits & Attribution...",None),
        ],
        Graphics => &[
            ("max_framerate","Частота кадров","Max Framerate",None),
            ("vsync","V-Sync","VSync",None),
            ("scale","Интерфейс","GUI Scale",Some(Scale)),
            ("fullscreen","Полноэкранный режим","Fullscreen",None),
            ("graphics_api","Графический API","Graphics API",None),
            ("render_distance","Прорисовка","Render Distance",None),
        ],
        Controls => &[
            ("mouse","Настройки мыши...","Mouse Settings...",None),
            ("bindings","Назначение клавиш...","Key Binds...",Some(Open(Bindings))),
            ("auto_jump","Автопрыжок","Auto-Jump",None),
        ],
        Language => &[
            ("en","English (US)","English (US)",Some(SetLang(Lang::En))),
            ("ru","Русский (Россия)","Русский (Россия)",Some(SetLang(Lang::Ru))),
            // The original Font Settings opens a separate screen; do not claim
            // a functional Unicode/font option or invent "Other languages".
            ("font","Настройки шрифта...","Font Settings...",None),
        ],
        Accessibility => &[
            ("narrator","Диктор","Narrator",None),
            ("controls","Управление...","Controls...",Some(Open(Controls))),
            ("subtitles","Субтитры","Subtitles",None),
            ("high_contrast","Контрастный режим","High Contrast",None),
            ("notification_time","Время уведомления","Notification Time",None),
            ("view_bobbing","Покачивание камеры","View Bobbing",Some(ToggleViewBobbing)),
            ("distortion","Эффекты укачивания","Distortion Effects",None),
            ("fov_effects","Эффекты поля зрения","FOV Effects",None),
            ("damage_tilt","Наклон при уроне","Damage Tilt",None),
            ("hide_lightning","Скрывать зарницы","Hide Lightning Flashes",None),
            ("panorama_speed","Вращение фона","Panorama Speed",None),
        ],
        Packs => &[
            ("folder","Папка с наборами","Open Pack Folder",Some(OpenPackFolder)),
        ],
        Online => &[
            // Original online categories, no account/network functions are
            // available in this build. Visibility moved to Friends in 26.4.
            ("friends_list","Список друзей","Friends List",None),
            ("in_game_notification","Уведомления в игре","In-Game Notification",None),
            ("allow_requests","Получение запросов","Allow Requests",None),
            ("xbox_settings","Настройки Xbox...","Xbox Settings...",None),
            ("server_listing","Показывать в списках","Allow Server Listing",None),
            ("realms_notifications","Новости и приглашения","Realms Notifications",None),
        ],
        WorldOptions => &[
            // Official 26.3: one screen, General then Multiplayer. None of
            // these settings currently edits the live world; no fake toggle.
            ("default_game_mode","Стандартный режим игры","Default Game Mode",None),
            ("personal_game_mode","Личный режим игры","Personal Game Mode",None),
            ("allow_commands","Разрешить команды","Allow Commands",None),
            ("difficulty","Сложность","Difficulty",None),
            ("game_rules","Правила игры...","Edit Game Rules...",None),
            ("restrictions","Ограничения","Restrictions",None),
            ("lan","Локальная сеть","LAN",None),
            ("port","Порт","Port",None),
            ("command_access","Доступ к командам","Command Access",None),
            ("force_game_mode","Менять режим при входе","Force Game Mode",None),
        ],
        // Explicit historical practice-only entry; never linked from the
        // ordinary game's Options or Pause screens.
        LocalRules => &[
            ("option.0","Загрузить локальный пакет","Load Local Package",Some(LoadRules)),
            ("option.1","Вернуть встроенные правила","Use Built-in Rules",Some(ResetRules)),
        ],
        // Unimplemented categories have a disabled original entry above, not
        // an unreachable fabricated page (old WorldMultiplayer/Rules etc.).
        _ => &[],
    };
    let mut result=option_rows(page,entries);
    match page {
        Settings if cfg!(feature="candidate-menu-slider264") => result[0].show_fov(prefs.fov,prefs.lang),
        Settings => result[0].detail=format!("{}°",prefs.fov),
        Graphics => {
            for (i,row) in result.iter_mut().take(entries.len()).enumerate() {
                row.place=if i<5 {rect(36.+(i%2) as f32*208.,91.+(i/2) as f32*35.,200.,30.)}
                    else {rect(36.,211.,200.,30.)};
            }
            result[2].detail=format!("{}%",prefs.scale);
        }
        Accessibility => {
            if let Some(row)=result.iter_mut().find(|r|r.action==Some(ToggleViewBobbing)){
                row.detail=if prefs.view_bobbing{prefs.lang.text("Вкл.","On")}else{prefs.lang.text("Выкл.","Off")}.into();
            }
        }
        Language => {
            for (i,row) in result.iter_mut().take(2).enumerate(){
                row.place=rect(100.,77.+35.*i as f32,280.,30.);
                row.selected=row.action==Some(SetLang(prefs.lang));
                if row.selected{row.detail=prefs.lang.text("Выбрано","Selected").into();}
            }
            result[2].place=rect(36.,299.,200.,30.);
            result[3].place=rect(244.,299.,200.,30.);
        }
        WorldOptions => {
            for (i,row) in result.iter_mut().take(entries.len()).enumerate(){
                let (j,y)=if i<6 {(i,91.)}else{(i-6,211.)};
                row.place=rect(36.+(j%2) as f32*208.,y+(j/2) as f32*35.,200.,30.);
            }
        }
        Online => {
            for (i,row) in result.iter_mut().take(entries.len()).enumerate(){
                row.place=if i<4{rect(36.+(i%2) as f32*208.,91.+(i/2) as f32*35.,200.,30.)}
                    else {rect(36.+(i%2) as f32*208.,211.,200.,30.)};
            }
        }
        _=>{}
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
        Page::Packs if cfg!(feature="candidate-pack-stack264") => ("Выбор наборов ресурсов","Select Resource Packs"),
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
// Cross-check the actual ordinary row constructor against the independently
// consumed machine-readable audit, not a synthetic native proof.
#[cfg(test)]
pub(super) fn check_audit_rows(page:Page,context:&str,rows:&[Row]){
    let text=include_str!("../../../docs/menus/controls-pause-settings264.tsv");
    let mut lines=text.lines();
    let names:Vec<_>=lines.next().unwrap().split('\t').collect();
    let col=|key:&str|names.iter().position(|n|*n==key).unwrap();
    let mut expected:Vec<_>=lines.map(|line|line.split('\t').collect::<Vec<_>>())
        .filter(|v|v[col("screen")]==screen_id(page)&&v[col("context")]==context&&v[col("decision")]=="keep")
        .collect();
    expected.sort_by_key(|v|v[col("order")].parse::<usize>().unwrap());
    assert_eq!(rows.len(),expected.len(),"{page:?}/{context}");
    for (i,(r,v)) in rows.iter().zip(expected).enumerate(){
        assert_eq!(v[col("order")].parse::<usize>().unwrap(),i);
        assert_eq!(r.id,v[col("id")],"{page:?}/{context}/{i}");
        assert_eq!(r.visible_label(Lang::En),v[col("label_en")],"{page:?}/{context}/{}",r.id);
        assert_eq!(r.visible_label(Lang::Ru),v[col("label_ru")],"{page:?}/{context}/{}",r.id);
        if v[col("enabled")]!="-"{
            assert_eq!(r.enabled,v[col("enabled")]=="true","{page:?}/{context}/{}",r.id);
        }
    }
}
#[cfg(test)]
mod pause_options_contract_tests{
    use super::*;
    #[test]
    fn actual_settings_controls_match_documented_audit_and_fit(){
        let prefs=Options::default();
        for page in [Page::Settings,Page::Graphics,Page::Controls,Page::Language,
            Page::Accessibility,Page::Packs,Page::Online,Page::WorldOptions]{
            let rows=options_page(page,&prefs);
            if page!=Page::WorldOptions{check_audit_rows(page,"origin=title",&rows);}
            check_audit_rows(page,"origin=pause;mode=singleplayer",&rows);
            for (w,h) in [(640.,360.),(1000.,680.),(1920.,1080.)]{
                for scale in MENU_SCALES{
                    let layout=Layout::new(w,h,scale);
                    for (i,row) in rows.iter().enumerate(){
                        let r=layout.rect(row.place);
                        assert!(r.x>=0.&&r.y>=0.&&r.right()<=w&&r.bottom()<=h);
                        assert_eq!(row_at(&rows,&layout,r.center()),row.enabled.then_some(i));
                        assert!(rows.iter().skip(i+1).all(|v|!row.place.overlaps(&v.place)));
                    }
                }
            }
        }
        let options=options_page(Page::Settings,&prefs);
        assert!(options.iter().any(|r|r.id=="settings.fov"&&r.action==Some(Action::Fov)));
        assert!(options.iter().any(|r|r.id=="settings.online"&&r.action==Some(Action::Open(Page::Online))));
        assert!(options_page(Page::Accessibility,&prefs).iter().any(|r|r.id=="accessibility.controls"&&r.enabled));
        assert!(options_page(Page::Language,&prefs).iter().all(|r|!r.visible_label(Lang::En).contains("Other languages")));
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
