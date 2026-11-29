use serde::{Deserialize, Serialize};
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

/// Supported built-in transformation identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformId {
    NoSpaces,
    CamelCase,
    TitleCase,
    SnakeCase,
    KebabCase,
    PascalCase,
    UpperSnake,
}

impl TransformId {
    /// Returns the default ordered list of all built-in transformations.
    pub fn all_default_order() -> Vec<Self> {
        vec![
            Self::NoSpaces,
            Self::CamelCase,
            Self::TitleCase,
            Self::SnakeCase,
            Self::KebabCase,
            Self::PascalCase,
            Self::UpperSnake,
        ]
    }

    /// Whether this transformation is enabled by default on a fresh install.
    pub fn default_enabled(self) -> bool {
        matches!(self, Self::NoSpaces | Self::CamelCase | Self::TitleCase)
    }
}

/// Checks if a character is a structural word delimiter.
fn is_structural_delimiter(c: char) -> bool {
    c.is_whitespace() || matches!(c, '-' | '_' | '.' | '/')
}

/// Maps common non-decomposing Latin characters to their ASCII equivalents.
fn map_special_latin(c: char) -> Option<&'static str> {
    match c {
        'ß' => Some("ss"),
        'ẞ' => Some("SS"),
        'æ' => Some("ae"),
        'Æ' => Some("AE"),
        'œ' => Some("oe"),
        'Œ' => Some("OE"),
        'ø' => Some("o"),
        'Ø' => Some("O"),
        'ł' => Some("l"),
        'Ł' => Some("L"),
        'đ' => Some("d"),
        'Đ' => Some("D"),
        'ð' => Some("d"),
        'Ð' => Some("D"),
        'þ' => Some("th"),
        'Þ' => Some("TH"),
        _ => None,
    }
}

/// Strips diacritics using Unicode NFD decomposition + filtering Nonspacing_Mark (`Mn`),
/// maps non-decomposing Latin characters, and removes residual non-alphanumeric punctuation.
fn normalize_token(token: &str) -> String {
    let mut out = String::with_capacity(token.len());
    for c in token.nfd() {
        if get_general_category(c) == GeneralCategory::NonspacingMark {
            continue;
        }
        if let Some(mapped) = map_special_latin(c) {
            out.push_str(mapped);
        } else if c.is_alphanumeric() {
            out.push(c);
        }
    }
    out
}

/// Splits a delimiter-free segment along internal camelCase / PascalCase boundaries.
///
/// Examples:
/// - `"miVariableNueva"` -> `["mi", "Variable", "Nueva"]`
/// - `"HTMLParser"` -> `["HTML", "Parser"]`
/// - `"holamundocruel"` -> `["holamundocruel"]`
fn split_camel_boundaries(segment: &str) -> Vec<String> {
    let chars: Vec<char> = segment.chars().collect();
    if chars.is_empty() {
        return Vec::new();
    }

    let mut parts = Vec::new();
    let mut current = String::new();

    for i in 0..chars.len() {
        let curr = chars[i];
        if i > 0 {
            let prev = chars[i - 1];
            let next = chars.get(i + 1).copied();

            let lower_to_upper = prev.is_lowercase() && curr.is_uppercase();
            let digit_to_upper = prev.is_numeric() && curr.is_uppercase();
            let acronym_to_word = prev.is_uppercase()
                && curr.is_uppercase()
                && next.is_some_and(char::is_lowercase);

            if (lower_to_upper || digit_to_upper || acronym_to_word) && !current.is_empty() {
                parts.push(std::mem::take(&mut current));
            }
        }
        current.push(curr);
    }

    if !current.is_empty() {
        parts.push(current);
    }

    parts
}

/// Extracts word tokens from `input` following Section 3.1 rules:
/// 1. Splits by structural delimiters (`\s+`, `-`, `_`, `.`, `/`).
/// 2. Detects internal `camelCase` / `PascalCase` boundaries.
/// 3. Applies Unicode NFD diacritic removal & punctuation stripping when
///    `normalize_special_chars` is `true`, or keeps Unicode characters intact (NFC) when `false`.
pub fn tokenize(input: &str, normalize_special_chars: bool) -> Vec<String> {
    // Normalize to NFC before boundary detection so pre-decomposed accents (common on macOS)
    // stay attached to their base letters during camelCase splitting and capitalization.
    let prepared: String = input.nfc().collect();

    let mut tokens = Vec::new();
    for raw_segment in prepared.split(is_structural_delimiter) {
        if raw_segment.is_empty() {
            continue;
        }
        for sub in split_camel_boundaries(raw_segment) {
            let cleaned = if normalize_special_chars {
                normalize_token(&sub)
            } else {
                sub
            };
            if !cleaned.is_empty() {
                tokens.push(cleaned);
            }
        }
    }
    tokens
}

/// Capitalizes the first character of a token and lowercases the rest (Unicode-aware).
fn capitalize_token(token: &str) -> String {
    let mut chars = token.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let mut out = String::with_capacity(token.len());
            for upper in first.to_uppercase() {
                out.push(upper);
            }
            for rest in chars {
                for lower in rest.to_lowercase() {
                    out.push(lower);
                }
            }
            out
        }
    }
}

/// Applies a pure transformation over `original_text` according to Section 3.2.
///
/// If tokenization produces zero tokens (e.g., whitespace or punctuation only),
/// `original_text` is returned unchanged so user content is never erased.
pub fn apply_transform(
    original_text: &str,
    transform: TransformId,
    normalize_special_chars: bool,
) -> String {
    let tokens = tokenize(original_text, normalize_special_chars);
    if tokens.is_empty() {
        return original_text.to_string();
    }

    match transform {
        TransformId::NoSpaces => {
            let joined = tokens.concat();
            if normalize_special_chars {
                joined.to_lowercase()
            } else {
                joined
            }
        }
        TransformId::CamelCase => {
            let mut out = String::new();
            for (idx, token) in tokens.iter().enumerate() {
                if idx == 0 {
                    out.push_str(&token.to_lowercase());
                } else {
                    out.push_str(&capitalize_token(token));
                }
            }
            out
        }
        TransformId::TitleCase => tokens
            .iter()
            .map(|t| capitalize_token(t))
            .collect::<Vec<_>>()
            .join(" "),
        TransformId::SnakeCase => tokens
            .iter()
            .map(|t| t.to_lowercase())
            .collect::<Vec<_>>()
            .join("_"),
        TransformId::KebabCase => tokens
            .iter()
            .map(|t| t.to_lowercase())
            .collect::<Vec<_>>()
            .join("-"),
        TransformId::PascalCase => tokens
            .iter()
            .map(|t| capitalize_token(t))
            .collect::<Vec<_>>()
            .concat(),
        TransformId::UpperSnake => tokens
            .iter()
            .map(|t| t.to_uppercase())
            .collect::<Vec<_>>()
            .join("_"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_examples_cancion_rapida_normalized() {
        let src = "canción rápida";
        assert_eq!(apply_transform(src, TransformId::NoSpaces, true), "cancionrapida");
        assert_eq!(apply_transform(src, TransformId::CamelCase, true), "cancionRapida");
        assert_eq!(apply_transform(src, TransformId::TitleCase, true), "Cancion Rapida");
        assert_eq!(apply_transform(src, TransformId::SnakeCase, true), "cancion_rapida");
        assert_eq!(apply_transform(src, TransformId::KebabCase, true), "cancion-rapida");
        assert_eq!(apply_transform(src, TransformId::PascalCase, true), "CancionRapida");
        assert_eq!(apply_transform(src, TransformId::UpperSnake, true), "CANCION_RAPIDA");
    }

    #[test]
    fn spec_examples_ano_nuevo_normalization_toggle() {
        assert_eq!(apply_transform("año nuevo", TransformId::CamelCase, true), "anoNuevo");
        assert_eq!(apply_transform("año nuevo", TransformId::CamelCase, false), "añoNuevo");
        assert_eq!(apply_transform("año nuevo", TransformId::TitleCase, false), "Año Nuevo");
        assert_eq!(apply_transform("año nuevo", TransformId::UpperSnake, false), "AÑO_NUEVO");
        assert_eq!(apply_transform("ñandú rápido", TransformId::TitleCase, false), "Ñandú Rápido");
    }

    #[test]
    fn tokenize_camel_and_pascal_and_acronyms() {
        assert_eq!(
            tokenize("miVariableNueva", true),
            vec!["mi", "Variable", "Nueva"]
        );
        assert_eq!(
            tokenize("HTMLParserV2Test", true),
            vec!["HTML", "Parser", "V2", "Test"]
        );
        assert_eq!(
            apply_transform("miVariableNueva", TransformId::SnakeCase, true),
            "mi_variable_nueva"
        );
        assert_eq!(
            apply_transform("miVariableNueva", TransformId::TitleCase, true),
            "Mi Variable Nueva"
        );
    }

    #[test]
    fn tokenize_delimiters_and_punctuation() {
        assert_eq!(
            tokenize("foo-bar_baz.qux/quux", true),
            vec!["foo", "bar", "baz", "qux", "quux"]
        );
        assert_eq!(
            apply_transform("¡Hola, mundo cruel!", TransformId::CamelCase, true),
            "holaMundoCruel"
        );
        assert_eq!(
            apply_transform("pingüino & façade", TransformId::KebabCase, true),
            "pinguino-facade"
        );
    }

    #[test]
    fn no_spaces_respects_normalization_flag() {
        assert_eq!(apply_transform("Hola Mundo", TransformId::NoSpaces, true), "holamundo");
        assert_eq!(apply_transform("Hola Mundo", TransformId::NoSpaces, false), "HolaMundo");
    }

    #[test]
    fn already_concatenated_text_never_invents_spaces() {
        assert_eq!(apply_transform("holamundocruel", TransformId::NoSpaces, true), "holamundocruel");
        assert_eq!(apply_transform("holamundocruel", TransformId::CamelCase, true), "holamundocruel");
        assert_eq!(apply_transform("holamundocruel", TransformId::TitleCase, true), "Holamundocruel");
        assert_eq!(apply_transform("holamundocruel", TransformId::SnakeCase, true), "holamundocruel");
    }

    #[test]
    fn whitespace_or_punctuation_only_is_preserved() {
        assert_eq!(apply_transform("   ", TransformId::CamelCase, true), "   ");
        assert_eq!(apply_transform("!!!", TransformId::CamelCase, true), "!!!");
    }

    #[test]
    fn pre_decomposed_nfd_input_works_without_normalization() {
        // "canción" with decomposed o + combining acute accent
        let decomposed = "cancio\u{0301}n ra\u{0301}pida";
        assert_eq!(apply_transform(decomposed, TransformId::TitleCase, false), "Canción Rápida");
        assert_eq!(apply_transform(decomposed, TransformId::CamelCase, true), "cancionRapida");
    }
}
