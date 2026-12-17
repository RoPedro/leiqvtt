//! Dynamic text in `_copy` modifications: `<$name$>`, `<$to_hit__str$>`, … resolved
//! against the creature being built (5etools' `DataUtil.generic.variableResolver`).
//! Unknown variables are left as they are, like 5etools does.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::json::walk_strings;

static VARIABLE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"<\$([^$]+)\$>").ok());
/// "Adult Red Dragon" → "Dragon" (`getShortNameFromName`).
static DRAGON: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)(?:adult|ancient|young) \w+ (dragon|dracolich)").ok());

/// Resolves every variable in `value` (in place) using `entity` for the numbers.
pub(crate) fn resolve(value: &mut Value, entity: &Value) {
    let Some(re) = VARIABLE.as_ref() else {
        return;
    };
    walk_strings(value, &mut |text| {
        if !text.contains("<$") {
            return text.to_owned();
        }
        re.replace_all(text, |caps: &regex::Captures<'_>| {
            let whole = caps.get(0).map_or("", |m| m.as_str());
            let variable = caps.get(1).map_or("", |m| m.as_str());
            let mut parts = variable.split("__");
            let mode = parts.next().unwrap_or("");
            let detail = parts.next();
            resolve_one(mode, detail, entity).unwrap_or_else(|| whole.to_owned())
        })
        .into_owned()
    });
}

fn resolve_one(mode: &str, detail: Option<&str>, ent: &Value) -> Option<String> {
    Some(match mode {
        "name" => ent.get("name")?.as_str()?.to_owned(),
        "short_name" => short_name(ent, false),
        "title_short_name" => short_name(ent, true),
        "dc" | "spell_dc" => {
            (8 + ability_mod(ent, detail?)? + cr_to_pb(ent).unwrap_or(0)).to_string()
        }
        "to_hit" => signed(cr_to_pb(ent).unwrap_or(0) + ability_mod(ent, detail?)?),
        "damage_mod" => match ability_mod(ent, detail?)? {
            0 => String::new(),
            n if n > 0 => format!(" + {n}"),
            n => format!(" - {}", n.abs()),
        },
        "damage_avg" => {
            let mut expression = detail?.to_owned();
            for ability in ["str", "dex", "con", "int", "wis", "cha"] {
                if expression.contains(ability) {
                    expression =
                        expression.replace(ability, &ability_mod(ent, ability)?.to_string());
                }
            }
            expression = expression.replace("size_mult", &size_mult(ent).to_string());
            eval_math(&expression)?.floor().to_string()
        }
        "size_mult" => match detail {
            None => size_mult(ent).to_string(),
            Some(expression) => (size_mult(ent) as f64 * eval_math(expression)?)
                .floor()
                .to_string(),
        },
        _ => return None,
    })
}

fn signed(n: i64) -> String {
    if n >= 0 {
        format!("+{n}")
    } else {
        n.to_string()
    }
}

/// `Math.floor((score - 10) / 2)` for the ability score `ent[ability]`.
pub(crate) fn ability_mod(ent: &Value, ability: &str) -> Option<i64> {
    let score = ent.get(ability)?.as_f64()?;
    Some(((score - 10.0) / 2.0).floor() as i64)
}

/// Challenge rating as a number. `None` when unknown, custom or missing.
pub(crate) fn cr_number(cr: Option<&Value>) -> Option<f64> {
    let text = match cr? {
        Value::String(text) => text.as_str(),
        Value::Object(object) => object.get("cr")?.as_str()?,
        _ => return None,
    };
    let parts: Vec<&str> = text.trim().split('/').filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        [whole] => whole.parse().ok(),
        [numerator, denominator] => {
            let (n, d): (f64, f64) = (numerator.parse().ok()?, denominator.parse().ok()?);
            (d != 0.0).then(|| n / d)
        }
        _ => None,
    }
}

/// Proficiency bonus from challenge rating (`Parser.crToPb`).
pub(crate) fn cr_to_pb(ent: &Value) -> Option<i64> {
    let cr = cr_number(ent.get("cr"))?;
    if cr < 0.0 {
        return None;
    }
    Some(if cr < 5.0 {
        2
    } else {
        (cr / 4.0).ceil() as i64 + 1
    })
}

fn size_mult(ent: &Value) -> i64 {
    match ent
        .get("size")
        .and_then(|s| s.get(0))
        .and_then(Value::as_str)
    {
        Some("L") => 2,
        Some("H") => 3,
        Some("G") => 4,
        _ => 1,
    }
}

/// `Renderer.monster.getShortName`: "the goblin", "Zariel", "The Dragon"…
pub(crate) fn short_name(ent: &Value, title_case: bool) -> String {
    let name = ent.get("name").and_then(Value::as_str).unwrap_or("");
    let named = ent
        .get("isNamedCreature")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let prefix = if named {
        ""
    } else if title_case {
        "The "
    } else {
        "the "
    };
    match ent.get("shortName") {
        Some(Value::Bool(true)) => return format!("{prefix}{name}"),
        Some(Value::String(short)) if !short.is_empty() => {
            let short = if prefix.is_empty() && title_case {
                to_title_case(short)
            } else if named {
                short.clone()
            } else {
                short.to_lowercase()
            };
            return format!("{prefix}{short}");
        }
        _ => {}
    }
    let base = name.split(',').next().unwrap_or("");
    let out = match DRAGON.as_ref() {
        Some(re) => re.replace_all(base, "${1}").into_owned(),
        None => base.to_owned(),
    };
    let out = if named {
        out.split(' ').next().unwrap_or("").to_owned()
    } else {
        out.to_lowercase()
    };
    format!("{prefix}{out}")
}

fn to_title_case(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Evaluates `+ - * /` arithmetic (with unary minus), after removing every other
/// character like 5etools' `getCleanMathExpression`. `None` if it isn't valid.
pub(crate) fn eval_math(expression: &str) -> Option<f64> {
    let clean: Vec<char> = expression
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '*' | '/' | '.'))
        .collect();
    let mut parser = MathParser {
        chars: &clean,
        pos: 0,
    };
    let value = parser.sum()?;
    (parser.pos == clean.len() && value.is_finite()).then_some(value)
}

struct MathParser<'a> {
    chars: &'a [char],
    pos: usize,
}

impl MathParser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        while let Some(op @ ('+' | '-')) = self.peek() {
            self.pos += 1;
            let rhs = self.product()?;
            value = if op == '+' { value + rhs } else { value - rhs };
        }
        Some(value)
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.unary()?;
        while let Some(op @ ('*' | '/')) = self.peek() {
            self.pos += 1;
            let rhs = self.unary()?;
            value = if op == '*' { value * rhs } else { value / rhs };
        }
        Some(value)
    }

    fn unary(&mut self) -> Option<f64> {
        match self.peek()? {
            '-' => {
                self.pos += 1;
                Some(-self.unary()?)
            }
            '+' => {
                self.pos += 1;
                self.unary()
            }
            _ => self.number(),
        }
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '.') {
            self.pos += 1;
        }
        self.chars[start..self.pos]
            .iter()
            .collect::<String>()
            .parse()
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn evaluates_math() {
        assert_eq!(eval_math("7+3"), Some(10.0));
        assert_eq!(eval_math("2.5+-1*3"), Some(-0.5));
        assert_eq!(eval_math("2*(3)"), Some(6.0)); // parentheses are stripped, like 5etools
        assert_eq!(eval_math("+"), None);
    }

    #[test]
    fn resolves_creature_variables() {
        let ent = json!({"name": "Test Brute", "str": 18, "cr": "5", "size": ["L"]});
        let mut text = json!([
            "<$title_short_name$> hits <$to_hit__str$> for <$damage_avg__7+str$> (1d8<$damage_mod__str$>), DC <$dc__str$>, x<$size_mult$>. <$unknown$>"
        ]);
        resolve(&mut text, &ent);
        assert_eq!(
            text,
            json!(["The test brute hits +7 for 11 (1d8 + 4), DC 15, x2. <$unknown$>"])
        );
    }

    #[test]
    fn short_names() {
        assert_eq!(
            short_name(&json!({"name": "Adult Red Dragon"}), false),
            "the dragon"
        );
        assert_eq!(
            short_name(
                &json!({"name": "Mira, the Bold", "isNamedCreature": true}),
                false
            ),
            "Mira"
        );
        assert_eq!(
            short_name(&json!({"name": "Hill Giant", "shortName": "giant"}), true),
            "The giant"
        );
        assert_eq!(
            short_name(&json!({"name": "Hill Giant", "shortName": true}), false),
            "the Hill Giant"
        );
    }

    #[test]
    fn challenge_ratings() {
        assert_eq!(cr_number(Some(&json!("1/4"))), Some(0.25));
        assert_eq!(
            cr_number(Some(&json!({"cr": "10", "lair": "11"}))),
            Some(10.0)
        );
        assert_eq!(cr_number(Some(&json!("Unknown"))), None);
        assert_eq!(cr_to_pb(&json!({"cr": "17"})), Some(6));
    }
}
