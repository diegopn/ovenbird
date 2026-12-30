use super::{command, group, whitespace_end};

pub(super) fn citation(source: &str, after_command: usize) -> Option<(usize, Vec<&str>)> {
    let mut position = whitespace_end(source, after_command);
    for _ in 0..2 {
        let Some((_, end)) = group(source, position, '[', ']') else {
            break;
        };
        position = whitespace_end(source, end);
    }
    let (content, end) = group(source, position, '{', '}')?;
    let keys = source[content]
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    if keys.iter().any(|key| {
        key.is_empty()
            || key
                .chars()
                .any(|ch| ch.is_whitespace() || "{}[]\\%#$".contains(ch))
    }) {
        return None;
    }
    Some((end, keys))
}

pub(super) fn math_parenthesized(source: &str, start: usize, opener: &str) -> Option<usize> {
    let closer = if opener == "(" { ")" } else { "]" };
    let mut position = start + 2;
    while position < source.len() {
        let ch = source[position..].chars().next()?;
        if ch == '\\' {
            let (name, end) = command(source, position);
            if name == closer {
                return Some(end);
            }
            position = end;
        } else if ch == '%' {
            position += source[position..].find('\n')?;
        } else {
            position += ch.len_utf8();
        }
    }
    None
}

/// Return the source for complete expressions outside the supported subset.
pub(super) fn math_element(source: &str) -> Option<String> {
    let body = if let Some(body) = source.strip_prefix("$$") {
        body.strip_suffix("$$")?
    } else if let Some(body) = source.strip_prefix('$') {
        body.strip_suffix('$')?
    } else if let Some(body) = source.strip_prefix("\\(") {
        body.strip_suffix("\\)")?
    } else if let Some(body) = source.strip_prefix("\\[") {
        body.strip_suffix("\\]")?
    } else {
        return None;
    };
    if body.trim().is_empty() || !balanced_braces(body) {
        return None;
    }
    // A mismatched delimiter is source to repair in Code mode.
    if body.contains('$') || body.contains("\\)") || body.contains("\\]") {
        return None;
    }
    Some(render_math(body).unwrap_or_else(|| source.to_owned()))
}

fn balanced_braces(body: &str) -> bool {
    let mut depth = 0usize;
    let mut chars = body.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            '{' => depth += 1,
            '}' if depth == 0 => return false,
            '}' => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

fn render_math(body: &str) -> Option<String> {
    let mut output = String::new();
    let mut position = 0;
    while position < body.len() {
        let ch = body[position..].chars().next()?;
        position += ch.len_utf8();
        match ch {
            '^' | '_' => {
                let script = if body[position..].starts_with('{') {
                    let (content, end) = group(body, position, '{', '}')?;
                    position = end;
                    &body[content]
                } else {
                    let next = body[position..].chars().next()?;
                    let start = position;
                    position += next.len_utf8();
                    &body[start..position]
                };
                if script.is_empty() {
                    return None;
                }
                for script_ch in script.chars() {
                    output.push(script_char(script_ch, ch == '^')?);
                }
            }
            '\\' => {
                let (name, end) = command(body, position - 1);
                output.push(match name {
                    "alpha" => 'α',
                    "beta" => 'β',
                    "gamma" => 'γ',
                    "delta" => 'δ',
                    "epsilon" => 'ε',
                    "theta" => 'θ',
                    "lambda" => 'λ',
                    "mu" => 'μ',
                    "pi" => 'π',
                    "rho" => 'ρ',
                    "sigma" => 'σ',
                    "phi" => 'φ',
                    "omega" => 'ω',
                    "times" => '×',
                    "cdot" => '·',
                    "pm" => '±',
                    "le" | "leq" => '≤',
                    "ge" | "geq" => '≥',
                    "ne" | "neq" => '≠',
                    "infty" => '∞',
                    _ => return None,
                });
                position = whitespace_end(body, end);
            }
            ch if ch.is_alphanumeric() || "+-=()[]/|<>,.:!*".contains(ch) => output.push(ch),
            ch if ch.is_whitespace() => {}
            _ => return None,
        }
    }
    Some(output)
}

fn script_char(ch: char, superscript: bool) -> Option<char> {
    let (plain, script) = if superscript {
        ("0123456789+-=()in", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁱⁿ")
    } else {
        (
            "0123456789+-=()aehijklmnoprstuvx",
            "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ",
        )
    };
    plain
        .chars()
        .position(|c| c == ch)
        .and_then(|index| script.chars().nth(index))
}
