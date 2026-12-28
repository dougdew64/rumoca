//! **The Source tab's Summary**, in Markdown: what the file says it is, before anything is
//! said about what Rumoca made of it. In order: the model's own description, the file's
//! classes with theirs, the model's place in its project (`crate::project`), and the test
//! model's purpose note (`docs/test-model-notebook/<Model>/purpose.md`). Each part says
//! where it comes from, because the first two are the file's words, read from Rumoca's own
//! parse of it, and the others are prose that somebody wrote about the model.
//!
//! Parse's Summary has the file's statistics, so they are not repeated here.

use serde_json::Value;

use crate::compiled::Compiled;
use crate::models::purpose_file;

/// A class as its file declares it.
#[derive(Debug, PartialEq)]
struct Declared {
    /// `model`, `function`, `package`: the word in the source.
    kind: String,
    name: String,
    description: String,
    /// The line its declaration starts on, from 1.
    line: u64,
}

impl Declared {
    fn of(class: &Value) -> Option<Self> {
        let words = class["description"].as_array().into_iter().flatten();
        Some(Self {
            kind: class["class_type_token"]["text"].as_str()?.to_owned(),
            name: class["name"]["text"].as_str()?.to_owned(),
            description: words
                .filter_map(|token| token["text"].as_str())
                .collect::<Vec<_>>()
                .join(" "),
            line: class["location"]["start_line"].as_u64()?,
        })
    }

    /// Its name, as a link to its line in the Modelica sub-tab.
    fn link(&self) -> String {
        format!("[{}](hrw://source/{})", self.name, self.line)
    }

    fn at_line(&self) -> String {
        format!("[line {}](hrw://source/{})", self.line, self.line)
    }
}

/// The classes a file declares at its top level, in its order.
fn declared(parse: &Value) -> Vec<Declared> {
    let classes = parse["classes"].as_object().into_iter().flatten();
    classes
        .filter_map(|(_, class)| Declared::of(class))
        .collect()
}

/// The declaration of `model`, by its qualified name: the file's `within` first, then one
/// class inside another.
fn declaration(parse: &Value, model: &str) -> Option<Declared> {
    let within = parse["within"]["name"].as_array().into_iter().flatten();
    let mut path = model.split('.').peekable();
    for part in within {
        // A file's own model is named without its `within` by some callers.
        if path.peek().copied() == part["text"].as_str() {
            path.next();
        }
    }
    let mut at = parse;
    for name in path {
        at = at["classes"].get(name)?;
    }
    Declared::of(at)
}

/// A description inside a table's cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// The Summary of the compile on screen.
pub fn markdown(compiled: &Compiled) -> String {
    let own_note = compiled
        .model
        .as_deref()
        .and_then(|model| std::fs::read_to_string(purpose_file(model)).ok());
    let file = compiled
        .library_file
        .as_deref()
        .map_or(compiled.path.as_path(), std::path::Path::new);
    let file = file.file_name().unwrap_or(file.as_os_str());
    write(
        &file.to_string_lossy(),
        compiled.model.as_deref(),
        compiled
            .model_choice
            .as_ref()
            .map_or(0, |choice| choice.candidates.len()),
        compiled.stages.parse.value.as_ref(),
        compiled.project.markdown(),
        own_note,
    )
}

fn write(
    file: &str,
    model: Option<&str>,
    choices: usize,
    parse: Option<&Value>,
    project: Option<String>,
    note: Option<String>,
) -> String {
    let mut parts = Vec::new();
    let classes = parse.map(declared).unwrap_or_default();
    match model {
        Some(model) => {
            parts.push(format!("## {model}"));
            match parse.and_then(|parse| declaration(parse, model)) {
                Some(own) if own.description.is_empty() => parts.push(format!(
                    "The {} has no description string. It is declared at {}, in `{file}`.",
                    own.kind,
                    own.at_line()
                )),
                Some(own) => parts.push(format!(
                    "{}\n\nThe {}\u{2019}s own description, from {} of `{file}`.",
                    own.description,
                    own.kind,
                    own.at_line()
                )),
                None => {}
            }
        }
        None if classes.is_empty() => {}
        None if choices > 1 => parts.push(format!(
            "## Choose a model\n\nThe file declares {choices} models and Rumoca cannot tell \
             which one is meant, so none is compiled. Choose one beside *Model*, above."
        )),
        None => {
            parts.push("## No model\n\nRumoca found no model in this file to compile.".to_owned())
        }
    }
    if classes.is_empty() {
        parts.push(format!(
            "Rumoca\u{2019}s parse gave no classes for `{file}`."
        ));
    } else if !matches!(&classes[..], [only] if Some(only.name.as_str()) == model) {
        // A file that holds the model alone has nothing more to list.
        let mut table = format!("### In {file}\n\n| kind | name | description |\n|---|---|---|");
        for class in &classes {
            table.push_str(&format!(
                "\n| {} | {} | {} |",
                class.kind,
                class.link(),
                cell(&class.description)
            ));
        }
        parts.push(table);
    }
    parts.extend(project.map(|text| text.trim_end().to_owned()));
    if let (Some(note), Some(model)) = (note, model) {
        parts.push(format!(
            "---\n\nThe purpose note, `docs/test-model-notebook/{model}/purpose.md`:\n\n{note}"
        ));
    }
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn class(kind: &str, name: &str, description: &[&str], line: u64, inside: Value) -> Value {
        let words: Vec<Value> = description.iter().map(|d| json!({ "text": d })).collect();
        json!({
            "class_type_token": { "text": kind },
            "name": { "text": name },
            "description": words,
            "location": { "start_line": line },
            "classes": inside,
        })
    }

    /// The model's description and each class of the file, with its line, are there; and a
    /// character that would end a table's cell does not.
    #[test]
    fn the_files_own_words_are_given_with_their_lines() {
        let parse = json!({ "within": null, "classes": {
            "Ball": class("model", "Ball", &["It bounces"], 3, json!({})),
            "f": class("function", "f", &["a | b"], 9, json!({})),
        }});
        let text = write("Ball.mo", Some("Ball"), 1, Some(&parse), None, None);
        assert!(text.starts_with("## Ball\n\nIt bounces\n"), "{text}");
        assert!(
            text.contains("[line 3](hrw://source/3) of `Ball.mo`"),
            "{text}"
        );
        assert!(text.contains("| model | [Ball](hrw://source/3) | It bounces |"));
        assert!(text.contains("| function | [f](hrw://source/9) | a \\| b |"));
        let alone = json!({ "classes": { "Ball": parse["classes"]["Ball"] } });
        let alone = write("Ball.mo", Some("Ball"), 1, Some(&alone), None, None);
        assert!(!alone.contains("| kind |"), "said twice: {alone}");
        assert!(
            !text.contains("purpose"),
            "no note, and none is claimed: {text}"
        );
    }

    /// A model inside a package, in a file with a `within`, is found by its whole name, and
    /// never by the last part of it alone.
    #[test]
    fn a_nested_model_is_found_by_its_whole_name() {
        let inner = json!({ "M": class("model", "M", &["inner"], 5, json!({})) });
        let parse = json!({
            "within": { "name": [{ "text": "Lib" }] },
            "classes": { "P": class("package", "P", &[], 1, inner) },
        });
        let found = declaration(&parse, "Lib.P.M").expect("found");
        assert_eq!((found.line, found.description.as_str()), (5, "inner"));
        assert_eq!(declaration(&parse, "Lib.M"), None);
        let text = write("P.mo", Some("Lib.P"), 1, Some(&parse), None, None);
        assert!(
            text.contains("The package has no description string"),
            "{text}"
        );
    }

    /// With nothing parsed, or no model chosen, it says so rather than being empty.
    #[test]
    fn what_is_missing_is_said() {
        let text = write("Bad.mo", None, 0, None, None, None);
        assert!(text.contains("gave no classes for `Bad.mo`"), "{text}");
        let parse = json!({ "classes": { "A": class("model", "A", &[], 1, json!({})) } });
        let text = write(
            "Two.mo",
            None,
            2,
            Some(&parse),
            Some("## In P\n".into()),
            None,
        );
        assert!(text.contains("Choose a model") && text.contains("## In P"));
    }

    /// A real compile's parse has the shape read here.
    #[test]
    fn a_compiled_models_summary_has_its_description_and_note() {
        let file =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("test-models/BouncingBall.mo");
        let source = std::fs::read_to_string(&file).expect("the model");
        let parsed = rumoca_phase_parse::parse_to_ast(&source, "BouncingBall.mo").expect("parses");
        let parse = serde_json::to_value(&parsed).expect("JSON");
        let own = declaration(&parse, "BouncingBall").expect("declared");
        assert_eq!(own.kind, "model");
        let line = source.lines().nth(own.line as usize - 1).expect("the line");
        assert!(line.contains("model BouncingBall"), "{line}");
        assert!(source.contains(&own.description), "{}", own.description);
    }
}
