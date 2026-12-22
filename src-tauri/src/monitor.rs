use std::collections::HashSet;

use serde::Serialize;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Serialize)]
pub struct Usage {
    ram_mb: u64,
    ram: f32,
    cpu: f32,
    gpu: Option<f32>,
}

#[derive(Serialize)]
pub struct Sample {
    game: Option<Usage>,
    launcher: Usage,
}

#[derive(Default)]
pub struct Monitor {
    sys: System,
    gpu: gpu::Gpu,
}

impl Monitor {
    pub fn sample(&mut self, games: &[u32], total_ram_mb: u32) -> Sample {
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        let game = self.tree(games, &HashSet::new());
        let launcher = self.tree(&[std::process::id()], &game);
        let engines = self.gpu.collect();
        Sample {
            game: (!game.is_empty()).then(|| self.usage(&game, &engines, total_ram_mb)),
            launcher: self.usage(&launcher, &engines, total_ram_mb),
        }
    }

    fn tree(&self, roots: &[u32], skip: &HashSet<u32>) -> HashSet<u32> {
        let processes = self.sys.processes();
        let mut found: HashSet<u32> =
            roots.iter().copied().filter(|p| processes.contains_key(&Pid::from_u32(*p))).collect();
        loop {
            let before = found.len();
            for (pid, p) in processes {
                let child = p.parent().is_some_and(|parent| found.contains(&parent.as_u32()));
                if child && p.thread_kind().is_none() && !skip.contains(&pid.as_u32()) {
                    found.insert(pid.as_u32());
                }
            }
            if found.len() == before {
                return found;
            }
        }
    }

    fn usage(&self, pids: &HashSet<u32>, engines: &Option<Vec<gpu::Engine>>, total_ram_mb: u32) -> Usage {
        let (mut bytes, mut cpu) = (0u64, 0f32);
        for p in pids.iter().filter_map(|p| self.sys.process(Pid::from_u32(*p))) {
            bytes += p.memory();
            cpu += p.cpu_usage();
        }
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
        let ram_mb = bytes / 1024 / 1024;
        Usage {
            ram_mb,
            ram: (ram_mb as f32 * 100.0 / total_ram_mb.max(1) as f32).min(100.0),
            cpu: (cpu / cores).min(100.0),
            gpu: engines.as_ref().map(|all| gpu::busiest(all, pids)),
        }
    }
}

mod gpu {
    use std::collections::{HashMap, HashSet};

    pub struct Engine {
        pub pid: u32,
        pub name: String,
        pub percent: f64,
    }

    pub fn busiest(engines: &[Engine], pids: &HashSet<u32>) -> f32 {
        let mut totals: HashMap<&str, f64> = HashMap::new();
        for e in engines.iter().filter(|e| pids.contains(&e.pid)) {
            *totals.entry(e.name.as_str()).or_default() += e.percent;
        }
        totals.values().copied().fold(0.0, f64::max).min(100.0) as f32
    }

    #[cfg(not(windows))]
    #[derive(Default)]
    pub struct Gpu;

    #[cfg(not(windows))]
    impl Gpu {
        pub fn collect(&mut self) -> Option<Vec<Engine>> {
            None
        }
    }

    #[cfg(windows)]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Value {
        status: u32,
        number: f64,
    }

    #[cfg(windows)]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Item {
        name: *const u16,
        value: Value,
    }

    #[cfg(windows)]
    #[link(name = "pdh")]
    extern "system" {
        fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32;
        fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32;
        fn PdhCollectQueryData(query: isize) -> u32;
        fn PdhGetFormattedCounterArrayW(counter: isize, format: u32, size: *mut u32, count: *mut u32, items: *mut Item) -> u32;
        fn PdhCloseQuery(query: isize) -> u32;
    }

    #[cfg(windows)]
    #[derive(Default)]
    pub struct Gpu {
        query: isize,
        counter: isize,
    }

    #[cfg(windows)]
    impl Gpu {
        fn open(&mut self) -> bool {
            if self.query != 0 {
                return true;
            }
            let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0".encode_utf16().collect();
            unsafe {
                if PdhOpenQueryW(std::ptr::null(), 0, &mut self.query) != 0 {
                    return false;
                }
                if PdhAddEnglishCounterW(self.query, path.as_ptr(), 0, &mut self.counter) != 0 {
                    PdhCloseQuery(self.query);
                    self.query = 0;
                    return false;
                }
            }
            true
        }

        pub fn collect(&mut self) -> Option<Vec<Engine>> {
            const DOUBLE: u32 = 0x200;
            const MORE_DATA: u32 = 0x8000_07D2;
            if !self.open() {
                return None;
            }
            unsafe {
                if PdhCollectQueryData(self.query) != 0 {
                    return None;
                }
                let (mut size, mut count) = (0u32, 0u32);
                let status = PdhGetFormattedCounterArrayW(self.counter, DOUBLE, &mut size, &mut count, std::ptr::null_mut());
                if status != MORE_DATA {
                    return None;
                }
                let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
                let items = buffer.as_mut_ptr().cast::<Item>();
                if PdhGetFormattedCounterArrayW(self.counter, DOUBLE, &mut size, &mut count, items) != 0 {
                    return None;
                }
                let items = std::slice::from_raw_parts(items, count as usize);
                Some(items.iter().filter_map(|item| parse(item)).collect())
            }
        }
    }

    #[cfg(windows)]
    unsafe fn parse(item: &Item) -> Option<Engine> {
        if item.value.status > 1 || item.name.is_null() {
            return None;
        }
        let mut len = 0;
        while *item.name.add(len) != 0 {
            len += 1;
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.name, len));
        let (pid, engine) = name.strip_prefix("pid_")?.split_once('_')?;
        Some(Engine { pid: pid.parse().ok()?, name: engine.to_string(), percent: item.value.number })
    }
}
