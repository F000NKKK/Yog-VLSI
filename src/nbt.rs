//! The mod's data in item / block-entity NBT: one SNBT string tag holding
//! it as Yog Data — binary, base64, deflated first when it's long.
//!
//! The loader hands NBT around as SNBT text; only that tag needs
//! (un)escaping — no general SNBT parser.

use base64::Engine as _;
use yog_api::Schema;

/// Longer than this (bytes), a value is deflated: an NBT string holds at most 64 KiB.
const PACK_OVER: usize = 20_000;
/// What a deflated value starts with.
pub(crate) const PACKED: &str = "z:";
/// How hard it's deflated.
const DEFLATE_LEVEL: u8 = 9;
const BASE64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// `{<tag>:"<value as Yog Data>"}`.
pub fn wrap_data<T: Schema>(tag: &str, value: &T) -> String {
    let bytes = yog_api::yog_data::to_bytes(value);
    let text = if bytes.len() > PACK_OVER {
        let packed = miniz_oxide::deflate::compress_to_vec(&bytes, DEFLATE_LEVEL);
        format!("{PACKED}{}", BASE64.encode(packed))
    } else {
        BASE64.encode(bytes)
    };
    wrap(tag, &text)
}

/// The value [`wrap_data`] put under `tag` in `snbt`, if it's there and reads as `T`.
pub fn read_data<T: Schema>(snbt: &str, tag: &str) -> Option<T> {
    let text = read(snbt, tag)?;
    let bytes = match text.strip_prefix(PACKED) {
        Some(packed) => {
            miniz_oxide::inflate::decompress_to_vec(&BASE64.decode(packed).ok()?).ok()?
        }
        None => BASE64.decode(&text).ok()?,
    };
    yog_api::yog_data::read_bytes(&bytes).ok()
}

/// `{<tag>:"<escaped value>"}`.
pub fn wrap(tag: &str, value: &str) -> String {
    let mut out = String::with_capacity(value.len() + tag.len() + 6);
    out.push('{');
    out.push_str(tag);
    out.push_str(":\"");
    for c in value.chars() {
        if matches!(c, '\\' | '"') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push_str("\"}");
    out
}

/// The unescaped string value of `tag` in `snbt`, if it's there as a
/// quoted string — double or single quotes: Minecraft prints a string that
/// holds `"` in single quotes. The key may be quoted, the colon followed by
/// a space.
pub fn read(snbt: &str, tag: &str) -> Option<String> {
    let mut rest = snbt;
    loop {
        let at = rest.find(tag)?;
        let before = rest[..at].chars().next_back();
        let after = rest[at + tag.len()..].trim_start_matches('"').trim_start();
        rest = &rest[at + tag.len()..];
        // A key starts after `{`, `,`, whitespace or its opening quote.
        if !matches!(before, None | Some('{' | ',' | ' ' | '"')) {
            continue;
        }
        let Some(value) = after.strip_prefix(':') else {
            continue;
        };
        let value = value.trim_start();
        let Some(quote) = value.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            continue;
        };
        return unescape_until(&value[1..], quote);
    }
}

fn unescape_until(s: &str, quote: char) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next()?),
            c if c == quote => return Some(out),
            c => out.push(c),
        }
    }
    None
}

/// Where the value of top-level key `key` of compound `snbt` is (any
/// value: a list, a compound, a number…), skipping nested ones and strings.
pub fn top_value(snbt: &str, key: &str) -> Option<std::ops::Range<usize>> {
    // Native Yog Script arrays have checked signed 32-bit lengths. The
    // Minecraft entity snapshot is far smaller, but reject overflow safely.
    i32::try_from(snbt.len()).ok()?;
    let mut scanner = yog_script_native::YsSnbtTopValue::new();
    let bytes = snbt.as_bytes();
    loop {
        let key_span = scanner.ys_Scan(bytes, false);
        if key_span < 0 {
            return None;
        }
        if snbt
            .get(decode_span(key_span))
            .is_some_and(|candidate| candidate.trim().trim_matches('"') == key)
        {
            let value = scanner.ys_Scan(bytes, true);
            return (value >= 0).then(|| decode_span(value));
        }
    }
}

fn decode_span(span: i64) -> std::ops::Range<usize> {
    ((span as u64 >> 32) as usize)..((span as u32) as usize)
}

/// `snbt` with top-level key `key` set to `value` (added if it isn't there).
pub fn with_top_value(snbt: &str, key: &str, value: &str) -> String {
    match top_value(snbt, key) {
        Some(r) => format!("{}{value}{}", &snbt[..r.start], &snbt[r.end..]),
        None => match snbt.trim_end().strip_suffix('}') {
            Some(body) if body.trim() == "{" => format!("{{{key}:{value}}}"),
            Some(body) => format!("{body},{key}:{value}}}"),
            None => format!("{{{key}:{value}}}"),
        },
    }
}

#[cfg(test)]
#[path = "Nbt/Tests/top_value.rs"]
mod top_value_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_replaces_a_top_level_value() {
        let snbt = r#"{Air:300s,Inventory:[{Slot:0b,components:{"minecraft:custom_name":'"a,b]"'},id:"minecraft:stone"}],Pos:[1.0d,2.0d,3.0d]}"#;
        let r = top_value(snbt, "Inventory").unwrap();
        assert!(snbt[r.clone()].starts_with("[{Slot:0b") && snbt[r].ends_with("}]"));
        assert_eq!(&snbt[top_value(snbt, "Air").unwrap()], "300s");
        assert_eq!(top_value(snbt, "Slot"), None, "not a top-level key");
        let out = with_top_value(snbt, "Inventory", "[]");
        assert_eq!(out, "{Air:300s,Inventory:[],Pos:[1.0d,2.0d,3.0d]}");
        assert_eq!(with_top_value("{}", "Inventory", "[]"), "{Inventory:[]}");
        assert_eq!(
            with_top_value("{A:1}", "Inventory", "[]"),
            "{A:1,Inventory:[]}"
        );
    }

    #[test]
    fn round_trips_data_short_and_long() {
        let short = vec!["a \"q\" \\ b".to_owned()];
        assert_eq!(
            read_data::<Vec<String>>(&wrap_data("Tag", &short), "Tag"),
            Some(short)
        );
        let long: Vec<String> = (0..5000).map(|i| format!("wire {i}")).collect();
        let snbt = wrap_data("Tag", &long);
        assert!(snbt.contains(PACKED));
        assert_eq!(read_data::<Vec<String>>(&snbt, "Tag"), Some(long));
    }

    #[test]
    fn reads_loader_spellings() {
        assert_eq!(
            read(r#"{Other:1b,Tag: "x\"y"}"#, "Tag").as_deref(),
            Some("x\"y")
        );
        assert_eq!(read(r#"{"Tag":"v"}"#, "Tag").as_deref(), Some("v"));
        assert_eq!(read(r#"{NotTag:"a",Tag:"b"}"#, "Tag").as_deref(), Some("b"));
        assert_eq!(read("{}", "Tag"), None);
        // How Minecraft prints a string holding double quotes.
        assert_eq!(
            read(r#"{Tag:'{"name":"it\'s"}'}"#, "Tag").as_deref(),
            Some(r#"{"name":"it's"}"#)
        );
        assert_eq!(read(r#"{Tag:"unterminated}"#, "Tag"), None);
    }
}
