//! Tiny parser for Valve's text KeyValues format (`libraryfolders.vdf`, `appmanifest_*.acf`).

use std::path::PathBuf;

/// A parsed value: a string or an ordered object.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Obj(Vec<(String, Value)>),
}

impl Value {
    /// Child with `key` (case-insensitive), for objects.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(v) => v
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Value::Str(_) => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            Value::Obj(_) => None,
        }
    }
}

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Open,
    Close,
}

fn tokenize(text: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            c if c.is_whitespace() => {}
            '/' if it.peek() == Some(&'/') => {
                for c in it.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '"' => {
                let mut s = String::new();
                loop {
                    match it.next().ok_or("unterminated string")? {
                        '"' => break,
                        '\\' => match it.next().ok_or("unterminated escape")? {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            other => s.push(other),
                        },
                        c => s.push(c),
                    }
                }
                out.push(Tok::Str(s));
            }
            c => {
                let mut s = c.to_string();
                while let Some(&n) = it.peek() {
                    if n.is_whitespace() || n == '{' || n == '}' || n == '"' {
                        break;
                    }
                    s.push(n);
                    it.next();
                }
                out.push(Tok::Str(s));
            }
        }
    }
    Ok(out)
}

fn parse_obj(toks: &[Tok], pos: &mut usize, nested: bool) -> Result<Vec<(String, Value)>, String> {
    let mut out = Vec::new();
    while *pos < toks.len() {
        match &toks[*pos] {
            Tok::Close => {
                *pos += 1;
                return if nested {
                    Ok(out)
                } else {
                    Err("unexpected '}'".into())
                };
            }
            Tok::Open => return Err("unexpected '{'".into()),
            Tok::Str(k) => {
                *pos += 1;
                match toks.get(*pos) {
                    Some(Tok::Str(v)) => {
                        out.push((k.clone(), Value::Str(v.clone())));
                        *pos += 1;
                    }
                    Some(Tok::Open) => {
                        *pos += 1;
                        out.push((k.clone(), Value::Obj(parse_obj(toks, pos, true)?)));
                    }
                    _ => return Err(format!("key {k:?} has no value")),
                }
            }
        }
    }
    if nested {
        Err("missing '}'".into())
    } else {
        Ok(out)
    }
}

/// Parse a whole document into its top-level object.
pub fn parse(text: &str) -> Result<Value, String> {
    let toks = tokenize(text)?;
    let mut pos = 0;
    Ok(Value::Obj(parse_obj(&toks, &mut pos, false)?))
}

/// Library paths listed in `libraryfolders.vdf` (new object format and old `"1" "path"` format).
pub fn library_paths(text: &str) -> Result<Vec<PathBuf>, String> {
    let doc = parse(text)?;
    let Some(Value::Obj(entries)) = doc.get("libraryfolders") else {
        return Ok(vec![]);
    };
    Ok(entries
        .iter()
        .filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|(_, v)| match v {
            Value::Str(s) => Some(PathBuf::from(s)),
            Value::Obj(_) => v.get("path").and_then(Value::as_str).map(PathBuf::from),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/home/u/.local/share/Steam"
		"label"		""
		"apps"
		{
			"228980"		"123"
		}
	}
	// a comment
	"1"
	{
		"path"		"/mnt/games/SteamLibrary"
	}
}
"#;

    #[test]
    fn multiple_libraries() {
        let p = library_paths(FIXTURE).unwrap();
        assert_eq!(
            p,
            [
                PathBuf::from("/home/u/.local/share/Steam"),
                PathBuf::from("/mnt/games/SteamLibrary")
            ]
        );
    }

    #[test]
    fn old_format_and_errors() {
        let old =
            "\"LibraryFolders\"\n{\n\"TimeNextStatsReport\" \"1\"\n\"1\" \"D:\\\\Steam\"\n}\n";
        assert_eq!(library_paths(old).unwrap(), [PathBuf::from("D:\\Steam")]);
        assert!(parse("\"a\" {").is_err());
    }
}
