//! Exact fractions, for durations and positions measured in whole notes.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Div, Mul, Sub};
use std::str::FromStr;

use super::TokenError;

/// An exact fraction, always reduced, with a positive denominator.
///
/// The operators panic on overflow, which no real score reaches; the `checked_*`
/// methods are for values that come from input.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Fraction {
    num: i64,
    den: i64,
}

impl Fraction {
    pub const ZERO: Fraction = Fraction { num: 0, den: 1 };
    pub const ONE: Fraction = Fraction { num: 1, den: 1 };

    /// Panics if `den` is zero.
    pub fn new(num: i64, den: i64) -> Fraction {
        Self::checked_new(num, den).expect("fraction with a zero denominator")
    }

    pub fn checked_new(num: i64, den: i64) -> Option<Fraction> {
        Self::reduce(num.into(), den.into())
    }

    pub fn from_integer(n: i64) -> Fraction {
        Fraction { num: n, den: 1 }
    }

    pub fn numer(self) -> i64 {
        self.num
    }

    pub fn denom(self) -> i64 {
        self.den
    }

    pub fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }

    pub fn is_zero(self) -> bool {
        self.num == 0
    }

    pub fn checked_add(self, rhs: Fraction) -> Option<Fraction> {
        Self::reduce(
            i128::from(self.num) * i128::from(rhs.den) + i128::from(rhs.num) * i128::from(self.den),
            i128::from(self.den) * i128::from(rhs.den),
        )
    }

    pub fn checked_sub(self, rhs: Fraction) -> Option<Fraction> {
        Self::reduce(
            i128::from(self.num) * i128::from(rhs.den) - i128::from(rhs.num) * i128::from(self.den),
            i128::from(self.den) * i128::from(rhs.den),
        )
    }

    pub fn checked_mul(self, rhs: Fraction) -> Option<Fraction> {
        Self::reduce(
            i128::from(self.num) * i128::from(rhs.num),
            i128::from(self.den) * i128::from(rhs.den),
        )
    }

    /// `None` when `rhs` is zero or the result overflows.
    pub fn checked_div(self, rhs: Fraction) -> Option<Fraction> {
        Self::reduce(
            i128::from(self.num) * i128::from(rhs.den),
            i128::from(self.den) * i128::from(rhs.num),
        )
    }

    fn reduce(num: i128, den: i128) -> Option<Fraction> {
        if den == 0 {
            return None;
        }
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()) as i128;
        let (mut num, mut den) = (num / g, den / g);
        if den < 0 {
            num = -num;
            den = -den;
        }
        Some(Fraction {
            num: i64::try_from(num).ok()?,
            den: i64::try_from(den).ok()?,
        })
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Default for Fraction {
    /// Zero.
    fn default() -> Fraction {
        Fraction::ZERO
    }
}

impl Add for Fraction {
    type Output = Fraction;
    fn add(self, rhs: Fraction) -> Fraction {
        self.checked_add(rhs).expect("fraction overflow")
    }
}

impl Sub for Fraction {
    type Output = Fraction;
    fn sub(self, rhs: Fraction) -> Fraction {
        self.checked_sub(rhs).expect("fraction overflow")
    }
}

impl Mul for Fraction {
    type Output = Fraction;
    fn mul(self, rhs: Fraction) -> Fraction {
        self.checked_mul(rhs).expect("fraction overflow")
    }
}

impl Div for Fraction {
    type Output = Fraction;
    fn div(self, rhs: Fraction) -> Fraction {
        self.checked_div(rhs)
            .expect("fraction division by zero or overflow")
    }
}

impl Ord for Fraction {
    fn cmp(&self, other: &Fraction) -> Ordering {
        (i128::from(self.num) * i128::from(other.den))
            .cmp(&(i128::from(other.num) * i128::from(self.den)))
    }
}

impl PartialOrd for Fraction {
    fn partial_cmp(&self, other: &Fraction) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Fraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

impl FromStr for Fraction {
    type Err = TokenError;

    /// Reads `n` or `n/d` with unsigned decimal parts.
    fn from_str(s: &str) -> Result<Fraction, TokenError> {
        let err = || TokenError::new("fraction", s);
        let digits = |p: &str| {
            if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) {
                p.parse::<i64>().ok()
            } else {
                None
            }
        };
        match s.split_once('/') {
            None => digits(s).map(Fraction::from_integer).ok_or_else(err),
            Some((n, d)) => {
                let (n, d) = (digits(n).ok_or_else(err)?, digits(d).ok_or_else(err)?);
                Fraction::checked_new(n, d).ok_or_else(err)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: i64, d: i64) -> Fraction {
        Fraction::new(n, d)
    }

    #[test]
    fn reduces_and_normalises_sign() {
        assert_eq!(f(2, 4), f(1, 2));
        assert_eq!(f(1, -2), f(-1, 2));
        assert_eq!(f(0, 5), Fraction::ZERO);
        assert_eq!(f(-3, -6).numer(), 1);
        assert_eq!(f(-3, -6).denom(), 2);
    }

    #[test]
    fn arithmetic() {
        assert_eq!(f(1, 4) + f(1, 12), f(1, 3));
        assert_eq!(f(1, 2) - f(3, 4), f(-1, 4));
        assert_eq!(f(1, 8) * f(2, 3), f(1, 12));
        assert_eq!(f(3, 4) / f(1, 4), Fraction::from_integer(3));
    }

    #[test]
    fn ordering() {
        assert!(f(1, 3) < f(1, 2));
        assert!(f(-1, 2) < Fraction::ZERO);
        let mut v = vec![f(3, 4), f(1, 12), f(1, 2)];
        v.sort();
        assert_eq!(v, vec![f(1, 12), f(1, 2), f(3, 4)]);
    }

    #[test]
    fn overflow_and_zero_are_detected() {
        let big = Fraction::from_integer(i64::MAX);
        assert_eq!(big.checked_add(Fraction::ONE), None);
        assert_eq!(big.checked_mul(big), None);
        assert_eq!(Fraction::ONE.checked_div(Fraction::ZERO), None);
        assert_eq!(Fraction::checked_new(1, 0), None);
    }

    #[test]
    #[should_panic(expected = "fraction overflow")]
    fn operators_panic_on_overflow() {
        let _ = Fraction::from_integer(i64::MAX) + Fraction::ONE;
    }

    #[test]
    fn display_and_parse() {
        assert_eq!(f(3, 8).to_string(), "3/8");
        assert_eq!(f(4, 2).to_string(), "2");
        assert_eq!("1/4".parse::<Fraction>(), Ok(f(1, 4)));
        assert_eq!("6/8".parse::<Fraction>(), Ok(f(3, 4)));
        assert_eq!("3".parse::<Fraction>(), Ok(Fraction::from_integer(3)));
        for bad in ["", "1/", "/4", "1/0", "-1/4", "1.5", "a/b", "1/2/3"] {
            assert!(bad.parse::<Fraction>().is_err(), "{bad}");
        }
    }
}
