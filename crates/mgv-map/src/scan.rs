//! What a script's text says about jumps: whether it calls a function that
//! moves a creature to another place, and the string literals it holds. A
//! scan of the text, not a compile (docs/module-map-proposal.md §1.3): a tag
//! built at run time, a jump in an include or a conversation, and a choice
//! between two tags are out of its reach.

/// The functions that move a creature to an object or a location, or to
/// another module.
const JUMPS: [&str; 5] = [
    "ActionJumpToObject",
    "ActionJumpToLocation",
    "JumpToObject",
    "JumpToLocation",
    "StartNewModule",
];

/// The longest tag the game keeps.
const TAG_MAX: usize = 32;

/// A script's text as the map reads it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Scanned {
    /// It calls one of the jump functions.
    pub jumps: bool,
    /// The module a `StartNewModule` call names (empty: a name the text
    /// does not give as a string).
    pub leaves_module: Option<String>,
    /// Its string literals of a tag's length, in the order of the text,
    /// each once.
    pub strings: Vec<String>,
}

/// Scans NWScript source: comments are skipped, and a string's text is
/// taken with its escapes as written.
pub fn scan(text: &str) -> Scanned {
    let b = text.as_bytes();
    let mut out = Scanned::default();
    // The last identifier read, for `StartNewModule("...")`.
    let mut last_ident: &str = "";
    let mut awaiting_module = false;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            i += 2;
            while i < b.len() && !(b[i] == b'*' && b.get(i + 1) == Some(&b'/')) {
                i += 1;
            }
            i += 2;
        } else if c == b'"' {
            let start = i + 1;
            i = start;
            while i < b.len() && b[i] != b'"' && b[i] != b'\n' {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            let s = &text[start..i.min(b.len())];
            if awaiting_module {
                out.leaves_module = Some(s.to_string());
                awaiting_module = false;
            }
            if !s.is_empty() && s.len() <= TAG_MAX && !out.strings.iter().any(|t| t == s) {
                out.strings.push(s.to_string());
            }
            i += 1;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            last_ident = &text[start..i];
            if JUMPS.contains(&last_ident) {
                out.jumps = true;
            }
            if last_ident == "StartNewModule" && out.leaves_module.is_none() {
                out.leaves_module = Some(String::new());
            }
        } else {
            if c == b'(' && last_ident == "StartNewModule" {
                awaiting_module = true;
            } else if !c.is_ascii_whitespace() {
                awaiting_module = false;
            }
            if !c.is_ascii_whitespace() {
                last_ident = "";
            }
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_and_its_strings_are_found() {
        let s = scan(
            r#"void main() {
    object o = GetObjectByTag("WP_INN_IN"); // "WP_COMMENTED"
    /* JumpToObject("WP_BLOCK") */
    AssignCommand(GetClickingObject(), ActionJumpToObject(o));
    SpeakString("WP_INN_IN");
}"#,
        );
        assert!(s.jumps);
        assert_eq!(s.strings, ["WP_INN_IN"]);
        assert_eq!(s.leaves_module, None);
    }

    #[test]
    fn a_script_without_a_jump_says_so() {
        let s = scan(
            r#"void main() { // ActionJumpToObject
    SetLocalInt(OBJECT_SELF, "MyJumpToObject", 1); }"#,
        );
        assert!(!s.jumps, "a comment and a longer name are no jump");
    }

    #[test]
    fn start_new_module_names_the_module() {
        let s = scan(r#"void main() { StartNewModule ( "Chapter3" ); }"#);
        assert!(s.jumps);
        assert_eq!(s.leaves_module.as_deref(), Some("Chapter3"));
        let s = scan(r#"void main() { StartNewModule(GetLocalString(OBJECT_SELF, "next")); }"#);
        assert_eq!(s.leaves_module.as_deref(), Some(""), "a name the text does not give");
    }

    #[test]
    fn broken_text_does_not_panic() {
        for t in ["\"", "/*", "a\"\\", "StartNewModule(\"", "\u{e9}\"\u{e9}\u{e9}\""] {
            let _ = scan(t);
        }
        let long = "x".repeat(40);
        assert!(scan(&format!("\"{long}\"")).strings.is_empty(), "longer than a tag");
    }
}
