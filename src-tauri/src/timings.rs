use std::time::Instant;

pub struct Timings {
    origin: Instant,
    last: Instant,
    steps: Vec<(&'static str, f64)>,
}

impl Timings {
    pub fn start() -> Self {
        let now = Instant::now();
        Self { origin: now, last: now, steps: Vec::new() }
    }

    pub fn mark(&mut self, step: &'static str) {
        let now = Instant::now();
        self.steps.push((step, now.duration_since(self.last).as_secs_f64() * 1000.0));
        self.last = now;
    }

    pub fn report(&self, title: &str) -> String {
        let mut out = format!("{title}\n");
        for (step, ms) in &self.steps {
            out.push_str(&format!("{step:<16}{ms:>10.1} ms\n"));
        }
        let total = self.last.duration_since(self.origin).as_secs_f64() * 1000.0;
        out.push_str(&format!("{:<16}{total:>10.1} ms\n", "total"));
        out
    }
}
