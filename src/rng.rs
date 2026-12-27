pub struct Rng(u64);
impl Rng {
    pub fn new() -> Self { Self(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64) | 1) }
    #[cfg(test)]
    pub fn seeded(n: u64) -> Self { Self(n | 1) }
    /// 0..1
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn below(&mut self, n: usize) -> usize { ((self.f() * n as f32) as usize).min(n - 1) }
}
