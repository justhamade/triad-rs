//! Small formatting helpers shared by the pages.

/// `$64.00` from a dollar amount.
pub fn money(dollars: f64) -> String {
    format!("${dollars:.2}")
}

/// `1,284,559` from an integer.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// `$11,800` from thousands of dollars (the admin chart's units).
pub fn money_k(k: f64) -> String {
    format!("${}", thousands((k * 1000.0).round() as u64))
}

/// The class pair that restarts a CSS animation: switching between two classes whose keyframes
/// have different names makes the browser run the animation again.
pub fn flip_class(flip: bool, a: &'static str, b: &'static str) -> &'static str {
    if flip { a } else { b }
}

/// A tiny deterministic xorshift generator for the simulated live feeds of the mock frontend.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator from a non-zero seed.
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    /// The next value in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// An integer in `[0, n)`.
    pub fn below(&mut self, n: u64) -> u64 {
        (self.next_f64() * n as f64) as u64 % n.max(1)
    }
    /// Four lowercase hex digits, like a short stream id.
    pub fn hex4(&mut self) -> String {
        format!("{:04x}", self.below(0x10000))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_money_and_thousands() {
        assert_eq!(money(64.0), "$64.00");
        assert_eq!(money(82.425), "$82.42");
        assert_eq!(thousands(1_284_559), "1,284,559");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(money_k(11.8), "$11,800");
    }

    #[test]
    fn rng_stays_in_range() {
        let mut rng = Rng::new(7);
        for _ in 0..1000 {
            let x = rng.next_f64();
            assert!((0.0..1.0).contains(&x));
            assert!(rng.below(6) < 6);
            assert_eq!(rng.hex4().len(), 4);
        }
    }
}
