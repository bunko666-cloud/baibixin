//! 白鼻心 baibixin 0.1.0 — pure masking / de-identification logic (no pgrx dependency).
//! Every function here is deterministic and side-effect free.

use crate::crypto::hex;
use crate::crypto::hmac_sha256;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct ParamError(pub String);

type R<T> = Result<T, ParamError>;

fn err<T>(msg: impl Into<String>) -> R<T> {
    Err(ParamError(msg.into()))
}

fn is_ascii_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3134F)
}

/// Mask characters at positions (0-based) where f(i) is true.
fn mask_positions<F: Fn(usize) -> bool>(chars: &[char], f: F, m: char) -> String {
    chars.iter().enumerate().map(|(i, &c)| if f(i) { m } else { c }).collect()
}

// ---------------------------------------------------------------- 1. tw_id
/// National ID / ARC masking: keep first 2 chars + last 2, mask the middle 6.
pub fn mask_tw_id(val: &str) -> String {
    let s: String = val.trim().to_uppercase();
    let c: Vec<char> = s.chars().collect();
    let n = c.len();
    let well_formed = n == 10
        && c[0].is_ascii_uppercase()
        && (is_ascii_digit(c[1]) || c[1].is_ascii_uppercase())
        && c[2..].iter().all(|&x| is_ascii_digit(x));
    if well_formed {
        return mask_positions(&c, |i| (2..8).contains(&i), '*');
    }
    // Fallback: never reveal an unrecognised value; mask everything except the last 2 chars
    // when the input is longer than 4 chars, otherwise mask everything.
    if n == 0 {
        return String::new();
    }
    if n > 4 {
        mask_positions(&c, |i| i < n - 2, '*')
    } else {
        "*".repeat(n)
    }
}

// ---------------------------------------------------------------- 2. tw_name
pub const COMPOUND_SURNAMES: &[&str] = &[
    "歐陽", "司馬", "諸葛", "上官", "端木", "皇甫", "令狐", "司徒", "慕容", "夏侯", "長孫", "宇文",
    "獨孤", "尉遲", "公孫", "申屠", "軒轅", "東方", "西門", "南宮", "北宮", "范姜", "張簡", "郭周",
    "陳林", "第五", "澹臺", "濮陽", "淳于", "單于", "太叔", "聞人", "赫連", "万俟", "萬俟", "百里",
    "東郭", "呼延", "左丘", "梁丘", "拓跋", "鍾離",
];

fn mask_latin_word(word: &str) -> String {
    let mut out = String::new();
    let mut start_of_part = true;
    for ch in word.chars() {
        if ch == '-' || ch == '\'' || ch == '.' {
            out.push(ch);
            start_of_part = true;
        } else if start_of_part {
            out.push(ch);
            start_of_part = false;
        } else {
            out.push('*');
        }
    }
    out
}

/// Taiwanese / CJK name masking with compound-surname support; Latin names masked per word.
pub fn mask_tw_name(val: &str) -> String {
    let s = val.trim();
    let c: Vec<char> = s.chars().collect();
    let n = c.len();
    if n == 0 {
        return String::new();
    }
    if !c.iter().any(|&x| is_cjk(x)) {
        let mut out = String::new();
        let mut word = String::new();
        for &ch in &c {
            if ch.is_whitespace() {
                out.push_str(&mask_latin_word(&word));
                word.clear();
                out.push(ch);
            } else {
                word.push(ch);
            }
        }
        out.push_str(&mask_latin_word(&word));
        return out;
    }
    const M: char = '○';
    if n == 1 {
        return M.to_string();
    }
    let head2: String = c[..2].iter().collect();
    let surname_len = if n >= 3 && COMPOUND_SURNAMES.contains(&head2.as_str()) { 2 } else { 1 };
    if n == 2 || n == surname_len + 1 {
        // two-char name or compound surname + single given char: mask the last char
        return mask_positions(&c, |i| i == n - 1, M);
    }
    mask_positions(&c, |i| i >= surname_len && i < n - 1, M)
}

// ---------------------------------------------------------------- 3. tw_phone
fn halfwidth_digit(c: char) -> char {
    if ('０'..='９').contains(&c) {
        char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap()
    } else {
        c
    }
}

/// Landline area-code length (including leading 0) by prefix and total digit count.
fn landline_area_len(d: &[char]) -> usize {
    let n = d.len();
    let p2: String = d.iter().take(2).collect();
    let p3: String = d.iter().take(3).collect();
    let p4: String = d.iter().take(4).collect();
    if p2 == "02" || p2 == "04" {
        return 2;
    }
    if ["037", "049", "082", "089"].contains(&p3.as_str()) {
        return 3;
    }
    if p4 == "0836" {
        return 4;
    }
    if n >= 10 { 2 } else { 3 }
}

pub fn mask_tw_phone(val: &str) -> String {
    let orig: Vec<char> = val.trim().chars().collect();
    let mut c: Vec<char> = orig.iter().map(|&ch| halfwidth_digit(ch)).collect();
    let mut ext_at = c.len();
    for (i, &ch) in c.iter().enumerate() {
        if ch == '#' || ch == '分' || ch == '轉' {
            ext_at = i;
            break;
        }
    }
    let lower: String = c.iter().collect::<String>().to_lowercase();
    if let Some(p) = lower.find("ext") {
        let idx = lower[..p].chars().count();
        if idx < ext_at {
            ext_at = idx;
        }
    }
    let _ext: Vec<char> = c.split_off(ext_at);
    let digit_pos: Vec<usize> = c.iter().enumerate().filter(|(_, ch)| is_ascii_digit(**ch)).map(|(i, _)| i).collect();
    let d: Vec<char> = digit_pos.iter().map(|&i| c[i]).collect();
    let n = d.len();
    let mut mask_digit = vec![false; n];
    let intl = c.iter().find(|ch| !ch.is_whitespace()).map(|&ch| ch == '+').unwrap_or(false)
        && n >= 3
        && d[0] == '8'
        && d[1] == '8'
        && d[2] == '6';
    if intl {
        let nat = &d[3..];
        let m = nat.len();
        if m >= 1 && nat[0] == '9' {
            for k in 3..m.saturating_sub(3) {
                mask_digit[3 + k] = true;
            }
        } else if m > 0 {
            let area = if nat[0] == '2' || nat[0] == '4' { 1 } else if m >= 9 { 1 } else { 2 };
            let sub = m.saturating_sub(area);
            let keep_tail = 4.min(sub.saturating_sub(1));
            for k in area..m - keep_tail {
                mask_digit[3 + k] = true;
            }
        }
    } else if n == 10 && d[0] == '0' && d[1] == '9' {
        for k in 4..7 {
            mask_digit[k] = true;
        }
    } else if n >= 8 && d[0] == '0' {
        let area = landline_area_len(&d);
        let sub = n - area;
        let keep_tail = 4.min(sub.saturating_sub(1));
        for k in area..n - keep_tail {
            mask_digit[k] = true;
        }
    } else if n > 0 {
        let keep_tail = if n > 4 { 3 } else { 0 };
        for k in 0..n - keep_tail {
            mask_digit[k] = true;
        }
    }
    for (k, &pos) in digit_pos.iter().enumerate() {
        if mask_digit[k] {
            c[pos] = '*';
        } else {
            c[pos] = orig[pos];
        }
    }
    for (k, ch) in c.iter_mut().enumerate() {
        if !is_ascii_digit(*ch) && *ch != '*' {
            *ch = orig[k];
        }
    }
    c.extend(orig[ext_at..].iter());
    c.into_iter().collect()
}

// ---------------------------------------------------------------- 4. tw_address
pub fn mask_tw_address(val: &str, keep_level: &str) -> R<String> {
    let level = keep_level.trim().to_lowercase();
    if !["city", "district", "road"].contains(&level.as_str()) {
        return err(format!("invalid keep_level \"{keep_level}\": must be 'city', 'district' or 'road'"));
    }
    let s = val.trim();
    let c: Vec<char> = s.chars().collect();
    if c.is_empty() {
        return Ok(String::new());
    }
    let mut i = 0;
    while i < c.len() && is_ascii_digit(halfwidth_digit(c[i])) {
        i += 1;
    }
    if i > 0 && i < c.len() && (c[i] == ' ' || c[i] == '\u{3000}') {
        while i < c.len() && (c[i] == ' ' || c[i] == '\u{3000}') {
            i += 1;
        }
    }
    let mut cut: Option<usize> = None;
    let mut city_end = None;
    for j in i..c.len().min(i + 4) {
        if c[j] == '市' || c[j] == '縣' {
            city_end = Some(j + 1);
            break;
        }
    }
    if let Some(ce) = city_end {
        if level == "city" {
            cut = Some(ce);
        } else {
            let mut de = ce;
            for j in ce..c.len().min(ce + 4) {
                if matches!(c[j], '區' | '鄉' | '鎮' | '市') {
                    de = j + 1;
                    break;
                }
                if c[j].is_ascii_digit() || matches!(c[j], '路' | '街' | '段') {
                    break;
                }
            }
            if level == "district" {
                cut = Some(de);
            } else {
                let mut re = de;
                let mut j = de;
                while j < c.len() {
                    let ch = c[j];
                    if ch == '路' || ch == '街' || (ch == '道' && j > de) {
                        re = j + 1;
                        let mut k = re;
                        while k < c.len() && k < re + 3 && c[k] != '段' && !c[k].is_ascii_digit() && !matches!(c[k], '巷' | '弄' | '號') {
                            k += 1;
                        }
                        if k < c.len() && c[k] == '段' {
                            re = k + 1;
                        }
                        break;
                    }
                    if ch == '段' {
                        re = j + 1;
                        break;
                    }
                    if ch.is_ascii_digit() || ('０'..='９').contains(&ch) || matches!(ch, '巷' | '弄' | '號' | '樓') {
                        break;
                    }
                    j += 1;
                }
                cut = Some(re);
            }
        }
    }
    match cut {
        Some(k) if k >= c.len() => Ok(c.into_iter().collect()),
        Some(k) => {
            let mut out: String = c[..k].iter().collect();
            out.push_str("***");
            Ok(out)
        }
        None => Ok("***".to_string()),
    }
}

// ---------------------------------------------------------------- 5. email
pub fn mask_email(val: &str) -> String {
    let s = val.trim();
    if s.is_empty() {
        return String::new();
    }
    match s.rfind('@') {
        Some(at) if at > 0 => {
            let local: Vec<char> = s[..at].chars().collect();
            let keep = if local.len() >= 3 { 2 } else { 1 };
            let mut out: String = local[..keep.min(local.len())].iter().collect();
            out.push_str("***");
            out.push_str(&s[at..]);
            out
        }
        _ => {
            let c: Vec<char> = s.chars().collect();
            let keep = if c.len() >= 3 { 2 } else { 1.min(c.len()) };
            let mut out: String = c[..keep].iter().collect();
            out.push_str("***");
            out
        }
    }
}

// ---------------------------------------------------------------- helpers for digit strings
fn mask_digits_by_ordinal<F: Fn(usize, usize) -> bool>(s: &str, f: F, m: char) -> String {
    let total = s.chars().filter(|c| is_ascii_digit(halfwidth_digit(*c))).count();
    let mut k = 0;
    let mut out = String::new();
    for ch in s.chars() {
        if is_ascii_digit(halfwidth_digit(ch)) {
            out.push(if f(k, total) { m } else { ch });
            k += 1;
        } else {
            out.push(ch);
        }
    }
    out
}

// ---------------------------------------------------------------- 6. card
pub fn mask_card(val: &str) -> String {
    let s = val.trim();
    let total = s.chars().filter(|c| is_ascii_digit(halfwidth_digit(*c))).count();
    if total >= 13 {
        mask_digits_by_ordinal(s, |k, n| k >= 4 && k < n - 4, '*')
    } else if total > 4 {
        mask_digits_by_ordinal(s, |k, n| k < n - 4, '*')
    } else {
        mask_digits_by_ordinal(s, |_, _| true, '*')
    }
}

// ---------------------------------------------------------------- 7. bank account
pub fn mask_bank_account(val: &str) -> String {
    let s = val.trim();
    let mut prefix_digits = 0;
    if let Some(p) = s.find('-') {
        let first = &s[..p];
        if first.chars().count() == 3 && first.chars().all(is_ascii_digit) && s.matches('-').count() >= 2 {
            prefix_digits = 3;
        }
    }
    let total = s.chars().filter(|c| is_ascii_digit(*c)).count();
    let body = total - prefix_digits;
    mask_digits_by_ordinal(
        s,
        |k, _| {
            if k < prefix_digits {
                return false;
            }
            let j = k - prefix_digits;
            if body > 4 { j < body - 4 } else { true }
        },
        '*',
    )
}

// ---------------------------------------------------------------- 8. tw_plate
pub fn mask_tw_plate(val: &str) -> String {
    let s: String = val.trim().to_uppercase();
    let c: Vec<char> = s.chars().collect();
    let letters = c.iter().filter(|ch| ch.is_ascii_alphabetic()).count();
    let digits = c.iter().filter(|ch| ch.is_ascii_digit()).count();
    if letters == 0 || digits == 0 {
        let idx: Vec<usize> = c.iter().enumerate().filter(|(_, ch)| ch.is_ascii_alphanumeric()).map(|(i, _)| i).collect();
        let t = idx.len();
        let mut out = c.clone();
        for (k, &p) in idx.iter().enumerate() {
            if t <= 3 || (k >= 1 && k < t - 1) {
                out[p] = '*';
            }
        }
        return out.into_iter().collect();
    }
    let mut out = c.clone();
    let mut li = 0;
    let mut di = 0;
    for (i, &ch) in c.iter().enumerate() {
        if ch.is_ascii_alphabetic() {
            if letters == 1 || (li == letters - 1 && letters >= 2) {
                out[i] = '*';
            }
            li += 1;
        } else if ch.is_ascii_digit() {
            let keep_tail = if digits > 2 { 2 } else { 1 };
            if di < digits - keep_tail {
                out[i] = '*';
            }
            di += 1;
        }
    }
    out.into_iter().collect()
}

// ---------------------------------------------------------------- 9. tw_carrier
pub fn mask_tw_carrier(val: &str) -> String {
    let s: String = val.trim().to_uppercase();
    let c: Vec<char> = s.chars().collect();
    let n = c.len();
    if n == 8 && c[0] == '/' {
        return mask_positions(&c, |i| (3..6).contains(&i), '*');
    }
    if n == 0 {
        return String::new();
    }
    let start = if c[0] == '/' { 1 } else { 0 };
    if n - start > 4 {
        mask_positions(&c, |i| i >= start + 2 && i < n - 2, '*')
    } else {
        mask_positions(&c, |i| i >= start, '*')
    }
}

// ---------------------------------------------------------------- 10. tw_tax_id
pub fn mask_tw_tax_id(val: &str) -> String {
    let s = val.trim();
    let c: Vec<char> = s.chars().collect();
    if c.len() == 8 && c.iter().all(|&x| is_ascii_digit(x)) {
        return mask_positions(&c, |i| (2..6).contains(&i), '*');
    }
    if c.is_empty() {
        return String::new();
    }
    mask_digits_by_ordinal(s, |k, n| n <= 4 || k < n - 2, '*')
}

// ---------------------------------------------------------------- 11. pseudonym
pub fn pseudonym(val: &str, secret_key: &str, prefix: &str) -> R<String> {
    if secret_key.is_empty() {
        return err("secret_key must not be empty");
    }
    let mac = hmac_sha256(secret_key.as_bytes(), val.as_bytes());
    let h = hex(&mac);
    Ok(format!("{prefix}{}", &h[..16]))
}

// ---------------------------------------------------------------- 12. generalize_date
pub fn generalize_date(year: i32, month: u8, granularity: &str) -> R<(i32, u8)> {
    let g = granularity.trim().to_lowercase();
    match g.as_str() {
        "year" => Ok((year, 1)),
        "quarter" => Ok((year, ((month - 1) / 3) * 3 + 1)),
        "month" => Ok((year, month)),
        "decade" => Ok((year - year.rem_euclid(10), 1)),
        _ => err(format!("invalid granularity \"{granularity}\": must be 'year', 'quarter', 'month' or 'decade'")),
    }
}

// ---------------------------------------------------------------- 13. generalize_num
fn fmt_num(x: f64) -> String {
    let x = if x == 0.0 { 0.0 } else { x };
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

pub fn generalize_num(val: f64, bucket_size: f64) -> R<String> {
    if !bucket_size.is_finite() || bucket_size <= 0.0 {
        return err("bucket_size must be a finite number greater than 0");
    }
    if !val.is_finite() {
        return err("val must be a finite number");
    }
    let k = (val / bucket_size).floor();
    let lo = k * bucket_size;
    let hi = (k + 1.0) * bucket_size;
    if !lo.is_finite() || !hi.is_finite() {
        return err("bucket bounds overflow");
    }
    Ok(format!("[{},{})", fmt_num(lo), fmt_num(hi)))
}

// ---------------------------------------------------------------- 14. noise_num
fn u64_from(b: &[u8]) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[..8]);
    u64::from_be_bytes(a)
}

/// Deterministic keyed triangular noise in [-scale, +scale], derived from HMAC-SHA256(key, record_id).
pub fn noise_num(val: f64, scale: f64, secret_key: &str, record_id: &str) -> R<f64> {
    if !scale.is_finite() || scale < 0.0 {
        return err("scale must be a finite number greater than or equal to 0");
    }
    if secret_key.is_empty() {
        return err("secret_key must not be empty");
    }
    if !val.is_finite() {
        return err("val must be a finite number");
    }
    let mac = hmac_sha256(secret_key.as_bytes(), record_id.as_bytes());
    let denom = (1u64 << 53) as f64;
    let u1 = (u64_from(&mac[0..8]) >> 11) as f64 / denom;
    let u2 = (u64_from(&mac[8..16]) >> 11) as f64 / denom;
    let t = u1 + u2 - 1.0;
    Ok(val + t * scale)
}

// ---------------------------------------------------------------- 15. mask_jsonb
fn scalar_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn apply_rule(rule: &str, v: &Value, secret_key: Option<&str>, rules: &serde_json::Map<String, Value>, depth: usize) -> R<Value> {
    if depth > 100 {
        return err("JSONB nesting deeper than 100 levels is not supported");
    }
    if v.is_null() {
        return Ok(Value::Null);
    }
    let (name, _arg) = match rule.split_once(':') {
        Some((a, b)) => (a.trim(), Some(b.trim().to_string())),
        None => (rule.trim(), None),
    };
    if name == "redact" {
        return Ok(Value::String("***".to_string()));
    }
    if let Value::Array(items) = v {
        let mut out = Vec::with_capacity(items.len());
        for it in items {
            out.push(apply_rule(rule, it, secret_key, rules, depth + 1)?);
        }
        return Ok(Value::Array(out));
    }
    if v.is_object() {
        // rule attached to a container key: descend, applying key-based rules inside
        return walk(v, rules, secret_key, depth + 1);
    }
    apply_scalar(rule, v, secret_key)
}

fn apply_scalar(rule: &str, v: &Value, secret_key: Option<&str>) -> R<Value> {
    let (name, arg) = match rule.split_once(':') {
        Some((a, b)) => (a.trim(), Some(b.trim().to_string())),
        None => (rule.trim(), None),
    };
    let text = match scalar_text(v) {
        Some(t) => t,
        None => return Ok(v.clone()),
    };
    let out: String = match name {
        "tw_id" => mask_tw_id(&text),
        "tw_name" => mask_tw_name(&text),
        "tw_phone" => mask_tw_phone(&text),
        "tw_address" => mask_tw_address(&text, arg.as_deref().unwrap_or("district"))?,
        "email" => mask_email(&text),
        "card" => mask_card(&text),
        "bank_account" => mask_bank_account(&text),
        "tw_plate" => mask_tw_plate(&text),
        "tw_carrier" => mask_tw_carrier(&text),
        "tw_tax_id" => mask_tw_tax_id(&text),
        "pseudonym" => {
            let key = match secret_key {
                Some(k) if !k.is_empty() => k,
                _ => return err("rule 'pseudonym' requires a non-empty secret_key"),
            };
            pseudonym(&text, key, arg.as_deref().unwrap_or("PSEUDO_"))?
        }
        "generalize_num" => {
            let b: f64 = match arg.as_deref().map(|a| a.parse::<f64>()) {
                Some(Ok(b)) => b,
                _ => return err("rule 'generalize_num' requires a bucket size, e.g. 'generalize_num:10000'"),
            };
            let x: f64 = match text.parse::<f64>() {
                Ok(x) => x,
                Err(_) => return Ok(v.clone()),
            };
            generalize_num(x, b)?
        }
        _ => return err(format!("unknown mask rule \"{rule}\"")),
    };
    Ok(Value::String(out))
}

fn walk(v: &Value, rules: &serde_json::Map<String, Value>, secret_key: Option<&str>, depth: usize) -> R<Value> {
    if depth > 100 {
        return err("JSONB nesting deeper than 100 levels is not supported");
    }
    match v {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, val) in map {
                let newv = match rules.get(k) {
                    Some(Value::String(rule)) => apply_rule(rule, val, secret_key, rules, depth + 1)?,
                    Some(Value::Null) | None => walk(val, rules, secret_key, depth + 1)?,
                    Some(_) => return err(format!("rule for key \"{k}\" must be a string")),
                };
                out.insert(k.clone(), newv);
            }
            Ok(Value::Object(out))
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for it in items {
                out.push(walk(it, rules, secret_key, depth + 1)?);
            }
            Ok(Value::Array(out))
        }
        _ => Ok(v.clone()),
    }
}

pub fn mask_jsonb(doc: &Value, rules: &Value, secret_key: Option<&str>) -> R<Value> {
    let map = match rules {
        Value::Object(m) => m,
        _ => return err("rules must be a JSON object mapping key names to rule names"),
    };
    for (k, r) in map {
        match r {
            Value::String(_) | Value::Null => {}
            _ => return err(format!("rule for key \"{k}\" must be a string")),
        }
    }
    walk(doc, map, secret_key, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn t_tw_id() {
        assert_eq!(mask_tw_id("A123456789"), "A1******89");
        assert_eq!(mask_tw_id(" a123456789 "), "A1******89");
        assert_eq!(mask_tw_id("AB12345678"), "AB******78");
        assert_eq!(mask_tw_id("A812345678"), "A8******78");
        assert_eq!(mask_tw_id(""), "");
        assert_eq!(mask_tw_id("12345"), "***45");
        assert_eq!(mask_tw_id("1234"), "****");
    }

    #[test]
    fn t_tw_name() {
        assert_eq!(mask_tw_name("王明"), "王○");
        assert_eq!(mask_tw_name("張小明"), "張○明");
        assert_eq!(mask_tw_name("歐陽修"), "歐陽○");
        assert_eq!(mask_tw_name("歐陽小明"), "歐陽○明");
        assert_eq!(mask_tw_name("司徒小明"), "司徒○明");
        assert_eq!(mask_tw_name("范姜志明"), "范姜○明");
        assert_eq!(mask_tw_name("張簡美惠"), "張簡○惠");
        assert_eq!(mask_tw_name("諸葛孔明"), "諸葛○明");
        assert_eq!(mask_tw_name("陳美玲玲"), "陳○○玲");
        assert_eq!(mask_tw_name("歐陽"), "歐○");
        assert_eq!(mask_tw_name("王"), "○");
        assert_eq!(mask_tw_name("John Smith"), "J*** S****");
        assert_eq!(mask_tw_name("Mary-Jane Watson"), "M***-J*** W*****");
        assert_eq!(mask_tw_name(""), "");
    }

    #[test]
    fn t_tw_phone() {
        assert_eq!(mask_tw_phone("0912-345-678"), "0912-***-678");
        assert_eq!(mask_tw_phone("0912345678"), "0912***678");
        assert_eq!(mask_tw_phone("0912 345 678"), "0912 *** 678");
        assert_eq!(mask_tw_phone("+886-912-345-678"), "+886-912-***-678");
        assert_eq!(mask_tw_phone("+886912345678"), "+886912***678");
        assert_eq!(mask_tw_phone("02-2345-6789"), "02-****-6789");
        assert_eq!(mask_tw_phone("0223456789"), "02****6789");
        assert_eq!(mask_tw_phone("04-2234-5678"), "04-****-5678");
        assert_eq!(mask_tw_phone("037-123456"), "037-**3456");
        assert_eq!(mask_tw_phone("03-9123-4567"), "03-****-4567");
        assert_eq!(mask_tw_phone("０９１２３４５６７８"), "０９１２***６７８");
        assert_eq!(mask_tw_phone("02-2345-6789#123"), "02-****-6789#123");
        assert_eq!(mask_tw_phone(""), "");
    }

    #[test]
    fn t_tw_address() {
        let a = "台北市大安區忠孝東路四段100號5樓";
        assert_eq!(mask_tw_address(a, "district").unwrap(), "台北市大安區***");
        assert_eq!(mask_tw_address(a, "city").unwrap(), "台北市***");
        assert_eq!(mask_tw_address(a, "road").unwrap(), "台北市大安區忠孝東路四段***");
        assert_eq!(mask_tw_address("臺中市西屯區臺灣大道三段99號", "road").unwrap(), "臺中市西屯區臺灣大道三段***");
        assert_eq!(mask_tw_address("彰化縣員林市中山路一段1號", "district").unwrap(), "彰化縣員林市***");
        assert_eq!(mask_tw_address("新竹縣竹北市光明六路10號", "road").unwrap(), "新竹縣竹北市光明六路***");
        assert_eq!(mask_tw_address("106台北市大安區復興南路一段1號", "district").unwrap(), "106台北市大安區***");
        assert_eq!(mask_tw_address("花蓮縣吉安鄉中山路三段1號", "district").unwrap(), "花蓮縣吉安鄉***");
        assert_eq!(mask_tw_address("台北市", "district").unwrap(), "台北市");
        assert_eq!(mask_tw_address("某地不知名", "district").unwrap(), "***");
        assert_eq!(mask_tw_address("", "city").unwrap(), "");
        assert!(mask_tw_address(a, "street").is_err());
    }

    #[test]
    fn t_email_card_bank() {
        assert_eq!(mask_email("someone@example.com"), "so***@example.com");
        assert_eq!(mask_email("ab@example.com"), "a***@example.com");
        assert_eq!(mask_email("noatsign"), "no***");
        assert_eq!(mask_card("4111-1111-1111-1234"), "4111-****-****-1234");
        assert_eq!(mask_card("4111 1111 1111 1234"), "4111 **** **** 1234");
        assert_eq!(mask_card("4111111111111234"), "4111********1234");
        assert_eq!(mask_card("1234567890"), "******7890");
        assert_eq!(mask_bank_account("004-1234-5678-9012"), "004-****-****-9012");
        assert_eq!(mask_bank_account("12345678901234"), "**********1234");
        assert_eq!(mask_bank_account("123-456789"), "***-**6789");
    }

    #[test]
    fn t_plate_carrier_tax() {
        assert_eq!(mask_tw_plate("ABC-1234"), "AB*-**34");
        assert_eq!(mask_tw_plate("AB-1234"), "A*-**34");
        assert_eq!(mask_tw_plate("1234-AB"), "**34-A*");
        assert_eq!(mask_tw_plate("abc-1234"), "AB*-**34");
        assert_eq!(mask_tw_plate("ABC-123"), "AB*-*23");
        assert_eq!(mask_tw_carrier("/AB12+CD"), "/AB***CD");
        assert_eq!(mask_tw_carrier("/ab12+cd"), "/AB***CD");
        assert_eq!(mask_tw_tax_id("12345678"), "12****78");
        assert_eq!(mask_tw_tax_id("1234567"), "*****67");
    }

    #[test]
    fn t_pseudonym() {
        let a = pseudonym("SYNTH-0001", "k", "PSEUDO_").unwrap();
        assert!(a.starts_with("PSEUDO_"));
        assert_eq!(a.len(), 7 + 16);
        assert_eq!(a, pseudonym("SYNTH-0001", "k", "PSEUDO_").unwrap());
        assert_ne!(a, pseudonym("SYNTH-0001", "k2", "PSEUDO_").unwrap());
        let expect = format!("PSEUDO_{}", &hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?"))[..16]);
        assert_eq!(pseudonym("what do ya want for nothing?", "Jefe", "PSEUDO_").unwrap(), expect);
        assert_eq!(&expect[7..], "5bdcc146bf60754e");
        assert!(pseudonym("x", "", "P").is_err());
    }

    #[test]
    fn t_generalize() {
        assert_eq!(generalize_date(2026, 12, "month").unwrap(), (2026, 12));
        assert_eq!(generalize_date(2026, 12, "quarter").unwrap(), (2026, 10));
        assert_eq!(generalize_date(2026, 3, "quarter").unwrap(), (2026, 1));
        assert_eq!(generalize_date(2026, 5, "year").unwrap(), (2026, 1));
        assert_eq!(generalize_date(2026, 5, "decade").unwrap(), (2020, 1));
        assert_eq!(generalize_date(-5, 5, "decade").unwrap(), (-10, 1));
        assert!(generalize_date(2026, 5, "week").is_err());
        assert_eq!(generalize_num(65432.0, 10000.0).unwrap(), "[60000,70000)");
        assert_eq!(generalize_num(70000.0, 10000.0).unwrap(), "[70000,80000)");
        assert_eq!(generalize_num(-1500.0, 1000.0).unwrap(), "[-2000,-1000)");
        assert_eq!(generalize_num(1.3, 0.5).unwrap(), "[1,1.5)");
        assert!(generalize_num(1.0, 0.0).is_err());
        assert!(generalize_num(1.0, -3.0).is_err());
    }

    #[test]
    fn t_noise() {
        let a = noise_num(50000.0, 1000.0, "k", "R1").unwrap();
        assert_eq!(a, noise_num(50000.0, 1000.0, "k", "R1").unwrap());
        assert!((a - 50000.0).abs() <= 1000.0);
        assert_ne!(a, noise_num(50000.0, 1000.0, "k", "R2").unwrap());
        assert_eq!(noise_num(50000.0, 0.0, "k", "R1").unwrap(), 50000.0);
        assert!(noise_num(1.0, -1.0, "k", "R1").is_err());
        assert!(noise_num(1.0, 1.0, "", "R1").is_err());
    }

    #[test]
    fn t_jsonb() {
        let doc = json!({
            "name": "歐陽小明",
            "phone": "0912-345-678",
            "id": "SYNTH-0001",
            "address": "台北市大安區忠孝東路四段100號",
            "drop_me": "secret",
            "other": 42,
            "contacts": [
                {"name": "張小明", "email": "ming@example.com", "note": {"phone": "02-2345-6789"}},
                {"name": "John Smith"}
            ],
            "tags": ["a", "b"]
        });
        let rules = json!({"name":"tw_name","phone":"tw_phone","id":"pseudonym","address":"tw_address:road","drop_me":"redact","email":"email"});
        let out = mask_jsonb(&doc, &rules, Some("k")).unwrap();
        assert_eq!(out["name"], "歐陽○明");
        assert_eq!(out["phone"], "0912-***-678");
        assert!(out["id"].as_str().unwrap().starts_with("PSEUDO_"));
        assert_eq!(out["address"], "台北市大安區忠孝東路四段***");
        assert_eq!(out["drop_me"], "***");
        assert_eq!(out["other"], 42);
        assert_eq!(out["contacts"][0]["name"], "張○明");
        assert_eq!(out["contacts"][0]["email"], "mi***@example.com");
        assert_eq!(out["contacts"][0]["note"]["phone"], "02-****-6789");
        assert_eq!(out["contacts"][1]["name"], "J*** S****");
        assert_eq!(out["tags"], json!(["a", "b"]));
        assert!(mask_jsonb(&doc, &rules, None).is_err());
        assert!(mask_jsonb(&doc, &json!({"name": "no_such_rule"}), None).is_err());
        assert!(mask_jsonb(&doc, &json!([]), None).is_err());
        let arr = json!([{"name": "王明"}, {"name": "范姜志明"}]);
        assert_eq!(mask_jsonb(&arr, &json!({"name":"tw_name"}), None).unwrap(), json!([{"name": "王○"}, {"name": "范姜○明"}]));
        // rule on a container key descends into it
        let nested = json!({"contacts": {"name": "張小明", "x": 1}});
        assert_eq!(mask_jsonb(&nested, &json!({"contacts": "redact"}), None).unwrap()["contacts"], "***");
        assert_eq!(mask_jsonb(&nested, &json!({"name": "tw_name"}), None).unwrap()["contacts"]["name"], "張○明");
    }
}
