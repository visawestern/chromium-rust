//! `String::GetSubstitution` (string.cc) эталона R0: сканирующее ядро
//! строки замены.
//!
//! Вход: символы замены, позиция очередного `$`, число захватов и
//! наличие именованных.
//! Выход: токен шага (что добавить и откуда продолжить).
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Сборка результирующей строки (IncrementalStringBuilder), создание
//! подстрок и чтение захватов из Match остаются слою кучи вызывающего.
//! Безопасности: unsafe нет.


/// Сегмент результата замены GetSubstitution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubstitutionSegment {
    /// Литерал замены [from, to).
    Literal {
        /// Начало.
        from: u32,
        /// Конец.
        to: u32,
    },
    /// Литеральный `$`.
    Dollar,
    /// Весь матч.
    Match,
    /// Префикс строки.
    Prefix,
    /// Суффикс строки.
    Suffix,
    /// Числовой захват.
    Capture {
        /// Номер захвата.
        index: u32,
    },
    /// Именованный захват: границы имени.
    NamedCapture {
        /// Начало имени.
        name_start: u32,
        /// Конец имени.
        name_end: u32,
    },
}

/// План замены: начальный литерал и сегменты в порядке добавления.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubstitutionPlan {
    /// Литерал до первого `$` (с нуля, как NewSubString эталона).
    pub initial_literal: Option<(u32, u32)>,
    /// Сегменты результата.
    pub segments: Vec<SubstitutionSegment>,
}

/// План GetSubstitution: поиск первого `$` со start_index, начальный
/// литерал, затем разбор шагов и литералов между ними. Решения о
/// существовании захватов передаются замыканиями вызывающего слоя.
pub fn substitution_plan_of(
    replacement: &[u16],
    start_index: u32,
    captures_length: u32,
    has_named_captures: bool,
    capture_exists: &impl Fn(u32) -> bool,
    named_capture_matched: &impl Fn(u32, u32) -> bool,
) -> SubstitutionPlan {
    let replacement_length = replacement.len() as u32;
    let first_dollar = next_dollar_of(replacement, start_index);
    if first_dollar < 0 {
        return SubstitutionPlan {
            initial_literal: Some((0, replacement_length)),
            segments: Vec::new(),
        };
    }
    let mut next_dollar_ix = first_dollar as u32;
    let initial_literal = if next_dollar_ix > 0 {
        Some((0, next_dollar_ix))
    } else {
        None
    };
    let mut segments = Vec::new();
    loop {
        let continue_from = match substitution_token_of(
            replacement,
            next_dollar_ix,
            captures_length,
            has_named_captures,
        ) {
            SubstitutionToken::EndWithDollar => {
                segments.push(SubstitutionSegment::Dollar);
                break;
            }
            SubstitutionToken::Dollar { continue_from } => {
                segments.push(SubstitutionSegment::Dollar);
                continue_from
            }
            SubstitutionToken::Match { continue_from } => {
                segments.push(SubstitutionSegment::Match);
                continue_from
            }
            SubstitutionToken::Prefix { continue_from } => {
                segments.push(SubstitutionSegment::Prefix);
                continue_from
            }
            SubstitutionToken::Suffix { continue_from } => {
                segments.push(SubstitutionSegment::Suffix);
                continue_from
            }
            SubstitutionToken::Capture {
                index,
                continue_from,
            } => {
                if capture_exists(index) {
                    segments.push(SubstitutionSegment::Capture { index });
                }
                continue_from
            }
            SubstitutionToken::NamedCapture {
                name_start,
                name_end,
                continue_from,
            } => {
                if named_capture_matched(name_start, name_end) {
                    segments.push(SubstitutionSegment::NamedCapture {
                        name_start,
                        name_end,
                    });
                }
                continue_from
            }
        };
        let next_dollar = next_dollar_of(replacement, continue_from);
        if next_dollar < 0 {
            if continue_from < replacement_length {
                segments.push(SubstitutionSegment::Literal {
                    from: continue_from,
                    to: replacement_length,
                });
            }
            break;
        }
        let next_dollar = next_dollar as u32;
        if next_dollar > continue_from {
            segments.push(SubstitutionSegment::Literal {
                from: continue_from,
                to: next_dollar,
            });
        }
        next_dollar_ix = next_dollar;
    }
    SubstitutionPlan {
        initial_literal,
        segments,
    }
}

/// Токен разбора строки замены GetSubstitution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubstitutionToken {
    /// Строка замены кончилась сразу после `$`: добавить `$` и завершить.
    EndWithDollar,
    /// Литеральный `$`.
    Dollar {
        /// Откуда продолжать разбор.
        continue_from: u32,
    },
    /// Весь матч (`$&`).
    Match {
        /// Откуда продолжать разбор.
        continue_from: u32,
    },
    /// Префикс строки (`$``).
    Prefix {
        /// Откуда продолжать разбор.
        continue_from: u32,
    },
    /// Суффикс строки (`$'`).
    Suffix {
        /// Откуда продолжать разбор.
        continue_from: u32,
    },
    /// Числовой захват (`$n`/`$nn`).
    Capture {
        /// Номер захвата.
        index: u32,
        /// Откуда продолжать разбор.
        continue_from: u32,
    },
    /// Именованный захват (`$<name>`): границы имени в строке замены.
    NamedCapture {
        /// Начало имени.
        name_start: u32,
        /// Конец имени (позиция `>`).
        name_end: u32,
        /// Откуда продолжать разбор.
        continue_from: u32,
    },
}

/// Позиция символа `needle` начиная с `from` (IndexOf по одиночному
/// символу эталона).
fn next_char_of(replacement: &[u16], needle: u16, from: u32) -> i32 {
    let mut index = from as usize;
    while index < replacement.len() {
        if replacement[index] == needle {
            return index as i32;
        }
        index += 1;
    }
    -1
}

/// Позиция следующего `$` начиная с `from` (IndexOf dollar_string).
pub fn next_dollar_of(replacement: &[u16], from: u32) -> i32 {
    next_char_of(replacement, b'$' as u16, from)
}

/// Разбор одного шага GetSubstitution: что добавить после очередного `$`
/// и откуда продолжить. Сборка строк (builder) и чтение захватов из Match
/// остаются слою кучи.
pub fn substitution_token_of(
    replacement: &[u16],
    next_dollar_ix: u32,
    captures_length: u32,
    has_named_captures: bool,
) -> SubstitutionToken {
    let peek_ix = next_dollar_ix + 1;
    if peek_ix as usize >= replacement.len() {
        return SubstitutionToken::EndWithDollar;
    }
    let peek = replacement[peek_ix as usize];
    let digit_range = (b'0' as u16)..=(b'9' as u16);
    match peek {
        p if p == b'$' as u16 => SubstitutionToken::Dollar {
            continue_from: peek_ix + 1,
        },
        p if p == b'&' as u16 => SubstitutionToken::Match {
            continue_from: peek_ix + 1,
        },
        p if p == b'`' as u16 => SubstitutionToken::Prefix {
            continue_from: peek_ix + 1,
        },
        p if p == b'\'' as u16 => SubstitutionToken::Suffix {
            continue_from: peek_ix + 1,
        },
        p if digit_range.contains(&p) => {
            // Допустимы $1..$9, $01..$09 и $10..$99.
            let mut scaled_index = u32::from(p - b'0' as u16);
            let mut advance = 1u32;
            if peek_ix as usize + 1 < replacement.len() {
                let next_peek = replacement[peek_ix as usize + 1];
                if digit_range.contains(&next_peek) {
                    let new_scaled_index =
                        scaled_index * 10 + u32::from(next_peek - b'0' as u16);
                    if new_scaled_index < captures_length {
                        scaled_index = new_scaled_index;
                        advance = 2;
                    }
                }
            }
            if scaled_index == 0 || scaled_index >= captures_length {
                SubstitutionToken::Dollar {
                    continue_from: peek_ix,
                }
            } else {
                SubstitutionToken::Capture {
                    index: scaled_index,
                    continue_from: peek_ix + advance,
                }
            }
        }
        p if p == b'<' as u16 => {
            if !has_named_captures {
                return SubstitutionToken::Dollar {
                    continue_from: peek_ix,
                };
            }
            let closing_bracket_ix = next_char_of(replacement, b'>' as u16, peek_ix + 1);
            if closing_bracket_ix == -1 {
                // Нет закрывающей скобки: `$<` как литерал.
                return SubstitutionToken::Dollar {
                    continue_from: peek_ix,
                };
            }
            SubstitutionToken::NamedCapture {
                name_start: peek_ix + 1,
                name_end: closing_bracket_ix as u32,
                continue_from: closing_bracket_ix as u32 + 1,
            }
        }
        _ => SubstitutionToken::Dollar {
            continue_from: peek_ix,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::super::string_get_substitution::*;

    /// ASCII-байты замены как uc16.
    fn chars(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    /// Проверяет поиск следующего доллара.
    #[test]
    fn next_dollar() {
        let replacement = chars("ab$cd$");
        assert_eq!(next_dollar_of(&replacement, 0), 2);
        assert_eq!(next_dollar_of(&replacement, 3), 5);
        assert_eq!(next_dollar_of(&replacement, 6), -1);
    }

    /// Проверяет простые токены: конец строки, $$, $&, $`, $' и неизвестный
    /// символ.
    #[test]
    fn simple_tokens() {
        let replacement = chars("x$$x");
        assert_eq!(
            substitution_token_of(&replacement, 1, 0, false),
            SubstitutionToken::Dollar { continue_from: 3 }
        );
        let replacement = chars("x$&x");
        assert_eq!(
            substitution_token_of(&replacement, 1, 0, false),
            SubstitutionToken::Match { continue_from: 3 }
        );
        let replacement = chars("x$`x");
        assert_eq!(
            substitution_token_of(&replacement, 1, 0, false),
            SubstitutionToken::Prefix { continue_from: 3 }
        );
        let replacement = chars("x$'x");
        assert_eq!(
            substitution_token_of(&replacement, 1, 0, false),
            SubstitutionToken::Suffix { continue_from: 3 }
        );
        let replacement = chars("x$yx");
        assert_eq!(
            substitution_token_of(&replacement, 1, 0, false),
            SubstitutionToken::Dollar { continue_from: 2 }
        );
        let replacement = chars("ab$");
        assert_eq!(
            substitution_token_of(&replacement, 2, 0, false),
            SubstitutionToken::EndWithDollar
        );
    }

    /// Проверяет числовые захваты: $1, двузначный при достаточном числе
    /// захватов, откат к '$' для $0 и $9 при малом числе.
    #[test]
    fn capture_tokens() {
        let replacement = chars("$1x");
        assert_eq!(
            substitution_token_of(&replacement, 0, 3, false),
            SubstitutionToken::Capture { index: 1, continue_from: 2 }
        );
        let replacement = chars("$12x");
        assert_eq!(
            substitution_token_of(&replacement, 0, 3, false),
            SubstitutionToken::Capture { index: 1, continue_from: 2 }
        );
        assert_eq!(
            substitution_token_of(&replacement, 0, 13, false),
            SubstitutionToken::Capture { index: 12, continue_from: 3 }
        );
        let replacement = chars("$0x");
        assert_eq!(
            substitution_token_of(&replacement, 0, 3, false),
            SubstitutionToken::Dollar { continue_from: 1 }
        );
        let replacement = chars("$9x");
        assert_eq!(
            substitution_token_of(&replacement, 0, 3, false),
            SubstitutionToken::Dollar { continue_from: 1 }
        );
    }

    /// Проверяет план без `$`: вся замена одним литералом.
    #[test]
    fn plan_without_dollar() {
        let replacement = chars("abc");
        let plan = substitution_plan_of(&replacement, 0, 0, false, &|_| false, &|_, _| false);
        assert_eq!(plan.initial_literal, Some((0, 3)));
        assert!(plan.segments.is_empty());
    }

    /// Проверяет план с матчем и хвостовым литералом.
    #[test]
    fn plan_with_match() {
        let replacement = chars("a$&b");
        let plan = substitution_plan_of(&replacement, 0, 0, false, &|_| false, &|_, _| false);
        assert_eq!(plan.initial_literal, Some((0, 1)));
        assert_eq!(
            plan.segments,
            vec![
                SubstitutionSegment::Match,
                SubstitutionSegment::Literal { from: 3, to: 4 }
            ]
        );
    }

    /// Проверяет литеральный `$` и `$` в конце строки.
    #[test]
    fn plan_dollar() {
        let replacement = chars("$$");
        let plan = substitution_plan_of(&replacement, 0, 0, false, &|_| false, &|_, _| false);
        assert_eq!(plan.initial_literal, None);
        assert_eq!(plan.segments, vec![SubstitutionSegment::Dollar]);
        let replacement = chars("a$");
        let plan = substitution_plan_of(&replacement, 0, 0, false, &|_| false, &|_, _| false);
        assert_eq!(plan.initial_literal, Some((0, 1)));
        assert_eq!(plan.segments, vec![SubstitutionSegment::Dollar]);
    }

    /// Проверяет числовой захват: добавляется только при существовании.
    #[test]
    fn plan_capture() {
        let replacement = chars("$1x");
        let plan = substitution_plan_of(&replacement, 0, 3, false, &|index| index == 1, &|_, _| false);
        assert_eq!(
            plan.segments,
            vec![
                SubstitutionSegment::Capture { index: 1 },
                SubstitutionSegment::Literal { from: 2, to: 3 }
            ]
        );
        let plan = substitution_plan_of(&replacement, 0, 3, false, &|_| false, &|_, _| false);
        assert_eq!(
            plan.segments,
            vec![SubstitutionSegment::Literal { from: 2, to: 3 }]
        );
    }

    /// Проверяет именованный захват и префикс/суффикс.
    #[test]
    fn plan_named_prefix_suffix() {
        let replacement = chars("$<ab>x");
        let plan = substitution_plan_of(&replacement, 0, 0, true, &|_| false, &|_, _| true);
        assert_eq!(
            plan.segments,
            vec![
                SubstitutionSegment::NamedCapture { name_start: 2, name_end: 4 },
                SubstitutionSegment::Literal { from: 5, to: 6 }
            ]
        );
        let plan = substitution_plan_of(&replacement, 0, 0, true, &|_| false, &|_, _| false);
        assert_eq!(
            plan.segments,
            vec![SubstitutionSegment::Literal { from: 5, to: 6 }]
        );
        let replacement = chars("$`$'");
        let plan = substitution_plan_of(&replacement, 0, 0, false, &|_| false, &|_, _| false);
        assert_eq!(
            plan.segments,
            vec![SubstitutionSegment::Prefix, SubstitutionSegment::Suffix]
        );
    }

    /// Проверяет, что поиск начинается со start_index, а начальный
    /// литерал берётся с нуля.
    #[test]
    fn plan_start_index() {
        let replacement = chars("xa$&");
        let plan = substitution_plan_of(&replacement, 2, 0, false, &|_| false, &|_, _| false);
        assert_eq!(plan.initial_literal, Some((0, 2)));
        assert_eq!(plan.segments, vec![SubstitutionSegment::Match]);
    }

    /// Проверяет именованные захваты: разбор $<name>, отсутствие имени и
    /// закрывающей скобки.
    #[test]
    fn named_capture_tokens() {
        let replacement = chars("$<ab>x");
        assert_eq!(
            substitution_token_of(&replacement, 0, 0, true),
            SubstitutionToken::NamedCapture {
                name_start: 2,
                name_end: 4,
                continue_from: 5
            }
        );
        assert_eq!(
            substitution_token_of(&replacement, 0, 0, false),
            SubstitutionToken::Dollar { continue_from: 1 }
        );
        let replacement = chars("$<abx");
        assert_eq!(
            substitution_token_of(&replacement, 0, 0, true),
            SubstitutionToken::Dollar { continue_from: 1 }
        );
    }
}
