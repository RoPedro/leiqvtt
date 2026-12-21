//! Dice expressions: parsing, rolling, average and bounds.
//!
//! Syntax (case-insensitive, spaces ignored):
//! - `NdX`, `dX` (one die), `d%` (= `d100`): `4d12 + 5`, `d20`.
//! - Keep or drop after a dice term: `kh`/`kl` keep the highest/lowest N, `dh`/`dl` drop
//!   them; N defaults to 1. `2d20kh1` is advantage, `4d6dl1` rolls ability scores.
//! - Integers, `+`, `-` (also the typographic `−`), `*`, unary minus, parentheses.
//! - `/N` divides by a positive integer constant, rounding down: `(8d6)/2`.
//!
//! The RNG is injected ([`DiceRng`]), so this module stays pure (AGENTS.md rule 6). The
//! server rolls with a real RNG; tests use a fixed sequence.

use std::fmt;

/// Longest accepted expression, in characters.
pub const MAX_EXPRESSION_LEN: usize = 256;
/// Most dice rolled by one expression, all terms together.
pub const MAX_DICE: u32 = 1000;
/// Largest die.
pub const MAX_SIDES: u32 = 10_000;
/// Largest integer constant.
pub const MAX_CONSTANT: i64 = 1_000_000;

/// Source of die results.
pub trait DiceRng {
    /// A uniformly random integer in `1..=sides` (`sides` ≥ 1).
    fn roll_die(&mut self, sides: u32) -> u32;
}

/// Why an expression was refused. `at` is a character position in the input.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DiceError {
    #[error("empty expression")]
    Empty,
    #[error("expression longer than {MAX_EXPRESSION_LEN} characters")]
    TooLong,
    #[error("unexpected character at {at}")]
    UnexpectedChar { at: usize },
    #[error("expression ends too early")]
    UnexpectedEnd,
    #[error("number too large at {at}")]
    NumberTooLarge { at: usize },
    #[error("a die needs between 1 and {MAX_SIDES} sides (at {at})")]
    InvalidSides { at: usize },
    #[error("the dice count must be at least 1 (at {at})")]
    InvalidCount { at: usize },
    #[error("more than {MAX_DICE} dice")]
    TooManyDice,
    #[error("cannot keep or drop {n} of {count} dice (at {at})")]
    InvalidKeep { n: u32, count: u32, at: usize },
    #[error("division must be by a positive integer (at {at})")]
    InvalidDivisor { at: usize },
}

/// Which dice a keep/drop modifier selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    KeepHighest(u32),
    KeepLowest(u32),
    DropHighest(u32),
    DropLowest(u32),
}

impl Keep {
    /// How many of `count` dice are kept.
    fn kept(self, count: u32) -> u32 {
        match self {
            Keep::KeepHighest(n) | Keep::KeepLowest(n) => n,
            Keep::DropHighest(n) | Keep::DropLowest(n) => count - n,
        }
    }

    /// Whether the highest dice are the ones kept.
    fn keeps_high(self) -> bool {
        matches!(self, Keep::KeepHighest(_) | Keep::DropLowest(_))
    }
}

/// One dice term, such as `4d6dl1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dice {
    pub count: u32,
    pub sides: u32,
    pub keep: Option<Keep>,
}

/// A parsed dice expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Number(i64),
    Dice(Dice),
    Neg(Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    /// Division by a positive constant, rounding down.
    Div(Box<Expr>, i64),
}

/// One die result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Die {
    pub value: u32,
    /// False when a keep/drop modifier discarded it.
    pub kept: bool,
}

/// The results of one dice term, in the order the dice were rolled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiceRoll {
    pub dice: Dice,
    pub results: Vec<Die>,
    /// Sum of the kept dice.
    pub subtotal: i64,
}

/// The outcome of [`Expr::roll`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roll {
    pub total: i64,
    /// Every dice term, in the order it appears in the expression.
    pub dice: Vec<DiceRoll>,
}

/// Parses a dice expression.
pub fn parse(input: &str) -> Result<Expr, DiceError> {
    if input.chars().count() > MAX_EXPRESSION_LEN {
        return Err(DiceError::TooLong);
    }
    let chars: Vec<char> = input.chars().collect();
    let mut parser = Parser {
        chars: &chars,
        pos: 0,
        dice: 0,
    };
    parser.skip_spaces();
    if parser.peek().is_none() {
        return Err(DiceError::Empty);
    }
    let expr = parser.expression()?;
    parser.skip_spaces();
    match parser.peek() {
        None => Ok(expr),
        Some(_) => Err(DiceError::UnexpectedChar { at: parser.pos }),
    }
}

impl Expr {
    /// Rolls the expression. Arithmetic saturates instead of overflowing.
    pub fn roll(&self, rng: &mut dyn DiceRng) -> Roll {
        let mut dice = Vec::new();
        let total = self.eval(rng, &mut dice);
        Roll { total, dice }
    }

    fn eval(&self, rng: &mut dyn DiceRng, out: &mut Vec<DiceRoll>) -> i64 {
        match self {
            Expr::Number(n) => *n,
            Expr::Dice(dice) => {
                let roll = roll_dice(*dice, rng);
                let subtotal = roll.subtotal;
                out.push(roll);
                subtotal
            }
            Expr::Neg(e) => e.eval(rng, out).saturating_neg(),
            Expr::Add(a, b) => a.eval(rng, out).saturating_add(b.eval(rng, out)),
            Expr::Sub(a, b) => a.eval(rng, out).saturating_sub(b.eval(rng, out)),
            Expr::Mul(a, b) => a.eval(rng, out).saturating_mul(b.eval(rng, out)),
            Expr::Div(a, d) => a.eval(rng, out).div_euclid(*d),
        }
    }

    /// The expected value, for expressions without multiplication of two random terms.
    ///
    /// D&D rounds averages down: use [`Expr::average_floor`] for "42d8 + 126" → 315.
    /// Returns `None` when the expectation can't be computed exactly this way (a product
    /// of two random terms, or a division of a random term).
    pub fn average(&self) -> Option<f64> {
        match self {
            Expr::Number(n) => Some(*n as f64),
            Expr::Dice(dice) => Some(dice_average(*dice)),
            Expr::Neg(e) => e.average().map(|a| -a),
            Expr::Add(a, b) => Some(a.average()? + b.average()?),
            Expr::Sub(a, b) => Some(a.average()? - b.average()?),
            Expr::Mul(a, b) => match (a.constant(), b.constant()) {
                (Some(x), _) => b.average().map(|avg| x as f64 * avg),
                (_, Some(y)) => a.average().map(|avg| avg * y as f64),
                _ => None,
            },
            Expr::Div(a, d) => a.constant().map(|x| x.div_euclid(*d) as f64),
        }
    }

    /// The average rounded down, as stat blocks print it (`2d6` → 7, `4d12 + 5` → 31).
    pub fn average_floor(&self) -> Option<i64> {
        self.average().map(|a| a.floor() as i64)
    }

    /// The smallest and largest possible totals.
    pub fn bounds(&self) -> (i64, i64) {
        match self {
            Expr::Number(n) => (*n, *n),
            Expr::Dice(dice) => {
                let kept = i64::from(dice.keep.map_or(dice.count, |k| k.kept(dice.count)));
                (kept, kept.saturating_mul(i64::from(dice.sides)))
            }
            Expr::Neg(e) => {
                let (lo, hi) = e.bounds();
                (hi.saturating_neg(), lo.saturating_neg())
            }
            Expr::Add(a, b) => {
                let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
                (a0.saturating_add(b0), a1.saturating_add(b1))
            }
            Expr::Sub(a, b) => {
                let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
                (a0.saturating_sub(b1), a1.saturating_sub(b0))
            }
            Expr::Mul(a, b) => {
                let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
                let products = [
                    a0.saturating_mul(b0),
                    a0.saturating_mul(b1),
                    a1.saturating_mul(b0),
                    a1.saturating_mul(b1),
                ];
                (
                    products.into_iter().min().unwrap_or(0),
                    products.into_iter().max().unwrap_or(0),
                )
            }
            Expr::Div(a, d) => {
                let (lo, hi) = a.bounds();
                (lo.div_euclid(*d), hi.div_euclid(*d))
            }
        }
    }

    /// The value, if the expression has no dice.
    pub fn constant(&self) -> Option<i64> {
        match self {
            Expr::Number(n) => Some(*n),
            Expr::Dice(_) => None,
            Expr::Neg(e) => e.constant().map(i64::saturating_neg),
            Expr::Add(a, b) => Some(a.constant()?.saturating_add(b.constant()?)),
            Expr::Sub(a, b) => Some(a.constant()?.saturating_sub(b.constant()?)),
            Expr::Mul(a, b) => Some(a.constant()?.saturating_mul(b.constant()?)),
            Expr::Div(a, d) => Some(a.constant()?.div_euclid(*d)),
        }
    }

    /// The same expression with every dice count multiplied by `factor` and constants
    /// left alone: a critical hit's damage (`2d6 + 3` → `4d6 + 3`). Keep/drop counts
    /// scale too, so `2d20kh1` becomes `4d20kh2`. Counts saturate; parse the printed
    /// result to enforce [`MAX_DICE`].
    pub fn multiply_dice(&self, factor: u32) -> Expr {
        self.map(&|e| match e {
            Expr::Dice(d) => Some(Expr::Dice(Dice {
                count: d.count.saturating_mul(factor),
                sides: d.sides,
                keep: d.keep.map(|k| scale_keep(k, factor)),
            })),
            _ => None,
        })
    }

    /// The same expression `factor` times over, dice and constants alike: damage added
    /// per spell slot level (`1d6 + 1` per level, two levels up → `2d6 + 2`).
    pub fn repeat(&self, factor: u32) -> Expr {
        let factor_i = i64::from(factor);
        self.map(&|e| match e {
            Expr::Number(n) => Some(Expr::Number(n.saturating_mul(factor_i))),
            Expr::Dice(_) => Some(e.multiply_dice(factor)),
            // A product or quotient already scales with one of its operands.
            Expr::Mul(..) | Expr::Div(..) => Some(Expr::Mul(
                Box::new(e.clone()),
                Box::new(Expr::Number(factor_i)),
            )),
            _ => None,
        })
    }

    /// Rebuilds the tree, replacing each node `f` returns `Some` for.
    fn map(&self, f: &dyn Fn(&Expr) -> Option<Expr>) -> Expr {
        if let Some(replaced) = f(self) {
            return replaced;
        }
        match self {
            Expr::Number(_) | Expr::Dice(_) => self.clone(),
            Expr::Neg(e) => Expr::Neg(Box::new(e.map(f))),
            Expr::Add(a, b) => Expr::Add(Box::new(a.map(f)), Box::new(b.map(f))),
            Expr::Sub(a, b) => Expr::Sub(Box::new(a.map(f)), Box::new(b.map(f))),
            Expr::Mul(a, b) => Expr::Mul(Box::new(a.map(f)), Box::new(b.map(f))),
            Expr::Div(a, d) => Expr::Div(Box::new(a.map(f)), *d),
        }
    }

    /// Operator precedence, for printing with the fewest parentheses.
    fn precedence(&self) -> u8 {
        match self {
            Expr::Add(..) | Expr::Sub(..) => 1,
            Expr::Mul(..) | Expr::Div(..) => 2,
            Expr::Neg(_) => 3,
            Expr::Number(_) | Expr::Dice(_) => 4,
        }
    }
}

fn scale_keep(keep: Keep, factor: u32) -> Keep {
    match keep {
        Keep::KeepHighest(n) => Keep::KeepHighest(n.saturating_mul(factor)),
        Keep::KeepLowest(n) => Keep::KeepLowest(n.saturating_mul(factor)),
        Keep::DropHighest(n) => Keep::DropHighest(n.saturating_mul(factor)),
        Keep::DropLowest(n) => Keep::DropLowest(n.saturating_mul(factor)),
    }
}

fn dice_average(dice: Dice) -> f64 {
    let die = (f64::from(dice.sides) + 1.0) / 2.0;
    match dice.keep {
        None => f64::from(dice.count) * die,
        Some(keep) => keep_average(dice.count, dice.sides, keep),
    }
}

/// Expected sum of the kept dice, by order statistics: E[k-th lowest of n dice].
fn keep_average(count: u32, sides: u32, keep: Keep) -> f64 {
    let n = count as usize;
    let kept = keep.kept(count) as usize;
    let s = f64::from(sides);
    // P(a die ≤ v) = v / s. E[X_(k)] = Σ_{v=0}^{s-1} P(X_(k) > v), and
    // P(X_(k) > v) = P(fewer than k dice are ≤ v) = Σ_{j<k} C(n,j) p^j (1-p)^(n-j).
    let order_stat = |k: usize| -> f64 {
        (0..sides)
            .map(|v| {
                let p = f64::from(v) / s;
                (0..k)
                    .map(|j| binomial(n, j) * p.powi(j as i32) * (1.0 - p).powi((n - j) as i32))
                    .sum::<f64>()
            })
            .sum()
    };
    let ranks: Box<dyn Iterator<Item = usize>> = if keep.keeps_high() {
        Box::new((n - kept + 1)..=n)
    } else {
        Box::new(1..=kept)
    };
    ranks.map(order_stat).sum()
}

fn binomial(n: usize, k: usize) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

fn roll_dice(dice: Dice, rng: &mut dyn DiceRng) -> DiceRoll {
    let mut results: Vec<Die> = (0..dice.count)
        .map(|_| Die {
            value: rng.roll_die(dice.sides).clamp(1, dice.sides),
            kept: true,
        })
        .collect();
    if let Some(keep) = dice.keep {
        let discard = (dice.count - keep.kept(dice.count)) as usize;
        // Indices sorted so the dice to discard come first; ties discard the earliest.
        let mut order: Vec<usize> = (0..results.len()).collect();
        if keep.keeps_high() {
            order.sort_by_key(|&i| results[i].value);
        } else {
            order.sort_by_key(|&i| std::cmp::Reverse(results[i].value));
        }
        for &i in order.iter().take(discard) {
            results[i].kept = false;
        }
    }
    let subtotal = results
        .iter()
        .filter(|d| d.kept)
        .map(|d| i64::from(d.value))
        .sum();
    DiceRoll {
        dice,
        results,
        subtotal,
    }
}

struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
    dice: u32,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_spaces(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
    }

    /// Next non-space character, lowercased; `−` reads as `-`.
    fn next_token_char(&mut self) -> Option<char> {
        self.skip_spaces();
        self.peek().map(|c| {
            if c == '−' {
                '-'
            } else {
                c.to_ascii_lowercase()
            }
        })
    }

    fn expression(&mut self) -> Result<Expr, DiceError> {
        let mut left = self.term()?;
        loop {
            match self.next_token_char() {
                Some('+') => {
                    self.pos += 1;
                    left = Expr::Add(Box::new(left), Box::new(self.term()?));
                }
                Some('-') => {
                    self.pos += 1;
                    left = Expr::Sub(Box::new(left), Box::new(self.term()?));
                }
                _ => return Ok(left),
            }
        }
    }

    fn term(&mut self) -> Result<Expr, DiceError> {
        let mut left = self.unary()?;
        loop {
            match self.next_token_char() {
                Some('*' | '×') => {
                    self.pos += 1;
                    left = Expr::Mul(Box::new(left), Box::new(self.unary()?));
                }
                Some('/') => {
                    self.pos += 1;
                    let at = {
                        self.skip_spaces();
                        self.pos
                    };
                    let divisor = self.unary()?;
                    match divisor.constant() {
                        Some(d) if d > 0 => left = Expr::Div(Box::new(left), d),
                        _ => return Err(DiceError::InvalidDivisor { at }),
                    }
                }
                _ => return Ok(left),
            }
        }
    }

    fn unary(&mut self) -> Result<Expr, DiceError> {
        match self.next_token_char() {
            Some('-') => {
                self.pos += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some('+') => {
                self.pos += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }

    fn atom(&mut self) -> Result<Expr, DiceError> {
        let at = {
            self.skip_spaces();
            self.pos
        };
        match self.next_token_char() {
            None => Err(DiceError::UnexpectedEnd),
            Some('(') => {
                self.pos += 1;
                let inner = self.expression()?;
                match self.next_token_char() {
                    Some(')') => {
                        self.pos += 1;
                        Ok(inner)
                    }
                    None => Err(DiceError::UnexpectedEnd),
                    Some(_) => Err(DiceError::UnexpectedChar { at: self.pos }),
                }
            }
            Some('d') => self.dice(1),
            Some(c) if c.is_ascii_digit() => {
                let n = self.number()?;
                if self.peek().map(|c| c.to_ascii_lowercase()) == Some('d') {
                    let count = u32::try_from(n).map_err(|_| DiceError::TooManyDice)?;
                    if count == 0 {
                        return Err(DiceError::InvalidCount { at });
                    }
                    self.dice(count)
                } else {
                    Ok(Expr::Number(n))
                }
            }
            Some(_) => Err(DiceError::UnexpectedChar { at }),
        }
    }

    /// Reads digits at the current position (no leading spaces).
    fn number(&mut self) -> Result<i64, DiceError> {
        let at = self.pos;
        let mut value: i64 = 0;
        let mut digits = 0;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            value = value * 10 + i64::from(d);
            if value > MAX_CONSTANT {
                return Err(DiceError::NumberTooLarge { at });
            }
            self.pos += 1;
            digits += 1;
        }
        if digits == 0 {
            return match self.peek() {
                None => Err(DiceError::UnexpectedEnd),
                Some(_) => Err(DiceError::UnexpectedChar { at }),
            };
        }
        Ok(value)
    }

    /// At a `d`: reads the sides and an optional keep/drop modifier.
    fn dice(&mut self, count: u32) -> Result<Expr, DiceError> {
        self.pos += 1; // the 'd'
        let sides = if self.peek() == Some('%') {
            self.pos += 1;
            100
        } else {
            let sides_at = self.pos;
            let n = self.number()?;
            match u32::try_from(n) {
                Ok(s) if (1..=MAX_SIDES).contains(&s) => s,
                _ => return Err(DiceError::InvalidSides { at: sides_at }),
            }
        };
        self.dice = self.dice.saturating_add(count);
        if self.dice > MAX_DICE {
            return Err(DiceError::TooManyDice);
        }
        let keep = self.keep(count)?;
        Ok(Expr::Dice(Dice { count, sides, keep }))
    }

    fn keep(&mut self, count: u32) -> Result<Option<Keep>, DiceError> {
        let at = self.pos;
        let lower = |c: Option<&char>| c.map(char::to_ascii_lowercase);
        let (first, second) = (lower(self.chars.get(at)), lower(self.chars.get(at + 1)));
        let make: fn(u32) -> Keep = match (first, second) {
            (Some('k'), Some('h')) => Keep::KeepHighest,
            (Some('k'), Some('l')) => Keep::KeepLowest,
            (Some('d'), Some('h')) => Keep::DropHighest,
            (Some('d'), Some('l')) => Keep::DropLowest,
            _ => return Ok(None),
        };
        self.pos += 2;
        let n = if self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.number()?
        } else {
            1
        };
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let valid = match make(n) {
            Keep::KeepHighest(_) | Keep::KeepLowest(_) => (1..=count).contains(&n),
            Keep::DropHighest(_) | Keep::DropLowest(_) => n < count,
        };
        if !valid {
            return Err(DiceError::InvalidKeep { n, count, at });
        }
        Ok(Some(make(n)))
    }
}

impl fmt::Display for Dice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}d{}", self.count, self.sides)?;
        match self.keep {
            None => Ok(()),
            Some(Keep::KeepHighest(n)) => write!(f, "kh{n}"),
            Some(Keep::KeepLowest(n)) => write!(f, "kl{n}"),
            Some(Keep::DropHighest(n)) => write!(f, "dh{n}"),
            Some(Keep::DropLowest(n)) => write!(f, "dl{n}"),
        }
    }
}

/// Normalized form: `4d12 + 5`, `2d20kh1 - 1`, `(8d6) / 2` → `8d6 / 2`.
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Right operands of - and / need parentheses at equal precedence: a - (b + c).
        let operand = |f: &mut fmt::Formatter<'_>, e: &Expr, min: u8| {
            if e.precedence() < min {
                write!(f, "({e})")
            } else {
                write!(f, "{e}")
            }
        };
        match self {
            Expr::Number(n) => write!(f, "{n}"),
            Expr::Dice(d) => write!(f, "{d}"),
            Expr::Neg(e) => {
                f.write_str("-")?;
                operand(f, e, 3)
            }
            Expr::Add(a, b) => {
                operand(f, a, 1)?;
                f.write_str(" + ")?;
                operand(f, b, 1)
            }
            Expr::Sub(a, b) => {
                operand(f, a, 1)?;
                f.write_str(" - ")?;
                operand(f, b, 2)
            }
            Expr::Mul(a, b) => {
                operand(f, a, 2)?;
                f.write_str(" * ")?;
                operand(f, b, 3)
            }
            Expr::Div(a, d) => {
                operand(f, a, 2)?;
                write!(f, " / {d}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the given values in order, then repeats the last one.
    struct Fixed(Vec<u32>, usize);

    impl DiceRng for Fixed {
        fn roll_die(&mut self, _sides: u32) -> u32 {
            let v = self.0[self.1.min(self.0.len() - 1)];
            self.1 += 1;
            v
        }
    }

    fn fixed(values: &[u32]) -> Fixed {
        Fixed(values.to_vec(), 0)
    }

    #[test]
    fn stat_block_averages_round_down() {
        for (formula, average) in [
            ("42d8 + 126", 315), // Lich (XMM)
            ("2d6", 7),
            ("4d12 + 5", 31),
            ("3d6+5", 15),
            ("9d6", 31),
            ("1d4 − 1", 1),
            ("d20", 10),
        ] {
            assert_eq!(
                parse(formula).unwrap().average_floor(),
                Some(average),
                "{formula}"
            );
        }
    }

    #[test]
    fn keep_and_drop_averages() {
        let adv = parse("2d20kh1").unwrap().average().unwrap();
        assert!((adv - 13.825).abs() < 1e-9, "{adv}");
        let dis = parse("2d20kl").unwrap().average().unwrap();
        assert!((dis - 7.175).abs() < 1e-9, "{dis}");
        let stats = parse("4d6dl1").unwrap().average().unwrap();
        assert!((stats - 12.244_598_765_432_1).abs() < 1e-9, "{stats}");
        // Keeping all dice is the plain average.
        assert_eq!(
            parse("3d6kh3").unwrap().average(),
            parse("3d6").unwrap().average()
        );
    }

    #[test]
    fn rolls_with_keep_and_arithmetic() {
        let roll = parse("4d6dl1 + 2").unwrap().roll(&mut fixed(&[3, 1, 6, 1]));
        assert_eq!(roll.total, 3 + 6 + 1 + 2);
        let kept: Vec<bool> = roll.dice[0].results.iter().map(|d| d.kept).collect();
        assert_eq!(kept, [true, false, true, true]); // the first of two 1s is dropped

        let roll = parse("2d20kh1").unwrap().roll(&mut fixed(&[4, 17]));
        assert_eq!(roll.total, 17);
        let roll = parse("(8d6) / 2").unwrap().roll(&mut fixed(&[5]));
        assert_eq!(roll.total, 20);
        let roll = parse("-(1d4) * 3").unwrap().roll(&mut fixed(&[2]));
        assert_eq!(roll.total, -6);
        let roll = parse("d%").unwrap().roll(&mut fixed(&[100]));
        assert_eq!((roll.total, roll.dice[0].dice.sides), (100, 100));
    }

    #[test]
    fn bounds() {
        assert_eq!(parse("2d6 + 3").unwrap().bounds(), (5, 15));
        assert_eq!(parse("1d4 - 1d6").unwrap().bounds(), (-5, 3));
        assert_eq!(parse("2d20kh1").unwrap().bounds(), (1, 20));
        assert_eq!(parse("(1d8)/2").unwrap().bounds(), (0, 4));
    }

    #[test]
    fn normalized_display() {
        for (input, shown) in [
            ("4D12+5", "4d12 + 5"),
            ("d20", "1d20"),
            ("2d20KH", "2d20kh1"),
            ("(8d6)/2", "8d6 / 2"),
            ("1d6-(1+2)", "1d6 - (1 + 2)"),
            ("(1+2)*3", "(1 + 2) * 3"),
            ("-1d4", "-1d4"),
            ("d%", "1d100"),
        ] {
            let parsed = parse(input).unwrap();
            assert_eq!(parsed.to_string(), shown, "{input}");
            assert_eq!(parse(shown).unwrap(), parsed, "round trip of {shown}");
        }
    }

    #[test]
    fn refuses_bad_input() {
        assert_eq!(parse("   "), Err(DiceError::Empty));
        assert_eq!(parse("2d"), Err(DiceError::UnexpectedEnd));
        assert_eq!(parse("2d6 +"), Err(DiceError::UnexpectedEnd));
        assert_eq!(parse("2x6"), Err(DiceError::UnexpectedChar { at: 1 }));
        assert_eq!(parse("2d0"), Err(DiceError::InvalidSides { at: 2 }));
        assert_eq!(parse("0d6"), Err(DiceError::InvalidCount { at: 0 }));
        assert_eq!(parse("1001d6"), Err(DiceError::TooManyDice));
        assert_eq!(parse("600d6+600d6"), Err(DiceError::TooManyDice));
        assert_eq!(
            parse("2d20kh3"),
            Err(DiceError::InvalidKeep {
                n: 3,
                count: 2,
                at: 4
            })
        );
        assert_eq!(
            parse("2d6dl2"),
            Err(DiceError::InvalidKeep {
                n: 2,
                count: 2,
                at: 3
            })
        );
        assert_eq!(parse("1d6/0"), Err(DiceError::InvalidDivisor { at: 4 }));
        assert_eq!(parse("10/1d4"), Err(DiceError::InvalidDivisor { at: 3 }));
        assert_eq!(parse("(1d6"), Err(DiceError::UnexpectedEnd));
        assert_eq!(parse("9999999"), Err(DiceError::NumberTooLarge { at: 0 }));
        assert_eq!(parse(&"1+".repeat(200)), Err(DiceError::TooLong));
    }

    #[test]
    fn rolls_stay_in_bounds_with_any_rng_output() {
        // A misbehaving RNG is clamped to 1..=sides.
        let roll = parse("3d6").unwrap().roll(&mut fixed(&[0, 9, 4]));
        let values: Vec<u32> = roll.dice[0].results.iter().map(|d| d.value).collect();
        assert_eq!(values, [1, 6, 4]);
    }

    #[test]
    fn critical_dice_and_per_level_repeats() {
        let print = |s: &str, f: &dyn Fn(&Expr) -> Expr| f(&parse(s).unwrap()).to_string();
        assert_eq!(print("2d6 + 3", &|e| e.multiply_dice(2)), "4d6 + 3");
        assert_eq!(
            print("1d8 + 1d6 - 1", &|e| e.multiply_dice(2)),
            "2d8 + 2d6 - 1"
        );
        assert_eq!(print("2d20kh1", &|e| e.multiply_dice(2)), "4d20kh2");
        assert_eq!(print("1d6", &|e| e.repeat(3)), "3d6");
        assert_eq!(print("1d4 + 1", &|e| e.repeat(2)), "2d4 + 2");
        assert_eq!(print("2d6 * 2", &|e| e.repeat(2)), "2d6 * 2 * 2");
        assert_eq!(print("1d6", &|e| e.repeat(0)), "0d6");
    }
}
