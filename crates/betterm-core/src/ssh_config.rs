//! The OpenSSH client config format, the subset that the import reads. This module does no file I/O.
//!
//! Read: `Host` with its patterns, and `HostName`, `Port`, `User` and `IdentityFile` inside it. `Include` and
//! `Match` are recorded as unsupported, and the options of a `Match` block are ignored. The file is not followed.
//!
//! The rules follow OpenSSH. Keywords are case-insensitive, and `=` may sit between a keyword and its value. A
//! `#` that starts an unquoted word begins a comment. Options before the first `Host` line apply to every host. For
//! a host, the first value of each keyword wins, in file order, except `IdentityFile`, which collects every value.
//! A host pattern with `*` or `?` matches by glob, is never an alias, and a pattern with `!` in front excludes.

/// A problem that stops the parse. It carries no text from the file, so it names no host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParseError {
    /// A `Port` value is not a number from 1 to 65535.
    InvalidPort,
}

/// A directive that the parser recognizes and does not support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unsupported {
    /// An `Include` line. The included file is not read.
    Include,
    /// A `Match` line. Its block is ignored.
    Match,
}

/// One option that the parser keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Setting {
    HostName(String),
    Port(u16),
    User(String),
    IdentityFile(String),
}

/// Which hosts a block applies to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Scope {
    /// Options before the first `Host` line. They apply to every host.
    Global,
    /// A `Host` line, with its patterns as written.
    Hosts(Vec<String>),
    /// A `Match` block. The parser never applies it.
    Match,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Block {
    scope: Scope,
    settings: Vec<Setting>,
}

/// A parsed config file. It knows the concrete aliases, which are the `Host` patterns with no wildcard and no
/// negation, and it resolves the options of any host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConfigFile {
    blocks: Vec<Block>,
    aliases: Vec<String>,
    unsupported: Vec<Unsupported>,
}

/// The options that apply to one host, after the first-value rule.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Effective {
    /// The host name, with `%h` replaced by the alias, or `None` when no block sets one.
    pub(crate) hostname: Option<String>,
    /// The TCP port, or `None` when no block sets one.
    pub(crate) port: Option<u16>,
    /// The user name, or `None` when no block sets one.
    pub(crate) user: Option<String>,
    /// Every `IdentityFile` value, in file order, as written.
    pub(crate) identity_files: Vec<String>,
}

/// Parses the text of a config file.
///
/// # Errors
///
/// Returns [`ParseError::InvalidPort`] when a `Port` line has a value that is not 1 to 65535.
pub(crate) fn parse(text: &str) -> Result<ConfigFile, ParseError> {
    let mut file = ConfigFile {
        blocks: vec![Block {
            scope: Scope::Global,
            settings: Vec::new(),
        }],
        aliases: Vec::new(),
        unsupported: Vec::new(),
    };

    for line in text.lines() {
        let Some((keyword, rest)) = split_keyword(line) else {
            continue;
        };
        match keyword.to_ascii_lowercase().as_str() {
            "host" => {
                let patterns = split_args(rest);
                for alias in concrete_aliases(&patterns) {
                    if !file
                        .aliases
                        .iter()
                        .any(|known| known.eq_ignore_ascii_case(alias))
                    {
                        file.aliases.push(alias.to_owned());
                    }
                }
                file.blocks.push(Block {
                    scope: Scope::Hosts(patterns),
                    settings: Vec::new(),
                });
            }
            "match" => {
                note(&mut file.unsupported, Unsupported::Match);
                file.blocks.push(Block {
                    scope: Scope::Match,
                    settings: Vec::new(),
                });
            }
            "include" => note(&mut file.unsupported, Unsupported::Include),
            "hostname" => {
                if let Some(value) = first_arg(rest) {
                    current(&mut file).settings.push(Setting::HostName(value));
                }
            }
            "port" => {
                if let Some(value) = first_arg(rest) {
                    let port = parse_port(&value)?;
                    current(&mut file).settings.push(Setting::Port(port));
                }
            }
            "user" => {
                if let Some(value) = first_arg(rest) {
                    current(&mut file).settings.push(Setting::User(value));
                }
            }
            "identityfile" => {
                if let Some(value) = first_arg(rest) {
                    current(&mut file)
                        .settings
                        .push(Setting::IdentityFile(value));
                }
            }
            _ => {}
        }
    }
    Ok(file)
}

impl ConfigFile {
    /// The concrete aliases, in the order they first appear. Each is listed once, ignoring case.
    pub(crate) fn aliases(&self) -> &[String] {
        &self.aliases
    }

    /// The unsupported directives that appear, each once, in the order they first appear.
    pub(crate) fn unsupported(&self) -> &[Unsupported] {
        &self.unsupported
    }

    /// The options that apply to `alias`. Each block that matches the alias is read in file order, and the first
    /// value of each keyword is kept. `Match` blocks never apply.
    pub(crate) fn effective(&self, alias: &str) -> Effective {
        let mut effective = Effective::default();
        for block in &self.blocks {
            if !block.applies_to(alias) {
                continue;
            }
            for setting in &block.settings {
                match setting {
                    Setting::HostName(value) => {
                        if effective.hostname.is_none() {
                            effective.hostname = Some(expand_tokens(value, alias));
                        }
                    }
                    Setting::Port(port) => {
                        if effective.port.is_none() {
                            effective.port = Some(*port);
                        }
                    }
                    Setting::User(user) => {
                        if effective.user.is_none() {
                            effective.user = Some(user.clone());
                        }
                    }
                    Setting::IdentityFile(path) => effective.identity_files.push(path.clone()),
                }
            }
        }
        effective
    }
}

impl Block {
    fn applies_to(&self, alias: &str) -> bool {
        match &self.scope {
            Scope::Global => true,
            Scope::Hosts(patterns) => host_matches(patterns, alias),
            Scope::Match => false,
        }
    }
}

/// The block that new settings go into: the last `Host`, `Match` or the global block.
fn current(file: &mut ConfigFile) -> &mut Block {
    // The file always starts with the global block, so the list is never empty.
    let last = file.blocks.len() - 1;
    &mut file.blocks[last]
}

/// Adds an unsupported directive once.
fn note(list: &mut Vec<Unsupported>, item: Unsupported) {
    if !list.contains(&item) {
        list.push(item);
    }
}

/// Splits a line into its keyword and the text after it. A blank line and a comment line give `None`.
fn split_keyword(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start_matches([' ', '\t']);
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let end = line
        .find(|c: char| c.is_whitespace() || c == '=')
        .unwrap_or(line.len());
    let keyword = &line[..end];
    let rest = line[end..].trim_start_matches([' ', '\t']);
    let rest = rest
        .strip_prefix('=')
        .unwrap_or(rest)
        .trim_start_matches([' ', '\t']);
    Some((keyword, rest))
}

/// Splits the arguments of a line. A word in double quotes keeps its spaces, and the quotes are removed. An
/// unquoted `#` at the start of a word ends the line.
fn split_args(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut chars = text.chars().peekable();
    loop {
        while matches!(chars.peek(), Some(' ' | '\t')) {
            chars.next();
        }
        match chars.peek() {
            None | Some('#') => break,
            Some('"') => {
                chars.next();
                let mut arg = String::new();
                for c in chars.by_ref() {
                    if c == '"' {
                        break;
                    }
                    arg.push(c);
                }
                args.push(arg);
            }
            Some(_) => {
                let mut arg = String::new();
                while let Some(&c) = chars.peek() {
                    if c == ' ' || c == '\t' {
                        break;
                    }
                    arg.push(c);
                    chars.next();
                }
                args.push(arg);
            }
        }
    }
    args
}

/// The first argument of a line, when it is not empty.
fn first_arg(text: &str) -> Option<String> {
    split_args(text).into_iter().find(|arg| !arg.is_empty())
}

/// Reads a `Port` value. It must be a number from 1 to 65535.
fn parse_port(value: &str) -> Result<u16, ParseError> {
    value
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0)
        .ok_or(ParseError::InvalidPort)
}

/// The patterns that name a single host: no wildcard and no negation.
fn concrete_aliases(patterns: &[String]) -> impl Iterator<Item = &str> {
    patterns
        .iter()
        .filter(|pattern| !pattern.is_empty() && !pattern.starts_with('!'))
        .filter(|pattern| !pattern.contains(['*', '?']))
        .map(String::as_str)
}

/// Whether a `Host` line applies to `alias`. A negated pattern that matches excludes the host. Otherwise at least
/// one positive pattern must match.
fn host_matches(patterns: &[String], alias: &str) -> bool {
    let mut positive = false;
    for pattern in patterns {
        match pattern.strip_prefix('!') {
            Some(negated) => {
                if glob_matches(negated, alias) {
                    return false;
                }
            }
            None => positive |= glob_matches(pattern, alias),
        }
    }
    positive
}

/// Matches `text` against a glob, where `*` takes any run of characters and `?` takes one. The match ignores ASCII
/// case, as host names do.
fn glob_matches(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let text: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let (mut p, mut t) = (0, 0);
    // The last `*` seen, and the text position it has consumed up to.
    let mut star: Option<usize> = None;
    let mut mark = 0;
    while t < text.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            mark = t;
            p += 1;
        } else if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if let Some(star_at) = star {
            // Let the last `*` take one more character, and try again from there.
            p = star_at + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

/// Replaces `%h` with the alias and `%%` with `%`. Other `%` sequences are kept as written.
fn expand_tokens(value: &str, alias: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('h') => out.push_str(alias),
            Some('%') => out.push('%'),
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effective(text: &str, alias: &str) -> Effective {
        parse(text).expect("the fixture parses").effective(alias)
    }

    #[test]
    fn a_concrete_host_takes_its_host_name_port_and_user() {
        let text = "\
Host web
  HostName web.example.test
  Port 2200
  User deploy
";
        let file = parse(text).expect("parses");
        assert_eq!(file.aliases(), ["web".to_owned()]);
        assert_eq!(
            file.effective("web"),
            Effective {
                hostname: Some("web.example.test".to_owned()),
                port: Some(2200),
                user: Some("deploy".to_owned()),
                identity_files: Vec::new(),
            }
        );
    }

    #[test]
    fn wildcard_and_negated_patterns_are_not_aliases() {
        let text = "Host *.internal web? !skip *\n  User ops\n";
        let file = parse(text).expect("parses");
        assert!(file.aliases().is_empty());
        assert!(parse("Host !only\n").expect("parses").aliases().is_empty());
    }

    #[test]
    fn options_of_a_wildcard_block_apply_to_a_concrete_alias() {
        let text = "\
Host *
  User everyone
Host web
  User specific
";
        // The wildcard block comes first, so its user wins, as it does in OpenSSH.
        assert_eq!(effective(text, "web").user.as_deref(), Some("everyone"));
        let later = "Host web\n  User specific\nHost *\n  User everyone\n  Port 2022\n";
        let result = effective(later, "web");
        assert_eq!(result.user.as_deref(), Some("specific"));
        assert_eq!(result.port, Some(2022));
    }

    #[test]
    fn options_before_any_host_line_apply_to_every_host() {
        let text = "User global\nHost web\n  HostName real.example.test\n";
        let result = effective(text, "web");
        assert_eq!(result.user.as_deref(), Some("global"));
        assert_eq!(result.hostname.as_deref(), Some("real.example.test"));
        assert_eq!(effective(text, "other").user.as_deref(), Some("global"));
    }

    #[test]
    fn the_first_value_wins_and_identity_files_accumulate() {
        let text = "\
Host web
  User first
  IdentityFile ~/.ssh/one
Host web
  User second
  IdentityFile ~/.ssh/two
";
        let result = effective(text, "web");
        assert_eq!(result.user.as_deref(), Some("first"));
        assert_eq!(
            result.identity_files,
            vec!["~/.ssh/one".to_owned(), "~/.ssh/two".to_owned()]
        );
    }

    #[test]
    fn a_negated_pattern_excludes_a_host_from_a_wildcard_block() {
        let text = "Host * !db\n  User shared\nHost db web\n  Port 2200\n";
        let db = effective(text, "db");
        assert_eq!(db.user, None);
        assert_eq!(db.port, Some(2200));
        assert_eq!(effective(text, "web").user.as_deref(), Some("shared"));
    }

    #[test]
    fn keywords_are_case_insensitive_and_accept_an_equals_sign() {
        let text = "host=web\nHOSTNAME = 10.0.0.5\nPort=2200\nuser   ops\nidentityfile \"~/keys/my key\"\n";
        let file = parse(text).expect("parses");
        assert_eq!(file.aliases(), ["web".to_owned()]);
        let result = file.effective("web");
        assert_eq!(result.hostname.as_deref(), Some("10.0.0.5"));
        assert_eq!(result.port, Some(2200));
        assert_eq!(result.user.as_deref(), Some("ops"));
        assert_eq!(result.identity_files, vec!["~/keys/my key".to_owned()]);
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let text = "\
# a whole-line comment

   # an indented comment
Host web   # the alias
  HostName real.example.test  # the name
  Port 2200 # the port
";
        let file = parse(text).expect("parses");
        assert_eq!(file.aliases(), ["web".to_owned()]);
        let result = file.effective("web");
        assert_eq!(result.hostname.as_deref(), Some("real.example.test"));
        assert_eq!(result.port, Some(2200));
    }

    #[test]
    fn include_and_match_are_recorded_and_a_match_block_is_never_applied() {
        let text = "\
Include other.conf
Host web
  User plain
Match host web
  HostName matched.example.test
  User matched
Include again.conf
";
        let file = parse(text).expect("parses");
        assert_eq!(
            file.unsupported(),
            [Unsupported::Include, Unsupported::Match]
        );
        let result = file.effective("web");
        assert_eq!(result.user.as_deref(), Some("plain"));
        assert_eq!(result.hostname, None);
    }

    #[test]
    fn a_host_name_token_expands_to_the_alias() {
        let text = "Host web\n  HostName %h.internal%%\n";
        assert_eq!(
            effective(text, "web").hostname.as_deref(),
            Some("web.internal%")
        );
    }

    #[test]
    fn an_invalid_port_is_a_parse_error() {
        for value in ["0", "abc", "70000", "-1"] {
            let text = format!("Host web\n  Port {value}\n");
            assert_eq!(parse(&text), Err(ParseError::InvalidPort), "value {value}");
        }
    }

    #[test]
    fn an_alias_is_listed_once_whatever_its_case() {
        let text = "Host Web db\nHost web\nHost DB\n";
        let file = parse(text).expect("parses");
        assert_eq!(file.aliases(), ["Web".to_owned(), "db".to_owned()]);
    }

    #[test]
    fn a_quoted_pattern_keeps_its_space() {
        let text = "Host \"my host\"\n  HostName my.example.test\n";
        let file = parse(text).expect("parses");
        assert_eq!(file.aliases(), ["my host".to_owned()]);
        assert_eq!(
            file.effective("my host").hostname.as_deref(),
            Some("my.example.test")
        );
    }

    #[test]
    fn glob_matching_ignores_case_and_handles_star_and_question_mark() {
        assert!(glob_matches("*.Example.test", "web.example.TEST"));
        assert!(glob_matches("w?b", "web"));
        assert!(!glob_matches("w?b", "wb"));
        assert!(glob_matches("*", ""));
        assert!(glob_matches("a*b*c", "axxbyyc"));
        assert!(!glob_matches("a*b*c", "axxbyy"));
        assert!(glob_matches("**", "anything"));
        assert!(!glob_matches("db", "db2"));
    }

    #[test]
    fn an_empty_file_has_no_aliases_and_no_options() {
        let file = parse("").expect("parses");
        assert!(file.aliases().is_empty());
        assert!(file.unsupported().is_empty());
        assert_eq!(file.effective("anything"), Effective::default());
    }
}
