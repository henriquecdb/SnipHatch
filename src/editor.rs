use eframe::egui::{self, Event, Id, Key, Modifiers, TextEdit};
use regex::RegexSet;
use std::sync::LazyLock;
use syntect::parsing::{SyntaxReference, SyntaxSet};

const LANGUAGE_RULES: &[(&str, &str)] = &[
    (
        "Rust",
        r"(?m)\b(?:fn\s+\w+\s*\(|impl\s+\w+|let\s+mut\s+\w+|println!|use\s+std::)",
    ),
    (
        "PowerShell",
        r"(?m)(?:\$(?:env|script|global):|\b(?:Get|Set|New|Remove|Write)-(?:ChildItem|Item|Content|Host|Output|Object|Location|Process)\b)",
    ),
    (
        "TypeScript",
        r"(?m)\b(?:interface\s+\w+\s*\{|type\s+\w+\s*=|(?:let|const)\s+\w+\s*:\s*(?:string|number|boolean)\b)",
    ),
    (
        "Python",
        r"(?m)^\s*(?:(?:async\s+)?def\s+\w+\s*\(|from\s+[\w.]+\s+import\s+|if\s+__name__\s*==)|\bprint\s*\(",
    ),
    (
        "SQL",
        r"(?im)^\s*(?:SELECT\s+.+\s+FROM\b|INSERT\s+INTO\b|CREATE\s+(?:TABLE|VIEW|INDEX)\b|UPDATE\s+\S+\s+SET\b|DELETE\s+FROM\b)|(?im)^\s*FROM\s+\w+",
    ),
    (
        "HTML",
        r"(?im)^\s*(?:<!doctype\s+html\b|</?(?:html|head|body|div|section|span|button|script)\b)",
    ),
    (
        "JavaScript",
        r#"(?m)(?:\b(?:const|let)\s+\w+\s*=|\bfunction\s+\w+\s*\(|\bconsole\.log\s*\(|^\s*import\s+.+\s+from\s+['"])"#,
    ),
    (
        "C++",
        r"(?m)(?:\bstd::|^\s*#\s*include\s*<(?:iostream|vector|string)>)",
    ),
    (
        "C",
        r"(?m)^\s*(?:#\s*include\s*<[\w]+\.h>|\bint\s+main\s*\()",
    ),
    (
        "Java",
        r"(?m)\b(?:public\s+class\s+\w+|System\.out\.println\s*\(|import\s+java\.)",
    ),
    (
        "Shell-Unix-Generic",
        r"(?m)^\s*(?:#!/.*\b(?:bash|sh|zsh)\b|(?:sudo|chmod|grep|curl|export)\s+\S)",
    ),
    (
        "CSS",
        r"(?m)(?:^\s*[\w.#][\w.# :>-]*\s*\{\s*(?:$|\w[\w-]*\s*:))[\s\S]{0,200}\b(?:display|color|margin|padding|font-size)\s*:",
    ),
    (
        "TOML",
        r"(?m)^\s*\[(?:package|dependencies|workspace|build-system)\]\s*$",
    ),
];
static DETECTOR: LazyLock<RegexSet> =
    LazyLock::new(|| RegexSet::new(LANGUAGE_RULES.iter().map(|(_, pattern)| pattern)).unwrap());

pub fn syntax<'a>(syntaxes: &'a SyntaxSet, language: &str, body: &str) -> &'a SyntaxReference {
    let manual = language.trim().trim_start_matches('.');
    if !manual.is_empty() {
        return syntaxes
            .find_syntax_by_token(manual)
            .unwrap_or_else(|| syntaxes.find_syntax_plain_text());
    }

    let sample = &body[..body.floor_char_boundary(body.len().min(8192))];
    let trimmed = sample.trim_start();
    let guessed = if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let json = body.len() <= 8192 && serde_json::from_str::<serde_json::Value>(trimmed).is_ok();
        json.then_some("JSON")
    } else {
        None
    };
    syntaxes
        .find_syntax_by_first_line(sample.lines().next().unwrap_or_default())
        .or_else(|| guessed.and_then(|name| syntaxes.find_syntax_by_token(name)))
        .or_else(|| {
            DETECTOR
                .matches(sample)
                .into_iter()
                .find_map(|index| syntaxes.find_syntax_by_token(LANGUAGE_RULES[index].0))
        })
        .unwrap_or_else(|| syntaxes.find_syntax_plain_text())
}

pub fn prepare_input(ui: &egui::Ui, id: Id, body: &str) {
    if !ui.memory(|memory| memory.has_focus(id)) {
        return;
    }
    let Some(cursor) =
        TextEdit::load_state(ui.ctx(), id).and_then(|state| state.cursor.char_range())
    else {
        return;
    };
    let range = cursor.as_sorted_char_range();
    let byte_at = |index| {
        body.char_indices()
            .nth(index)
            .map_or(body.len(), |(byte, _)| byte)
    };

    ui.input_mut(|input| {
        // Leave IME composition and pointer repositioning to egui.
        if input.events.iter().any(|event| {
            matches!(
                event,
                Event::Ime(_) | Event::PointerButton { pressed: true, .. }
            )
        }) {
            return;
        }
        let Some((index, event)) = input
            .events
            .iter()
            .enumerate()
            .find(|(_, event)| match event {
                Event::Text(_) | Event::Paste(_) | Event::Cut => true,
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    modifiers.command
                        || matches!(
                            key,
                            Key::Enter
                                | Key::Tab
                                | Key::Backspace
                                | Key::Delete
                                | Key::ArrowLeft
                                | Key::ArrowRight
                                | Key::ArrowUp
                                | Key::ArrowDown
                                | Key::Home
                                | Key::End
                                | Key::PageUp
                                | Key::PageDown
                        )
                }
                _ => false,
            })
        else {
            return;
        };
        let start = byte_at(range.start);
        let end = if range.is_empty() {
            start
        } else {
            byte_at(range.end)
        };
        if let Some(events) = editor_events(event, &body[..start], &body[start..end], &body[end..])
        {
            input.events.splice(index..=index, events);
        }
    });
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn closing(character: char) -> Option<char> {
    match character {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '"' => Some('"'),
        _ => None,
    }
}

fn editor_events(event: &Event, before: &str, selected: &str, after: &str) -> Option<Vec<Event>> {
    let line = before.rsplit('\n').next().unwrap_or_default();
    let indent = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
    let unit = if indent.contains('\t') { "\t" } else { "    " };
    let left = before.chars().next_back();
    let right = after.chars().next();

    match event {
        Event::Key {
            key: Key::Enter,
            modifiers,
            ..
        } if modifiers.is_none() => {
            let open = line
                .trim_end()
                .chars()
                .next_back()
                .filter(|value| matches!(value, '(' | '[' | '{'));
            let extra = if open.is_some() || line.trim_end().ends_with(':') {
                unit
            } else {
                ""
            };
            if selected.is_empty()
                && open
                    .and_then(closing)
                    .zip(right)
                    .is_some_and(|(open, right)| open == right)
            {
                let mut events = vec![Event::Paste(format!("\n{indent}{extra}\n{indent}"))];
                events.extend((0..=indent.chars().count()).map(|_| key(Key::ArrowLeft)));
                return Some(events);
            }
            Some(vec![Event::Paste(format!("\n{indent}{extra}"))])
        }
        Event::Key {
            key: Key::Tab,
            modifiers,
            ..
        } if *modifiers == Modifiers::SHIFT && !selected.is_empty() => {
            let replacement = selected
                .split_inclusive('\n')
                .map(|line| {
                    line.strip_prefix('\t').unwrap_or_else(|| {
                        let spaces = line
                            .bytes()
                            .take(4)
                            .take_while(|byte| *byte == b' ')
                            .count();
                        &line[spaces..]
                    })
                })
                .collect::<String>();
            if replacement.is_empty() {
                Some(vec![key(Key::Backspace)])
            } else {
                Some(vec![Event::Paste(replacement)])
            }
        }
        Event::Key {
            key: Key::Tab,
            modifiers,
            ..
        } if modifiers.is_none() => {
            let replacement = if selected.is_empty() {
                if unit == "\t" {
                    unit.to_owned()
                } else {
                    " ".repeat(4 - line.chars().count() % 4)
                }
            } else {
                format!(
                    "{unit}{}",
                    selected
                        .strip_suffix('\n')
                        .unwrap_or(selected)
                        .replace('\n', &format!("\n{unit}"))
                ) + if selected.ends_with('\n') { "\n" } else { "" }
            };
            Some(vec![Event::Paste(replacement)])
        }
        Event::Key {
            key: Key::Backspace,
            modifiers,
            ..
        } if modifiers.is_none()
            && selected.is_empty()
            && left
                .and_then(closing)
                .zip(right)
                .is_some_and(|(close, right)| close == right) =>
        {
            Some(vec![key(Key::Delete), key(Key::Backspace)])
        }
        Event::Text(text) => {
            let mut chars = text.chars();
            let typed = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            if selected.is_empty() && right == Some(typed) && matches!(typed, ')' | ']' | '}' | '"')
            {
                return Some(vec![key(Key::ArrowRight)]);
            }
            let close = closing(typed)?;
            if selected.is_empty()
                && (right.is_some_and(|c| {
                    !c.is_whitespace() && !matches!(c, ')' | ']' | '}' | ',' | ';' | ':')
                }) || (typed == '"' && left.is_some_and(|c| c.is_alphanumeric() || c == '\\')))
            {
                return None;
            }
            let mut events = vec![Event::Text(format!("{typed}{selected}{close}"))];
            if selected.is_empty() {
                events.push(key(Key::ArrowLeft));
            }
            Some(events)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_and_splits_braces() {
        assert_eq!(
            editor_events(&Event::Text("{".into()), "fn main() ", "", ""),
            Some(vec![Event::Text("{}".into()), key(Key::ArrowLeft)])
        );
        assert_eq!(
            editor_events(&key(Key::Enter), "fn main() {", "", "}"),
            Some(vec![Event::Paste("\n    \n".into()), key(Key::ArrowLeft)])
        );
        assert_eq!(
            editor_events(&key(Key::Backspace), "(", "", ")"),
            Some(vec![key(Key::Delete), key(Key::Backspace)])
        );
    }

    #[test]
    fn detects_languages_and_respects_manual_selection() {
        let syntaxes = SyntaxSet::load_defaults_newlines();
        assert_eq!(syntax(&syntaxes, "", "fn main() {").name, "Rust");
        assert_eq!(syntax(&syntaxes, "", "def hello():").name, "Python");
        assert_eq!(syntax(&syntaxes, "", "SELECT id FROM items;").name, "SQL");
        assert_eq!(syntax(&syntaxes, "", "{\"name\":\"test\"}").name, "JSON");
        assert_eq!(syntax(&syntaxes, ".rs", "def hello():").name, "Rust");
    }

    #[test]
    fn text_edit_pairs_brackets_after_a_printable_key_event() {
        let ctx = egui::Context::default();
        let id = Id::new("test-code");
        let mut body = String::new();
        ctx.memory_mut(|memory| memory.request_focus(id));
        let mut draw = |ctx: &egui::Context| {
            egui::CentralPanel::default().show(ctx, |ui| {
                prepare_input(ui, id, &body);
                ui.add(TextEdit::multiline(&mut body).code_editor().id(id));
            });
        };
        let _ = ctx.run(egui::RawInput::default(), &mut draw);
        let _ = ctx.run(
            egui::RawInput {
                events: vec![key(Key::OpenBracket), Event::Text("[".into())],
                ..Default::default()
            },
            &mut draw,
        );
        assert_eq!(body, "[]");
        let state = TextEdit::load_state(&ctx, id).unwrap();
        assert_eq!(state.cursor.char_range().unwrap().primary.index, 1);
    }
}
