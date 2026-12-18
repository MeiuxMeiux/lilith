//! Property sweep (fixed LCG, no deps): for many random seed sets, both modes and both
//! levels, every pair the contrast checker knows meets the asked level, and output is stable.
use lilith_skin::{derive, parse_hex, ratio, DeriveError, Level, Mode, PAIRS};

struct Lcg(u64);
impl Lcg {
    fn hex(&mut self) -> String {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        format!("#{:06x}", (self.0 >> 33) & 0xff_ffff)
    }
}

#[test]
fn every_pair_meets_the_asked_level() {
    let mut r = Lcg(0x005e_ed0f_9a11);
    let mut solved = 0;
    for i in 0..400 {
        let n = 2 + i % 3;
        let seeds: Vec<String> = (0..n).map(|_| r.hex()).collect();
        let seeds: Vec<&str> = seeds.iter().map(String::as_str).collect();
        for mode in [Mode::Dark, Mode::Light] {
            for level in [Level::Aa, Level::Aaa] {
                let d = match derive(&seeds, mode, level) {
                    Ok(d) => d,
                    Err(DeriveError::Unsolvable { .. }) => {
                        panic!("unsolvable {seeds:?} {mode:?} {level:?}")
                    }
                    Err(e) => panic!("{e}"),
                };
                for (fg, bg) in PAIRS {
                    let x = ratio(
                        parse_hex(&d.tokens[fg]).unwrap(),
                        parse_hex(&d.tokens[bg]).unwrap(),
                    );
                    assert!(
                        x >= level.min(),
                        "{seeds:?} {mode:?} {level:?}: {fg} on {bg} = {x:.2}"
                    );
                }
                for n in &d.nudges {
                    assert!(n.from != n.to && n.target == level.min());
                }
                assert_eq!(Ok(d), derive(&seeds, mode, level));
                solved += 1;
            }
        }
    }
    assert_eq!(solved, 1600);
}
