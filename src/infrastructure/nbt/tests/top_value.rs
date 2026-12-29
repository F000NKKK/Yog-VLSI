//! Differential oracle retained only for migration regressions.
use super::top_value;

fn historical_top_value(snbt: &str, key: &str) -> Option<std::ops::Range<usize>> {
    let b = snbt.as_bytes();
    let (mut depth, mut i) = (0usize, 0usize);
    let mut key_start: Option<usize> = None;
    let mut value: Option<usize> = None;
    while i < b.len() {
        let c = b[i];
        match c {
            b'"' | b'\'' => {
                // A string: to its closing quote.
                i += 1;
                while i < b.len() && b[i] != c {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'{' | b'[' => {
                depth += 1;
                if depth == 1 {
                    key_start = Some(i + 1);
                }
            }
            b'}' | b']' => {
                if depth == 1
                    && let Some(v) = value
                {
                    return Some(v..i);
                }
                depth = depth.saturating_sub(1);
            }
            b',' if depth == 1 => {
                if let Some(v) = value {
                    return Some(v..i);
                }
                key_start = Some(i + 1);
            }
            b':' if depth == 1 && value.is_none() => {
                if let Some(k) = key_start.take()
                    && snbt[k..i].trim().trim_matches('"') == key
                {
                    value = Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[test]
fn native_snbt_top_value_matches_previous_scanner() {
    let keys = ["Inventory", "Name", "x", "玩家🌍", "", "absent"];
    let values = [
        "[]",
        "{}",
        "[I;1,2,3]",
        "3.0d",
        "'a,b]\\'x'",
        "\"a,}\\\"b\"",
        "{Inventory:[{id:stone}],x:3}",
        "\"玩家🌍\"",
    ];
    let mut cases = 0;
    for first in keys {
        for second in keys {
            for left in values {
                for right in values {
                    let text = format!("{{\"{first}\":{left},\u{2003}\"{second}\" :{right}}}");
                    for key in keys {
                        assert_eq!(
                            top_value(&text, key),
                            historical_top_value(&text, key),
                            "{text} {key}"
                        );
                        cases += 1;
                    }
                }
            }
        }
    }
    for text in [
        "",
        "{",
        "{Inventory:[",
        "{Inventory:'abc\\",
        "{Inventory:\"x",
        "{Inventory:",
        "{Inventory:}",
        "{Inventory:1,",
        "{\"inventory\":[]}",
        "{Name:'Inventory:3',Inventory:[]}",
        "{nested:{Inventory:[]}}",
        "}}{{Inventory:[]}",
        "{Inventory:[],Inventory:[1]}",
    ] {
        for key in keys {
            assert_eq!(
                top_value(text, key),
                historical_top_value(text, key),
                "{text} {key}"
            );
            cases += 1;
        }
    }
    println!("PASS {cases} exact historical SNBT spans");
}
