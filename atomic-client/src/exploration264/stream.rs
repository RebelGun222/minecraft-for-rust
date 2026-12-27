//! Signed native columns. Generation and base visibility run on one owned worker;
//! the frame thread swaps at most one complete, immutable window per poll.
use super::{Cell, DIR, Failure, within_version};
use atomic_voxelgen::{Generator, SEA_LEVEL, Tile, WORLD_HEIGHT, block as b};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread::{self, JoinHandle},
};

pub(super) const V2: u8 = 2;
pub(super) const LIMIT: i32 = 8192;
const WIDTH: i32 = 32;
const SIDE: i32 = 4;
const HEIGHT_TILES: i32 = WORLD_HEIGHT / WIDTH;
const AUX_TILES: usize = 32;
const HALO_PLANE: usize = 132; // two 34-cell rows and two 32-cell sides
pub(super) type Key = [i32; 2];
type TileKey = [i32; 3];
type Voxel = (u16, u8);
const AIR: Voxel = (b::AIR, 0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WindowDelta {
    pub(crate) added: Vec<Key>,
    pub(crate) removed: Vec<Key>,
    pub(crate) remesh: Vec<Key>,
}

fn key([x, _, z]: Cell) -> Key {
    [x.div_euclid(WIDTH), z.div_euclid(WIDTH)]
}
fn tile_key([x, y, z]: Cell) -> TileKey {
    [
        x.div_euclid(WIDTH),
        (y + SEA_LEVEL).div_euclid(WIDTH),
        z.div_euclid(WIDTH),
    ]
}
fn tile_sample(t: &Tile, [x, y, z]: Cell) -> Voxel {
    t.get([
        x.rem_euclid(WIDTH) as usize,
        (y + SEA_LEVEL).rem_euclid(WIDTH) as usize,
        z.rem_euclid(WIDTH) as usize,
    ])
    .expect("euclidean local voxel bounds")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Window {
    low: Key,
}
impl Window {
    fn at(feet: [f32; 3]) -> Option<Self> {
        if !feet[0].is_finite() || !feet[2].is_finite() {
            return None;
        }
        Some(Self {
            low: [feet[0], feet[2]].map(|v| {
                let center = ((v + 16.) / 32.).floor() as i32;
                center.clamp(-LIMIT / WIDTH + SIDE / 2, LIMIT / WIDTH - SIDE / 2) - SIDE / 2
            }),
        })
    }
    fn coords(self) -> impl Iterator<Item = Key> {
        let [x, z] = self.low;
        (x..x + SIDE).flat_map(move |x| (z..z + SIDE).map(move |z| [x, z]))
    }
    fn contains(self, k: Key) -> bool {
        (0..2).all(|i| (self.low[i]..self.low[i] + SIDE).contains(&k[i]))
    }
    fn bounds(self) -> [i32; 4] {
        [
            self.low[0] * WIDTH,
            self.low[1] * WIDTH,
            (self.low[0] + SIDE) * WIDTH,
            (self.low[1] + SIDE) * WIDTH,
        ]
    }
}

/// FIFO/LRU-like tile store owned by the worker. Resident tiles are held separately.
/// Entries are immutable and signed; no unbounded history travels with a moving player.
struct Aux {
    generator: Generator,
    entries: VecDeque<(TileKey, Arc<Tile>)>,
}
impl Aux {
    fn new(seed: i64) -> Self {
        Self {
            generator: Generator::new(seed),
            entries: VecDeque::new(),
        }
    }
    fn remember(&mut self, k: TileKey, t: Arc<Tile>) {
        if let Some(i) = self.entries.iter().position(|(p, _)| *p == k) {
            self.entries.remove(i);
        }
        if self.entries.len() == AUX_TILES {
            self.entries.pop_front();
        }
        self.entries.push_back((k, t));
    }
    fn get(&mut self, k: TileKey) -> Arc<Tile> {
        if let Some(i) = self.entries.iter().position(|(p, _)| *p == k) {
            let (p, t) = self.entries.remove(i).unwrap();
            self.entries.push_back((p, t.clone()));
            return t;
        }
        let t = Arc::new(self.generator.tile(k).expect("bounded signed V2 tile"));
        self.remember(k, t.clone());
        t
    }
}

struct Column {
    tiles: Vec<Arc<Tile>>,
    halo: Box<[Voxel]>,
    visible: Vec<Cell>,
}
impl Column {
    fn halo_index(dx: i32, dz: i32, y: i32) -> Option<usize> {
        if !(0..WORLD_HEIGHT).contains(&y)
            || !(-1..=WIDTH).contains(&dx)
            || !(-1..=WIDTH).contains(&dz)
        {
            return None;
        }
        let row = if dz == -1 {
            (dx + 1) as usize
        } else if dz == WIDTH {
            34 + (dx + 1) as usize
        } else if dx == -1 {
            68 + dz as usize
        } else if dx == WIDTH {
            100 + dz as usize
        } else {
            return None;
        };
        Some(y as usize * HALO_PLANE + row)
    }
    fn voxel(&self, k: Key, c: Cell) -> Option<Voxel> {
        let dx = c[0] - k[0] * WIDTH;
        let dz = c[2] - k[1] * WIDTH;
        let y = c[1] + SEA_LEVEL;
        if !(0..WORLD_HEIGHT).contains(&y) {
            return Some(AIR);
        }
        if (0..WIDTH).contains(&dx) && (0..WIDTH).contains(&dz) {
            return Some(tile_sample(&self.tiles[(y / WIDTH) as usize], c));
        }
        Self::halo_index(dx, dz, y).map(|i| self.halo[i])
    }
}
type Columns = BTreeMap<Key, Arc<Column>>;
type WeakWindow = (i64, Window, BTreeMap<Key, Weak<Column>>);
#[derive(Default)]
struct Cache {
    active: usize,
    weak: Option<WeakWindow>,
    // One reusable full immutable field only when no live V2 world holds a
    // window. A new world takes or discards it before generation. Thus inactive
    // startup/close cache never adds 128 tiles to a live world's 32-tile aux budget.
    idle: Option<(i64, Window, Columns)>,
}
static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
fn cache() -> &'static Mutex<Cache> {
    CACHE.get_or_init(|| Mutex::new(Cache::default()))
}
fn acquire_cache(seed: i64, window: Window) -> Result<Option<Columns>, Failure> {
    let mut c = cache().lock().map_err(|_| "Stream cache unavailable")?;
    let idle = c
        .idle
        .take()
        .and_then(|(s, w, c)| (s == seed && w == window).then_some(c));
    let result = idle.or_else(|| {
        c.weak.as_ref().and_then(|(s, w, c)| {
            (*s == seed && *w == window)
                .then(|| {
                    c.iter()
                        .map(|(&k, v)| v.upgrade().map(|v| (k, v)))
                        .collect::<Option<Columns>>()
                })
                .flatten()
        })
    });
    c.active += 1;
    Ok(result)
}
fn publish_cache(seed: i64, window: Window, columns: &Columns) {
    if let Ok(mut c) = cache().try_lock() {
        c.weak = Some((
            seed,
            window,
            columns
                .iter()
                .map(|(&k, v)| (k, Arc::downgrade(v)))
                .collect(),
        ));
    }
}

/// Build a column's immutable, one-cell all-around halo from exact signed donor tiles,
/// even where the neighbor column is not in our resident rectangle. Unlike clipping
/// to air, this leaves border faces/AO stable as the window moves.
fn build_column(
    k: Key,
    tiles: Vec<Arc<Tile>>,
    raw: &BTreeMap<Key, Vec<Arc<Tile>>>,
    aux: &mut Aux,
) -> Column {
    let mut halo = vec![AIR; WORLD_HEIGHT as usize * HALO_PLANE].into_boxed_slice();
    let [ox, oz] = k.map(|v| v * WIDTH);
    for cy in 0..HEIGHT_TILES {
        // Cache only adjacent raw tiles for this vertical section. At most 8;
        // avoid doing an LRU lookup for each of its 4,224 edge samples.
        let mut neighbors = BTreeMap::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nk = [k[0] + dx, k[1] + dz];
                if nk
                    .iter()
                    .any(|v| !(-LIMIT / WIDTH..LIMIT / WIDTH).contains(v))
                {
                    continue;
                }
                let t = raw
                    .get(&nk)
                    .map(|v| v[cy as usize].clone())
                    .unwrap_or_else(|| aux.get([nk[0], cy, nk[1]]));
                neighbors.insert(nk, t);
            }
        }
        for ly in 0..WIDTH {
            let y = cy * WIDTH + ly;
            let mut put = |dx, dz| {
                let c = [ox + dx, y - SEA_LEVEL, oz + dz];
                let i = Column::halo_index(dx, dz, y).expect("valid halo coordinates");
                if let Some(t) = neighbors.get(&key(c)) {
                    halo[i] = tile_sample(t, c);
                }
            };
            for dx in -1..=WIDTH {
                put(dx, -1);
                put(dx, WIDTH);
            }
            for dz in 0..WIDTH {
                put(-1, dz);
                put(WIDTH, dz);
            }
        }
    }
    let mut col = Column {
        tiles,
        halo,
        visible: Vec::new(),
    };
    let mut visible = Vec::new();
    for yy in 0..WORLD_HEIGHT {
        for dz in 0..WIDTH {
            for dx in 0..WIDTH {
                let c = [ox + dx, yy - SEA_LEVEL, oz + dz];
                let id = tile_sample(&col.tiles[(yy / WIDTH) as usize], c).0;
                if id != b::AIR
                    && DIR.iter().any(|d| {
                        let n = std::array::from_fn(|i| c[i] + d[i]);
                        within_version(V2, n)
                            && !b::occludes(id, col.voxel(k, n).expect("one-cell donor halo").0)
                    })
                {
                    visible.push(c);
                }
            }
        }
    }
    col.visible = visible;
    col
}

fn build(window: Window, old: &Columns, aux: &mut Aux) -> Columns {
    let mut raw = BTreeMap::new();
    // Keep evicted raw tiles available for a reversal without retaining evicted meshes.
    for (&k, v) in old {
        if !window.contains(k) {
            for (cy, t) in v.tiles.iter().enumerate() {
                aux.remember([k[0], cy as i32, k[1]], t.clone());
            }
        }
    }
    // First generate all target raw tiles; then use those (or the cache) to build halos.
    for k in window.coords() {
        raw.insert(
            k,
            old.get(&k).map(|c| c.tiles.clone()).unwrap_or_else(|| {
                (0..HEIGHT_TILES)
                    .map(|cy| aux.get([k[0], cy, k[1]]))
                    .collect()
            }),
        );
    }
    let mut result = BTreeMap::new();
    for k in window.coords() {
        let col = old
            .get(&k)
            .cloned()
            .unwrap_or_else(|| Arc::new(build_column(k, raw[&k].clone(), &raw, aux)));
        result.insert(k, col);
    }
    result
}

struct Request {
    generation: u64,
    target: Window,
    old: Columns,
}
struct Complete {
    generation: u64,
    target: Window,
    columns: Columns,
}
struct Worker {
    // At most one outstanding request. Drop closes input; output is never waited in poll.
    tx: Option<Sender<Request>>,
    rx: Receiver<Complete>,
    handle: Option<JoinHandle<()>>,
}
impl Worker {
    fn new(seed: i64, aux: Option<Aux>) -> Result<Self, Failure> {
        let (tx, reqs) = mpsc::channel::<Request>();
        let (out, rx) = mpsc::channel();
        let handle = thread::Builder::new()
            .name("atomic-terrain-stream-v2".into())
            .spawn(move || {
                let mut aux = aux.unwrap_or_else(|| Aux::new(seed));
                while let Ok(req) = reqs.recv() {
                    let columns = build(req.target, &req.old, &mut aux);
                    if out
                        .send(Complete {
                            generation: req.generation,
                            target: req.target,
                            columns,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(Self {
            tx: Some(tx),
            rx,
            handle: Some(handle),
        })
    }
    fn submit(&self, r: Request) -> bool {
        self.tx.as_ref().is_some_and(|tx| tx.send(r).is_ok())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        // Do not block world teardown/game loop on an obsolete generation. Closing
        // the one request input lets the owned worker exit after its bounded batch.
        self.tx.take();
        self.handle.take();
    }
}

pub(super) struct Stream {
    seed: i64,
    window: Window,
    columns: Columns,
    worker: Option<Worker>,
    bootstrap: Option<Aux>,
    serial: u64,
    pending: Option<(u64, Window)>,
    teleport_delta: Option<WindowDelta>,
    probe: bool,
}
impl Stream {
    pub(super) fn new(seed: i64, feet: [f32; 3]) -> Result<Self, Failure> {
        let window = Window::at(feet).ok_or("Invalid V2 window pose")?;
        // Match V1's one-entry reuse during save validation and immediate reopen.
        // Keeping one bounded immutable entry, not one entry per visited window.
        let cached = acquire_cache(seed, window)?;
        let mut aux = Aux::new(seed);
        let columns = cached.unwrap_or_else(|| build(window, &BTreeMap::new(), &mut aux));
        publish_cache(seed, window, &columns);
        let probe = std::env::var("ATOMIC_TEST_STREAM").as_deref() == Ok("1");
        if probe {
            eprintln!(
                "Atomic stream initial low={},{} columns={:?}",
                window.low[0],
                window.low[1],
                columns.keys().copied().collect::<Vec<_>>()
            );
        }
        Ok(Self {
            seed,
            window,
            columns,
            worker: None,
            bootstrap: Some(aux),
            serial: 0,
            pending: None,
            teleport_delta: None,
            probe,
        })
    }
    pub(super) fn probe_save(&self) {
        if !self.probe {
            return;
        }
        match self.pending {
            Some((generation, window)) => eprintln!(
                "Atomic stream save pending generation={} low={},{}",
                generation, window.low[0], window.low[1]
            ),
            None => eprintln!("Atomic stream save pending none"),
        }
    }
    pub(super) fn bounds(&self) -> [i32; 4] {
        self.window.bounds()
    }
    pub(super) fn resident(&self, c: Cell) -> bool {
        within_version(V2, c) && self.columns.contains_key(&key(c))
    }
    pub(super) fn keys(&self) -> Vec<Key> {
        self.columns.keys().copied().collect()
    }
    pub(super) fn visible(&self, k: Key) -> Option<&[Cell]> {
        self.columns.get(&k).map(|v| v.visible.as_slice())
    }
    pub(super) fn voxel(&self, c: Cell) -> Option<Voxel> {
        if !within_version(V2, c) {
            return None;
        }
        let k = key(c);
        if let Some(col) = self.columns.get(&k) {
            return col.voxel(k, c);
        }
        // The only nonresident reads allowed in game are this one-cell immutable
        // perimeter. Nearest resident edge/corner contains the exact halo.
        let nearest =
            std::array::from_fn(|i| k[i].clamp(self.window.low[i], self.window.low[i] + SIDE - 1));
        self.columns.get(&nearest)?.voxel(nearest, c)
    }
    pub(super) fn raw_validation(
        &self,
        cells: impl Iterator<Item = Cell>,
        mut check: impl FnMut(Cell, Voxel) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let generator = Generator::new(self.seed);
        // Ordered by signed 3D tile: a far edit is never interpreted as AIR merely
        // because it is evicted. One tile for all supplied cells in the group.
        let mut groups = BTreeMap::<TileKey, Vec<Cell>>::new();
        for c in cells {
            if !within_version(V2, c) {
                return Err("V2 cell outside world bounds".into());
            }
            if let Some(v) = self.voxel(c) {
                check(c, v)?;
            } else {
                groups.entry(tile_key(c)).or_default().push(c);
            }
        }
        for (k, group) in groups {
            let t = generator.tile(k).expect("validated V2 tile");
            for c in group {
                check(c, tile_sample(&t, c))?;
            }
        }
        Ok(())
    }
    pub(super) fn poll(&mut self, feet: [f32; 3]) -> Option<WindowDelta> {
        if let Some(d) = self.teleport_delta.take() {
            return Some(d);
        }
        let want = Window::at(feet)?;
        let mut delta = None;
        let outcome = self
            .worker
            .as_ref()
            .map(|w| w.rx.try_recv())
            .unwrap_or(Err(TryRecvError::Empty));
        match outcome {
            Ok(done) => {
                let valid = self.pending == Some((done.generation, done.target));
                self.pending = None;
                if valid && done.target == want && done.target != self.window {
                    if self.probe {
                        eprintln!(
                            "Atomic stream ready generation={} low={},{}",
                            done.generation, done.target.low[0], done.target.low[1]
                        );
                    }
                    let d = self.commit(done.target, done.columns, false);
                    if self.probe {
                        eprintln!(
                            "Atomic stream commit generation={} low={},{} removed={:?} added={:?}",
                            done.generation,
                            self.window.low[0],
                            self.window.low[1],
                            d.removed,
                            d.added
                        );
                    }
                    delta = Some(d);
                } else if self.probe {
                    eprintln!(
                        "Atomic stream stale generation={} low={},{} wanted={},{}",
                        done.generation,
                        done.target.low[0],
                        done.target.low[1],
                        want.low[0],
                        want.low[1]
                    );
                }
                // If the player turned before completion, discard the result;
                // never install a stale requested rectangle for one frame.
            }
            Err(TryRecvError::Empty) => (),
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                self.worker = None;
            }
        }
        if self.pending.is_none() && want != self.window {
            if self.worker.is_none() {
                match Worker::new(self.seed, self.bootstrap.take()) {
                    Ok(w) => self.worker = Some(w),
                    Err(e) => {
                        if self.probe {
                            eprintln!("Atomic stream worker error: {e}");
                        }
                        return delta;
                    }
                }
            }
            self.serial = self.serial.wrapping_add(1);
            let req = Request {
                generation: self.serial,
                target: want,
                old: self.columns.clone(),
            };
            if self.worker.as_ref().unwrap().submit(req) {
                if self.probe {
                    eprintln!(
                        "Atomic stream request generation={} low={},{}",
                        self.serial, want.low[0], want.low[1]
                    );
                }
                self.pending = Some((self.serial, want));
            }
        }
        delta
    }
    fn commit(&mut self, target: Window, columns: Columns, force_remesh: bool) -> WindowDelta {
        let before: BTreeSet<_> = self.columns.keys().copied().collect();
        let after: BTreeSet<_> = columns.keys().copied().collect();
        let added: Vec<_> = after.difference(&before).copied().collect();
        let removed: Vec<_> = before.difference(&after).copied().collect();
        let remesh = after
            .iter()
            .filter(|a| {
                force_remesh
                    || added
                        .iter()
                        .chain(&removed)
                        .any(|p| (a[0] - p[0]).abs() <= 1 && (a[1] - p[1]).abs() <= 1)
            })
            .copied()
            .collect();
        self.window = target;
        self.columns = columns;
        publish_cache(self.seed, target, &self.columns);
        WindowDelta {
            added,
            removed,
            remesh,
        }
    }
    pub(super) fn recenter(&mut self, feet: [f32; 3]) -> Result<(), Failure> {
        let target = Window::at(feet).ok_or("Invalid V2 teleport pose")?;
        if target == self.window && self.pending.is_none() {
            return Ok(());
        }
        // Explicit modal teleport/respawn only. Replace the bounded worker, so
        // pre-teleport requests cannot later be accepted by the normal poll.
        let mut aux = Aux::new(self.seed);
        let columns = build(target, &self.columns, &mut aux);
        self.worker = None;
        self.bootstrap = Some(aux);
        self.pending = None;
        let delta = self.commit(target, columns, true);
        self.teleport_delta = Some(delta);
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Ok(mut c) = cache().lock() {
            c.active = c.active.saturating_sub(1);
            if c.active == 0 {
                c.idle = Some((self.seed, self.window, self.columns.clone()));
                c.weak = None;
            }
        }
    }
}

pub(super) fn column_key(c: Cell) -> Key {
    key(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    fn await_commit(s: &mut Stream, feet: [f32; 3]) -> WindowDelta {
        let timeout = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(d) = s.poll(feet) {
                return d;
            }
            assert!(
                Instant::now() < timeout,
                "stream async commit timed out for {feet:?}"
            );
            thread::sleep(Duration::from_millis(1));
        }
    }
    fn exact(g: &Generator, c: Cell) -> Voxel {
        tile_sample(&g.tile(tile_key(c)).unwrap(), c)
    }
    #[test]
    fn signed_bounds_and_donor_halo_and_visibility() {
        for seed in [2, 42, -2026] {
            let s = Stream::new(seed, [-48., 0., -64.]).unwrap();
            let g = Generator::new(seed);
            assert_eq!(s.keys().len(), 16);
            assert_eq!(s.bounds(), [-96, -128, 32, 0]);
            assert!(s.resident([-96, 0, -128]));
            assert!(!s.resident([-97, 0, -128]));
            for c in [
                [-96, -65, -128],
                [-97, 12, -128],
                [-97, 6, -129],
                [-65, 3, -96],
                [-64, 3, -96],
                [-33, 7, -65],
                [31, -4, -1],
                [32, -4, 0],
            ] {
                assert_eq!(s.voxel(c), Some(exact(&g, c)), "seed={seed} cell={c:?}");
            }
            assert_eq!(s.voxel([-98, 0, -129]), None);
            for k in [[-3, -4], [0, -1]] {
                for &c in s
                    .visible(k)
                    .unwrap()
                    .iter()
                    .filter(|c| c[0].rem_euclid(32) == 0 || c[2].rem_euclid(32) == 31)
                    .take(24)
                {
                    let id = s.voxel(c).unwrap().0;
                    assert!(DIR.iter().any(|d| {
                        let n = std::array::from_fn(|i| c[i] + d[i]);
                        within_version(V2, n) && !b::occludes(id, s.voxel(n).unwrap().0)
                    }));
                }
            }
        }
    }
    #[test]
    fn stale_reverse_never_commits_and_recenter_invalidates() {
        let mut s = Stream::new(42, [0., 0., 0.]).unwrap();
        let old = s.keys();
        assert!(s.poll([16., 0., 0.]).is_none());
        assert_eq!(s.pending.map(|p| p.1.low), Some([-1, -2]));
        // Wait for actual worker completion, but return to current center every frame.
        let timeout = Instant::now() + Duration::from_secs(120);
        while s.pending.is_some() {
            assert!(s.poll([0., 0., 0.]).is_none());
            assert!(Instant::now() < timeout);
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(s.keys(), old);
        let d = await_commit(&mut s, [48., 0., 0.]);
        assert_eq!(d.removed.len(), 8);
        assert_eq!(d.added.len(), 8);
        assert_eq!(s.bounds(), [0, -64, 128, 64]);
        let d = await_commit(&mut s, [0., 0., 0.]);
        assert_eq!(d.removed.len(), 8);
        assert_eq!(d.added.len(), 8);
        assert_eq!(s.keys(), old);
        let _ = s.poll([32., 0., 0.]); // invalidate an actual outstanding request
        s.recenter([-256., 0., 256.]).unwrap();
        let d = s.poll([-256., 0., 256.]).unwrap();
        assert_eq!(d.removed.len(), 16);
        assert_eq!(d.added.len(), 16);
        assert_eq!(d.remesh.len(), 16);
        assert_eq!(s.bounds(), [-320, 192, -192, 320]);
        assert!(s.poll([-256., 0., 256.]).is_none());
    }
    #[test]
    fn preload_reopen_and_worker_poll_observed_timings() {
        let stamp = Instant::now();
        let first = Stream::new(773_264, [0., 0., 0.]).unwrap();
        let cold = stamp.elapsed();
        drop(first);
        let stamp = Instant::now();
        let reopened = Stream::new(773_264, [0., 0., 0.]).unwrap();
        let warm = stamp.elapsed();
        drop(reopened);
        let stamp = Instant::now();
        let mut other = Stream::new(-773_264, [0., 0., 0.]).unwrap();
        let switched = stamp.elapsed();
        let begin = Instant::now();
        let mut polls = Vec::new();
        loop {
            let stamp = Instant::now();
            let delta = other.poll([16., 0., 0.]);
            polls.push(stamp.elapsed());
            if let Some(d) = delta {
                assert_eq!(d.added.len(), 4);
                assert_eq!(d.removed.len(), 4);
                break;
            }
            assert!(begin.elapsed() < Duration::from_secs(120));
            thread::sleep(Duration::from_millis(1));
        }
        let generation = begin.elapsed();
        polls.sort();
        eprintln!(
            "V2 timing cold={cold:?} same_seed_idle_reopen={warm:?} switched_seed={switched:?} stripe_to_commit={generation:?} polls={} poll_p95={:?} poll_max={:?}",
            polls.len(),
            polls[(polls.len() * 95 / 100).min(polls.len() - 1)],
            polls.last().unwrap()
        );
    }
    #[test]
    fn aux_tiles_never_exceed_32_and_signed_world_edges_clip() {
        let mut aux = Aux::new(2);
        for x in -20..20 {
            let _ = aux.get([x, 0, 1]);
            assert!(aux.entries.len() <= 32);
        }
        assert_eq!(aux.entries.len(), 32);
        assert_eq!(
            Window::at([-8192., 0., 8191.]).unwrap().bounds(),
            [-8192, 8064, -8064, 8192]
        );
        assert_eq!(
            Window::at([8191., 0., -8192.]).unwrap().bounds(),
            [8064, -8192, 8192, -8064]
        );
        assert_eq!(Window::at([f32::NAN, 0., 0.]), None);
    }
}
