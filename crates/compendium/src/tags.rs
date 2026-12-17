//! 5etools inline tags: `{@tag text|arg|display}`. This module only turns them into plain
//! text (for search and summaries); rendering them as links and rolls comes later.

/// Splits text into plain segments and whole tags (`{@…}` with nested braces balanced).
pub(crate) fn split_by_tags(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let bytes = text.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        if bytes[i] == b'{' && matches!(bytes.get(i + 1), Some(b'@') | Some(b'=')) {
            let mut depth = 0usize;
            let mut end = None;
            for (j, &b) in bytes.iter().enumerate().skip(i) {
                match b {
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(j);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(end) = end {
                if start < i {
                    parts.push(&text[start..i]);
                }
                parts.push(&text[i..=end]);
                i = end + 1;
                start = i;
                continue;
            }
            break; // unbalanced: keep the rest as plain text
        }
        i += 1;
    }
    if start < text.len() {
        parts.push(&text[start..]);
    }
    parts
}

/// Splits a tag's content at top-level `|` (ignoring pipes inside nested tags).
fn split_args(content: &str) -> Vec<&str> {
    let mut args = Vec::new();
    let (mut depth, mut start) = (0usize, 0);
    for (i, c) in content.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '|' if depth == 0 => {
                args.push(&content[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(&content[start..]);
    args
}

fn signed(number: &str) -> String {
    let n = number.trim();
    if n.starts_with('+') || n.starts_with('-') {
        n.to_owned()
    } else {
        format!("+{n}")
    }
}

fn attack_label(code: &str) -> &'static str {
    match code.trim() {
        "mw" => "Melee Weapon Attack:",
        "rw" => "Ranged Weapon Attack:",
        "mw,rw" | "rw,mw" => "Melee or Ranged Weapon Attack:",
        "ms" => "Melee Spell Attack:",
        "rs" => "Ranged Spell Attack:",
        "ms,rs" | "rs,ms" => "Melee or Ranged Spell Attack:",
        "m" => "Melee Attack Roll:",
        "r" => "Ranged Attack Roll:",
        "m,r" | "r,m" => "Melee or Ranged Attack Roll:",
        _ => "Attack:",
    }
}

fn ability_name(code: &str) -> &'static str {
    match code.trim() {
        "str" => "Strength",
        "dex" => "Dexterity",
        "con" => "Constitution",
        "int" => "Intelligence",
        "wis" => "Wisdom",
        "cha" => "Charisma",
        _ => "",
    }
}

fn render_tag(tag: &str) -> String {
    // tag is "{@name content}" or "{=variable}".
    let inner = &tag[2..tag.len() - 1];
    if tag.starts_with("{=") {
        return String::new();
    }
    let (name, content) = match inner.split_once(char::is_whitespace) {
        Some((name, content)) => (name, content.trim()),
        None => (inner, ""),
    };
    let args = split_args(content);
    let first = args.first().copied().unwrap_or("");
    let display = |index: usize| args.get(index).copied().filter(|s| !s.is_empty());
    let text = match name {
        "h" => "Hit: ".to_owned(),
        "m" => "Miss: ".to_owned(),
        "hom" => "Hit or Miss: ".to_owned(),
        "atk" | "atkr" => attack_label(first).to_owned(),
        "hit" | "d20" => display(1)
            .map(str::to_owned)
            .unwrap_or_else(|| signed(first)),
        "dc" => display(1)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("DC {first}")),
        "recharge" => {
            if first.is_empty() || first == "6" {
                "(Recharge 6)".to_owned()
            } else {
                format!("(Recharge {first}–6)")
            }
        }
        "chance" => display(1)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{first} percent")),
        "dice" | "damage" | "autodice" => display(1).unwrap_or(first).to_owned(),
        "scaledice" | "scaledamage" => display(3).or(display(2)).unwrap_or(first).to_owned(),
        "actSave" => format!("{} Saving Throw:", ability_name(first)),
        "actSaveFail" => "Failure:".to_owned(),
        "actSaveSuccess" => "Success:".to_owned(),
        "actSaveSuccessOrFail" => "Failure or Success:".to_owned(),
        "actTrigger" => "Trigger:".to_owned(),
        "actResponse" => "Response:".to_owned(),
        // Formatting tags wrap text that may hold more tags.
        "b" | "bold" | "i" | "italic" | "u" | "underline" | "s" | "strike" | "sup" | "sub"
        | "code" | "note" | "tip" | "highlight" | "kbd" | "style" | "font" => content.to_owned(),
        // Links and everything else: "text|source|display text".
        _ => display(2).unwrap_or(first).to_owned(),
    };
    strip_tags(&text)
}

/// A piece of tagged text: plain text, or one tag split into its name and arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token<'a> {
    Text(&'a str),
    /// `{@name arg|arg|…}`. Arguments are untrimmed except for the leading space.
    Tag {
        name: &'a str,
        args: Vec<&'a str>,
    },
    /// `{=variable}` (resolved during import; rarely left in data).
    Variable(&'a str),
}

/// Splits text into plain text and top-level tags (nested tags stay inside arguments).
///
/// ```
/// use leiqvtt_compendium::{Token, tokenize};
/// assert_eq!(
///     tokenize("{@hit 12} to hit"),
///     vec![Token::Tag { name: "hit", args: vec!["12"] }, Token::Text(" to hit")]
/// );
/// ```
pub fn tokenize(text: &str) -> Vec<Token<'_>> {
    split_by_tags(text)
        .into_iter()
        .map(|part| {
            if let Some(inner) = part.strip_prefix("{@").and_then(|p| p.strip_suffix('}')) {
                let (name, content) = match inner.split_once(char::is_whitespace) {
                    Some((name, content)) => (name, content.trim_start()),
                    None => (inner, ""),
                };
                let args = if content.is_empty() {
                    Vec::new()
                } else {
                    split_args(content)
                };
                Token::Tag { name, args }
            } else if let Some(inner) = part.strip_prefix("{=").and_then(|p| p.strip_suffix('}')) {
                Token::Variable(inner)
            } else {
                Token::Text(part)
            }
        })
        .collect()
}

/// Replaces every inline tag with its plain display text.
///
/// ```
/// use leiqvtt_compendium::strip_tags;
/// assert_eq!(strip_tags("{@atk mw} {@hit 4} to hit"), "Melee Weapon Attack: +4 to hit");
/// assert_eq!(strip_tags("cast {@spell fireball|XPHB|a fireball}"), "cast a fireball");
/// ```
pub fn strip_tags(text: &str) -> String {
    if !text.contains("{@") && !text.contains("{=") {
        return text.to_owned();
    }
    split_by_tags(text)
        .into_iter()
        .map(|part| {
            if part.starts_with("{@") || part.starts_with("{=") {
                render_tag(part)
            } else {
                part.to_owned()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_text_and_nested_tags() {
        assert_eq!(
            split_by_tags("a {@b bold {@i nested}} c {@dice 1d6}"),
            vec!["a ", "{@b bold {@i nested}}", " c ", "{@dice 1d6}"]
        );
        assert_eq!(split_by_tags("unbalanced {@b"), vec!["unbalanced {@b"]);
    }

    #[test]
    fn strips_common_tags() {
        assert_eq!(
            strip_tags("{@h}5 ({@damage 1d6 + 2}) slashing"),
            "Hit: 5 (1d6 + 2) slashing"
        );
        assert_eq!(strip_tags("a {@creature goblin|mm|goblins}"), "a goblins");
        assert_eq!(strip_tags("{@condition prone}"), "prone");
        assert_eq!(strip_tags("{@dc 15} {@recharge 5}"), "DC 15 (Recharge 5–6)");
        assert_eq!(strip_tags("{@scaledamage 8d6|3-9|1d6}"), "1d6");
        assert_eq!(strip_tags("{@b {@i very} bold}"), "very bold");
        assert_eq!(
            strip_tags("{@actSave dex} {@actSaveFail}"),
            "Dexterity Saving Throw: Failure:"
        );
    }
}
