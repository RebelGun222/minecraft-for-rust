use super::model::Lang;
use atomic_client::{
    render_assets::ArtInput,
    resource_packs::{ARCHIVE_NAME, Key, LocalPack, PackStatus, Problem, ordinary_directory},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

pub struct PackPanel {
    pub dir: PathBuf,
    pub pack: Arc<LocalPack>,
}
impl PackPanel {
    pub fn load(dir: PathBuf) -> Self {
        let mut out = Self {
            dir,
            pack: Arc::default(),
        };
        out.refresh();
        out
    }

    #[cfg(feature="candidate-pack-stack264")]
    fn selection_file(&self)->io::Result<PathBuf>{
        self.dir.parent().map(|root|root.join("client-resource-packs.json"))
            .ok_or_else(||io::Error::other("No game directory"))
    }
    #[cfg(feature="candidate-pack-stack264")]
    pub fn read_choice(&self)->io::Result<Option<Vec<String>>>{
        super::store::read_pack_order(&self.selection_file()?)
    }
    #[cfg(feature="candidate-pack-stack264")]
    pub fn apply_choice(&mut self,ordered:&[String])->io::Result<()>{
        use atomic_client::resource_packs::selection264::selected;
        ensure(&self.dir)?;let file=self.selection_file()?;
        super::store::read_pack_order(&file)?;
        // Decode and validate the whole selection before writing. A broken or
        // removed archive leaves both the previous file and art untouched.
        let candidate=selected(&self.dir,ordered)?;
        super::store::write_pack_order(&file,ordered)?;
        self.pack=Arc::new(candidate);Ok(())
    }
    fn read_pack(&self)->io::Result<LocalPack>{
        ensure(&self.dir)?;
        #[cfg(feature="candidate-pack-stack264")]
        if let Some(ordered)=self.read_choice()?{
            return atomic_client::resource_packs::selection264::selected(&self.dir,&ordered)
        }
        Ok(LocalPack::scan(&self.dir))
    }
    pub fn refresh(&mut self) {
        let pack = self.read_pack().unwrap_or_else(|_| {
            let mut p = LocalPack::default();
            p.status = PackStatus::Invalid;
            p.problem = Some(Problem::Directory);
            p
        });
        eprintln!(
            "Atomic resources: {:?} {}/{} rejected={}",
            pack.status,
            pack.loaded(),
            Key::SUPPORTED_FROM_PACK.len(),
            pack.rejected
        );
        if pack.supplemental_loaded() > 0 {
            eprintln!(
                "Atomic resources: supplemental mineral PNGs {}",
                pack.supplemental_loaded()
            );
        }
        self.pack = Arc::new(pack);
    }

    pub fn art(&self, own: PathBuf) -> ArtInput {
        ArtInput {
            root: Some(own),
            pack: self.pack.clone(),
        }
    }

    pub fn lines(&self, l: Lang) -> [String; 4] {
        let pack = &self.pack;
        let title = match pack.status {
            PackStatus::Missing => l
                .text("Не найден локальный пакет", "Local pack not found")
                .to_owned(),
            PackStatus::Invalid => l
                .text("Локальный пакет не загружен", "Local pack not loaded")
                .to_owned(),
            PackStatus::Partial | PackStatus::Active => {
                let name = pack.name.as_deref().unwrap_or(ARCHIVE_NAME);
                let label = if pack.loaded() == 0 && pack.supplemental_loaded() == 0 {
                    l.text("Нет подходящих PNG", "No compatible PNGs")
                } else if pack.status == PackStatus::Partial {
                    l.text("Применён частично", "Partially active")
                } else {
                    l.text("Активен", "Active")
                };
                format!("{label} · {name}")
            }
        };
        let status = match (pack.status, pack.problem) {
            (PackStatus::Missing, _) => {
                format!("{} {ARCHIVE_NAME}", l.text("Положи сюда", "Place here:"))
            }
            (PackStatus::Invalid, Some(issue)) => {
                let why = match issue {
                    Problem::Directory => l.text("Папка недоступна", "Folder unavailable"),
                    Problem::Archive => l.text(
                        "ZIP повреждён или превышает ограничения",
                        "Invalid or oversized ZIP",
                    ),
                    Problem::Duplicate => l.text(
                        "В ZIP есть повторяющиеся имена",
                        "The ZIP has duplicate filenames",
                    ),
                    Problem::Metadata => l.text(
                        "Нет корректного pack.mcmeta",
                        "Missing or invalid pack.mcmeta",
                    ),
                };
                pack.name
                    .as_ref()
                    .map_or_else(|| why.to_owned(), |name| format!("{name} · {why}"))
            }
            _ => {
                let mut status = format!(
                    "{} {}/{} · {} {}",
                    l.text("Сопоставлено PNG:", "Matched PNGs:"),
                    pack.loaded(),
                    Key::SUPPORTED_FROM_PACK.len(),
                    l.text("отклонено:", "rejected:"),
                    pack.rejected
                );
                let extra = pack.supplemental_loaded();
                if extra > 0 {
                    status.push_str(&format!(" · +{extra} {}", l.text("доп.", "optional")));
                }
                status
            }
        };
        [
            title,
            status,
            self.dir.to_string_lossy().into_owned(),
            l.text(
                "Подхватывается автоматически. Свои текстуры всегда в приоритете.",
                "Loaded automatically. Exact Atomic textures always take priority.",
            )
            .into(),
        ]
    }

    pub fn reveal(&self) -> io::Result<()> {
        ensure(&self.dir)?;
        show_folder(&self.dir)
    }
}

fn ensure(dir: &Path) -> io::Result<()> {
    match fs::create_dir(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    if ordinary_directory(dir) {
        Ok(())
    } else {
        Err(io::Error::other("Not an ordinary resource pack directory"))
    }
}
#[cfg(windows)]
fn show_folder(dir: &Path) -> io::Result<()> {
    use std::{
        os::windows::ffi::OsStrExt,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let path: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
    let verb = [b'o' as u16, b'p' as u16, b'e' as u16, b'n' as u16, 0];
    // This directory is checked above; the ZIP itself is never executed.
    let code = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), path.as_ptr(), null(), null(), 1) }
        as usize;
    if code > 32 {
        Ok(())
    } else {
        Err(io::Error::other(format!("Windows ShellExecuteW: {code}")))
    }
}
#[cfg(not(windows))]
fn show_folder(dir: &Path) -> io::Result<()> {
    let mut child = std::process::Command::new("xdg-open").arg(dir).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
