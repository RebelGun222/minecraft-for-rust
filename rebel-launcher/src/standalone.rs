use std::{
    ffi::OsStr,
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    process::Command,
};

pub const GAME_FLAG: &str = "--atomic-game";

pub const SURVIVAL_FLAG: &str = "--atomic-survival";
pub const MENU_FLAG: &str = "--atomic-menu";
pub const PRACTICE_FLAG: &str = "--atomic-mine-practice";

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Creative,
    Survival,
    Menu,
    MinePractice,
}

impl Mode {
    /// Keep a single spelling for spawning, parsing and per-invocation diagnostics.
    pub const fn argument(self) -> &'static str {
        match self {
            Self::Creative => GAME_FLAG,
            Self::Survival => SURVIVAL_FLAG,
            Self::Menu => MENU_FLAG,
            Self::MinePractice => PRACTICE_FLAG,
        }
    }
}

pub fn game_mode<'a>(args: impl IntoIterator<Item = &'a OsStr>) -> Option<Mode> {
    let mut args = args.into_iter();
    let first = args.next()?;
    if args.next().is_some() {
        return None;
    }
    match first.to_str()? {
        GAME_FLAG => Some(Mode::Creative),
        SURVIVAL_FLAG => Some(Mode::Survival),
        MENU_FLAG => Some(Mode::Menu),
        PRACTICE_FLAG => Some(Mode::MinePractice),
        _ => None,
    }
}

pub fn game_requested<'a>(args: impl IntoIterator<Item = &'a OsStr>) -> bool {
    game_mode(args) == Some(Mode::Creative)
}

pub fn game_command(exe: &Path) -> Command {
    game_command_mode(exe, Mode::Menu)
}

pub fn game_command_mode(exe: &Path, mode: Mode) -> Command {
    let mut command = Command::new(exe);
    command.arg(mode.argument());
    command
}

#[derive(Clone)]
pub struct GamePaths {
    pub root: PathBuf,
    pub resources: PathBuf,
    pub world: PathBuf,
}

impl GamePaths {
    pub fn from_data_dir(dir: &Path) -> io::Result<Self> {
        if !dir.is_absolute() {
            return Err(io::Error::other(
                "Путь к папке данных должен быть абсолютным",
            ));
        }
        let root = dir.join(crate::distribution::PROFILE).join("standalone");
        Ok(Self {
            resources: root.join("resources"),
            world: root.join("worlds").join("default.json"),
            root,
        })
    }

    pub fn discover() -> io::Result<Self> {
        #[cfg(windows)]
        let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let dir = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
        Self::from_data_dir(
            &dir.ok_or_else(|| io::Error::other("Не найдена папка данных пользователя"))?,
        )
    }

    pub fn for_mode(mut self, mode: Mode) -> Self {
        self.world.set_file_name(match mode {
            Mode::Survival => "survival.json",
            Mode::MinePractice => "mine-practice.json",
            _ => "default.json",
        });
        self
    }

    pub fn prepare(&self) -> io::Result<()> {
        fs::create_dir_all(&self.resources)?;
        fs::create_dir_all(self.root.join("worlds"))
    }

    pub fn resource_packs(&self) -> PathBuf {
        self.root.join("resourcepacks")
    }

    pub fn local_rules(&self) -> PathBuf {
        self.resources.join("rules-26.3.json")
    }

    pub fn texture(&self) -> io::Result<Option<PathBuf>> {
        let path = self.resources.join("ground.png");
        match fs::metadata(&path) {
            Ok(m) if m.is_file() => Ok(Some(path)),
            Ok(_) => Err(io::Error::other("ground.png не является файлом")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn lock_world(&self) -> io::Result<File> {
        let mut options = fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        let file = options.open(self.world.with_extension("lock"))?;
        // Windows already excludes a second open via share_mode(0).
        // Keep the advisory lock alive with the same RAII handle on Unix.
        #[cfg(not(windows))]
        file.try_lock()?;
        Ok(file)
    }
}
