//! `SourcePosition::ScriptOffset`, `WasmCode::GetSourceOffsetBefore` и
//! `WasmCode::GetInliningPosition` (`source-position.h`,
//! `wasm-code-manager.cc`) эталона R0.
//!
//! Вход: сырая позиция, закодированная таблица позиций и смещение кода либо
//! байты inlining-позиций и id.
//! Выход: внешняя ли позиция, внешняя позиция и её line/file_id, скриптовое
//! смещение, смещение перед кодом, id инлайнинга и его максимум, известность
//! позиции, встроенность позиции, строки JSON и печати, неизвестная позиция,
//! JavaScript-признак, собранная позиция, декодированная inlining-позиция и
//! обновлённые сырые значения.
//! Зависимости: [`super::source_position_table`].
//! Побочные эффекты: нет.
//! Поля SourcePosition: 1 бит external; при external 20 бит line со сдвигом
//! 1 и 10 бит file_id со сдвигом 21, иначе 30 бит script_offset со сдвигом 1;
//! 16 бит inlining_id со сдвигом 31.
//! Безопасности: unsafe нет.

use super::source_position_table::get_source_position_before;

/// Размер элемента inlining-позиции: int + bool + SourcePosition.
pub(crate) const INLINING_ELEMENT_SIZE: usize =
    std::mem::size_of::<i32>() + std::mem::size_of::<bool>() + std::mem::size_of::<i64>();

/// Внешняя ли сырая позиция (SourcePosition::IsExternal эталона).
///
/// Вход: сырое значение. Выход: установлен ли младший бит.
/// Зависимости: нет. Побочных эффектов нет.
pub fn source_position_is_external(raw: i64) -> bool {
    raw & 1 != 0
}

/// JSON-представление позиции (SourcePosition::PrintJson эталона).
///
/// Вход: сырое значение. Выход: строка с line/fileId/inliningId для внешней
/// или scriptOffset/inliningId для JavaScript. Зависимости:
/// [`source_position_is_external`], [`source_position_external_line`],
/// [`source_position_external_file_id`], [`source_position_inlining_id`],
/// [`source_position_script_offset`]. Побочных эффектов нет.
pub fn source_position_print_json(raw: i64) -> String {
    if source_position_is_external(raw) {
        format!(
            "{{ \"line\" : {},   \"fileId\" : {},   \"inliningId\" : {}}}",
            source_position_external_line(raw),
            source_position_external_file_id(raw),
            source_position_inlining_id(raw)
        )
    } else {
        format!(
            "{{ \"scriptOffset\" : {},   \"inliningId\" : {}}}",
            source_position_script_offset(raw),
            source_position_inlining_id(raw)
        )
    }
}

/// Встроена ли позиция (SourcePosition::isInlined эталона): не внешняя и
/// inlining id не −1.
///
/// Вход: сырое значение. Выход: признак. Зависимости:
/// [`source_position_is_external`], [`source_position_inlining_id`].
/// Побочных эффектов нет.
pub fn source_position_is_inlined(raw: i64) -> bool {
    if source_position_is_external(raw) {
        return false;
    }
    source_position_inlining_id(raw) != -1
}

/// Печать позиции (operator<< для SourcePosition эталона) как строка.
///
/// Вход: сырое значение. Выход: «<inlined(id):…>» или «<not inlined:…>» с
/// line/fileId либо scriptOffset. Зависимости: [`source_position_is_inlined`],
/// [`source_position_is_external`], декодеры полей. Побочных эффектов нет.
pub fn source_position_display(raw: i64) -> String {
    let prefix = if source_position_is_inlined(raw) {
        format!("<inlined({}):", source_position_inlining_id(raw))
    } else {
        String::from("<not inlined:")
    };
    if source_position_is_external(raw) {
        format!(
            "{}{}, {}>",
            prefix,
            source_position_external_line(raw),
            source_position_external_file_id(raw)
        )
    } else {
        format!("{}{}>", prefix, source_position_script_offset(raw))
    }
}

/// Максимальный inlining id (SourcePosition::MaxInliningId эталона): предел
/// 16-битного поля.
///
/// Вход: нет. Выход: максимум поля. Зависимости: нет.
/// Побочных эффектов нет.
pub const fn source_position_max_inlining_id() -> i32 {
    (1 << 16) - 1
}

/// Неизвестная позиция (SourcePosition::Unknown эталона): raw 0.
///
/// Вход: нет. Выход: 0. Зависимости: нет. Побочных эффектов нет.
pub const fn source_position_unknown() -> i64 {
    0
}

/// Является ли позиция JavaScript-позицией (SourcePosition::IsJavaScript
/// эталона): не внешняя.
///
/// Вход: сырое значение. Выход: !is_external. Зависимости:
/// [`source_position_is_external`]. Побочных эффектов нет.
pub fn source_position_is_javascript(raw: i64) -> bool {
    !source_position_is_external(raw)
}

/// Новая JavaScript-позиция (SourcePosition::SourcePosition эталона):
/// script_offset и inlining id при не-внешней позиции.
///
/// Вход: script_offset не меньше −1 и inlining_id не меньше −1. Выход: сырое
/// значение. Зависимости: [`source_position_with_script_offset`],
/// [`source_position_with_inlining_id`]. Побочных эффектов нет; паникует при
/// значениях ниже −1 или выходе за поля (CHECK эталона).
pub fn source_position_new(script_offset: i32, inlining_id: i32) -> i64 {
    let raw = source_position_with_script_offset(source_position_unknown(), script_offset);
    source_position_with_inlining_id(raw, inlining_id)
}

/// Позиция с новым external-битом (SourcePosition::SetIsExternal эталона).
///
/// Вход: сырое значение и флаг. Выход: новое сырое с сохранением остальных
/// битов. Зависимости: [`update_bits`]. Побочных эффектов нет.
pub fn source_position_with_is_external(raw: i64, external: bool) -> i64 {
    update_bits(raw, 1, 0, u64::from(external))
}

/// Внешняя позиция из строки и file id (SourcePosition::External эталона).
///
/// Вход: неотрицательные line (< 2^20) и file_id (< 2^10). Выход: сырое
/// значение с external-битом и inlining id −1.
/// Зависимости: нет. Побочных эффектов нет; паникует при выходе за поле.
pub fn source_position_external(line: i32, file_id: i32) -> i64 {
    assert!(
        (0..(1 << 20)).contains(&line),
        "SourcePosition: line в поле"
    );
    assert!(
        (0..(1 << 10)).contains(&file_id),
        "SourcePosition: file_id в поле"
    );
    (1u64 | ((line as u64) << 1) | ((file_id as u64) << 21)) as i64
}

/// Строка внешней позиции (SourcePosition::ExternalLine эталона).
///
/// Вход: сырое значение. Выход: 20-битная строка.
/// Зависимости: [`source_position_is_external`]. Побочных эффектов нет;
/// паникует для не-внешней позиции (DCHECK эталона).
pub fn source_position_external_line(raw: i64) -> i32 {
    assert!(
        source_position_is_external(raw),
        "SourcePosition: ExternalLine только для внешней"
    );
    (((raw as u64) >> 1) & ((1 << 20) - 1)) as i32
}

/// File id внешней позиции (SourcePosition::ExternalFileId эталона).
///
/// Вход: сырое значение. Выход: 10-битный file id.
/// Зависимости: [`source_position_is_external`]. Побочных эффектов нет;
/// паникует для не-внешней позиции (DCHECK эталона).
pub fn source_position_external_file_id(raw: i64) -> i32 {
    assert!(
        source_position_is_external(raw),
        "SourcePosition: ExternalFileId только для внешней"
    );
    (((raw as u64) >> 21) & ((1 << 10) - 1)) as i32
}

/// Обновляет битовое поле (BitField64::update эталона).
///
/// Вход: сырое значение, маска, сдвиг и новое значение. Выход: новое сырое.
/// Зависимости: нет. Побочных эффектов нет; паникует, если значение не
/// помещается в поле (CHECK BitField64::encode эталона).
fn update_bits(raw: i64, mask: u64, shift: u32, value: u64) -> i64 {
    assert!(
        value <= mask >> shift,
        "BitField: значение помещается в поле"
    );
    ((raw as u64 & !mask) | (value << shift)) as i64
}

/// Позиция с новым script_offset (SourcePosition::SetScriptOffset эталона).
///
/// Вход: сырое значение и script_offset не меньше −1. Выход: новое сырое
/// с сохранением external/inlining полей. Зависимости:
/// [`source_position_is_external`], [`update_bits`]. Побочных эффектов нет;
/// паникует для внешней позиции (DCHECK IsJavaScript эталона), при
/// script_offset < −1 и выходе за 30-битное поле.
pub fn source_position_with_script_offset(raw: i64, script_offset: i32) -> i64 {
    assert!(
        !source_position_is_external(raw),
        "SourcePosition: SetScriptOffset только для JavaScript"
    );
    assert!(
        script_offset >= -1,
        "SourcePosition: script_offset не меньше kNoSourcePosition"
    );
    update_bits(
        raw,
        ((1u64 << 30) - 1) << 1,
        1,
        (script_offset as i64 + 1) as u64,
    )
}

/// Позиция с новым inlining id (SourcePosition::SetInliningId эталона).
///
/// Вход: сырое значение и id не меньше −1. Выход: новое сырое.
/// Зависимости: [`update_bits`]. Побочных эффектов нет; паникует при id
/// меньше −1 или выходе за 16-битное поле.
pub fn source_position_with_inlining_id(raw: i64, inlining_id: i32) -> i64 {
    assert!(
        inlining_id >= -1,
        "SourcePosition: inlining_id не меньше kNotInlined"
    );
    update_bits(
        raw,
        ((1u64 << 16) - 1) << 31,
        31,
        (inlining_id as i64 + 1) as u64,
    )
}

/// Внешняя позиция с новой строкой (SourcePosition::SetExternalLine
/// эталона).
///
/// Вход: внешнее сырое значение и line в 20-битном поле. Выход: новое сырое.
/// Зависимости: [`source_position_is_external`], [`update_bits`]. Побочных
/// эффектов нет; паникует для не-внешней позиции и line вне поля.
pub fn source_position_with_external_line(raw: i64, line: i32) -> i64 {
    assert!(
        source_position_is_external(raw),
        "SourcePosition: SetExternalLine только для внешней"
    );
    assert!(
        (0..(1 << 20)).contains(&line),
        "SourcePosition: line в поле"
    );
    update_bits(raw, ((1u64 << 20) - 1) << 1, 1, line as u64)
}

/// Внешняя позиция с новым file_id (SourcePosition::SetExternalFileId
/// эталона).
///
/// Вход: внешнее сырое значение и file_id в 10-битном поле. Выход: новое
/// сырое. Зависимости: [`source_position_is_external`], [`update_bits`].
/// Побочных эффектов нет; паникует для не-внешней позиции и file_id вне
/// поля.
pub fn source_position_with_external_file_id(raw: i64, file_id: i32) -> i64 {
    assert!(
        source_position_is_external(raw),
        "SourcePosition: SetExternalFileId только для внешней"
    );
    assert!(
        (0..(1 << 10)).contains(&file_id),
        "SourcePosition: file_id в поле"
    );
    update_bits(raw, ((1u64 << 10) - 1) << 21, 21, file_id as u64)
}

/// Скриптовое смещение из сырой позиции (SourcePosition::ScriptOffset
/// эталона): 30-битное поле со сдвигом 1 минус один.
///
/// Вход: сырое значение. Выход: смещение скрипта.
/// Зависимости: [`source_position_is_external`].
/// Побочных эффектов нет; паникует для внешней позиции (DCHECK
/// IsJavaScript эталона).
pub fn source_position_script_offset(raw: i64) -> i32 {
    assert!(
        !source_position_is_external(raw),
        "SourcePosition: ScriptOffset только для JavaScript"
    );
    (((raw as u64) >> 1) & ((1u64 << 30) - 1)) as i32 - 1
}

/// Id инлайнинга из сырой позиции (SourcePosition::InliningId эталона):
/// 16-битное поле со сдвигом 31 минус один.
///
/// Вход: сырое значение. Выход: id или −1.
/// Зависимости: нет. Побочных эффектов нет.
pub fn source_position_inlining_id(raw: i64) -> i32 {
    (((raw as u64) >> 31) & 0xffff) as i32 - 1
}

/// Известна ли позиция (SourcePosition::IsKnown эталона): не равна
/// Unknown() с raw 0.
///
/// Вход: сырое значение. Выход: raw != 0.
/// Зависимости: нет. Побочных эффектов нет.
pub fn source_position_is_known(raw: i64) -> bool {
    raw != 0
}

/// Скриптовое смещение перед смещением кода (WasmCode::GetSourceOffsetBefore
/// эталона).
///
/// Вход: закодированная таблица и смещение кода. Выход: ScriptOffset
/// последней подходящей позиции.
/// Зависимости: [`get_source_position_before`],
/// [`source_position_script_offset`]. Побочных эффектов нет.
pub fn get_source_offset_before(source_positions: &[u8], code_offset: i32) -> i32 {
    source_position_script_offset(get_source_position_before(source_positions, code_offset))
}

/// Декодирует позицию инлайнинга (WasmCode::GetInliningPosition эталона).
///
/// Вход: байты inlining_positions и id. Выход: (int, bool, сырая
/// SourcePosition). Зависимости: нет. Побочные эффекты: нет; паникует на
/// обрезанном элементе и при переполнении смещения элемента. DCHECK начала
/// эталона сохранён, вторая проверка добавлена для безопасного чтения, а
/// checked_mul/checked_add заменяют переполнение size_t.
pub fn get_inlining_position(inlining_positions: &[u8], inlining_id: usize) -> (i32, bool, i64) {
    let Some(start) = INLINING_ELEMENT_SIZE.checked_mul(inlining_id) else {
        panic!("GetInliningPosition: смещение элемента без переполнения");
    };
    let Some(end) = start.checked_add(INLINING_ELEMENT_SIZE) else {
        panic!("GetInliningPosition: конец элемента без переполнения");
    };
    assert!(
        start <= inlining_positions.len(),
        "GetInliningPosition: начало в пределах"
    );
    assert!(
        end <= inlining_positions.len(),
        "GetInliningPosition: элемент целиком"
    );
    let mut offset = start;
    let first = i32::from_ne_bytes(
        inlining_positions[offset..offset + 4]
            .try_into()
            .expect("GetInliningPosition: int"),
    );
    offset += 4;
    let second = inlining_positions[offset] != 0;
    offset += 1;
    let raw = i64::from_ne_bytes(
        inlining_positions[offset..offset + 8]
            .try_into()
            .expect("GetInliningPosition: SourcePosition"),
    );
    (first, second, raw)
}

#[cfg(test)]
mod tests {
    use super::super::source_position_table::{
        FunctionEntryFilter, IterationFilter, PositionTableEntry, SourcePositionTableBuilder,
        SourcePositionTableIterator, K_FUNCTION_ENTRY_BYTECODE_OFFSET,
    };
    use super::*;

    /// Внешняя позиция и ScriptOffset для JavaScript-позиции.
    #[test]
    fn script_offsets() {
        assert!(source_position_is_external(201));
        assert!(!source_position_is_external(150));
        assert_eq!(source_position_script_offset(150), 74);
        assert_eq!(source_position_script_offset(0), -1);
        assert_eq!(source_position_inlining_id(0), -1);
        assert_eq!(source_position_inlining_id((6u64 << 31) as i64), 5);
        assert!(!source_position_is_known(0));
        assert!(source_position_is_known(150));
        let external = source_position_external(123, 7);
        assert_eq!(external, ((7i64 << 21) | (123i64 << 1) | 1));
        assert!(source_position_is_external(external));
        assert_eq!(source_position_external_line(external), 123);
        assert_eq!(source_position_external_file_id(external), 7);
        assert_eq!(source_position_inlining_id(external), -1);
        let updated = source_position_with_external_line(external, 5);
        assert_eq!(source_position_external_line(updated), 5);
        assert_eq!(source_position_external_file_id(updated), 7);
        let updated = source_position_with_external_file_id(updated, 9);
        assert_eq!(source_position_external_file_id(updated), 9);
        let external_with_inlining = source_position_with_inlining_id(external, 5);
        assert_eq!(source_position_inlining_id(external_with_inlining), 5);
        assert_eq!(source_position_external_line(external_with_inlining), 123);
        let with_inlining = source_position_with_inlining_id(0, 5);
        let javascript = source_position_with_script_offset(with_inlining, 100);
        assert_eq!(source_position_script_offset(javascript), 100);
        assert_eq!(source_position_inlining_id(javascript), 5);
        assert_eq!(source_position_with_script_offset(0, -1), 0);
        assert_eq!(source_position_with_inlining_id(0, -1), 0);
        assert_eq!(source_position_max_inlining_id(), (1 << 16) - 1);
        assert!(!source_position_is_inlined(external));
        assert!(source_position_is_inlined(with_inlining));
        assert!(!source_position_is_inlined(0));
        assert_eq!(source_position_unknown(), 0);
        assert!(source_position_is_javascript(0));
        assert!(!source_position_is_javascript(external));
        let created = source_position_new(100, 5);
        assert_eq!(source_position_script_offset(created), 100);
        assert_eq!(source_position_inlining_id(created), 5);
        assert!(source_position_is_javascript(created));
        assert!(source_position_is_known(created));
        assert_eq!(source_position_unknown(), source_position_new(-1, -1));
        let external = source_position_external(5, 6);
        let javascript = source_position_with_is_external(external, false);
        assert!(!source_position_is_external(javascript));
        let restored = source_position_with_is_external(javascript, true);
        assert_eq!(source_position_external_line(restored), 5);
        assert_eq!(source_position_external_file_id(restored), 6);
    }

    /// JSON внешней и JavaScript-позиции.
    #[test]
    fn json_positions() {
        let external = source_position_external(123, 7);
        assert_eq!(
            source_position_print_json(external),
            "{ \"line\" : 123,   \"fileId\" : 7,   \"inliningId\" : -1}"
        );
        let external_inlined = source_position_with_inlining_id(external, 5);
        assert_eq!(
            source_position_print_json(external_inlined),
            "{ \"line\" : 123,   \"fileId\" : 7,   \"inliningId\" : 5}"
        );
        let javascript =
            source_position_with_script_offset(source_position_with_inlining_id(0, 5), 100);
        assert_eq!(
            source_position_print_json(javascript),
            "{ \"scriptOffset\" : 100,   \"inliningId\" : 5}"
        );
    }

    /// Печать: внешняя, встроенная и обычная позиции.
    #[test]
    fn displays_positions() {
        assert_eq!(
            source_position_display(source_position_external(123, 7)),
            "<not inlined:123, 7>"
        );
        assert_eq!(
            source_position_display(source_position_with_script_offset(
                source_position_with_inlining_id(0, 5),
                100
            )),
            "<inlined(5):100>"
        );
        assert_eq!(
            source_position_display(source_position_with_script_offset(0, 100)),
            "<not inlined:100>"
        );
    }

    /// ScriptOffset внешней позиции нарушает DCHECK.
    #[test]
    #[should_panic]
    fn script_offset_external_panics() {
        let _ = source_position_script_offset(201);
    }

    /// GetSourceOffsetBefore берёт ScriptOffset последней подходящей записи.
    #[test]
    fn source_offset_before() {
        let mut builder = SourcePositionTableBuilder::new();
        builder.add_entry(PositionTableEntry {
            source_position: 0,
            code_offset: K_FUNCTION_ENTRY_BYTECODE_OFFSET,
            is_statement: true,
            is_breakable: true,
        });
        builder.add_position(5, 150, false, true);
        let bytes = builder.to_bytes();
        let iterator = SourcePositionTableIterator::new(
            &bytes,
            IterationFilter::JavaScriptOnly,
            FunctionEntryFilter::SkipFunctionEntry,
        );
        assert!(!iterator.done());
        assert_eq!(get_source_offset_before(&bytes, 6), 74);
    }

    /// GetInliningPosition читает элементы подряд и паникует на обрезанном.
    #[test]
    fn inlining_position() {
        let mut bytes = Vec::new();
        bytes.extend((-7i32).to_ne_bytes());
        bytes.push(1);
        bytes.extend(150i64.to_ne_bytes());
        bytes.extend(9i32.to_ne_bytes());
        bytes.push(0);
        bytes.extend(0i64.to_ne_bytes());
        assert_eq!(get_inlining_position(&bytes, 0), (-7, true, 150));
        assert_eq!(get_inlining_position(&bytes, 1), (9, false, 0));
    }

    /// Обрезанный элемент инлайнинга нарушает DCHECK.
    #[test]
    #[should_panic]
    fn inlining_position_truncated_panics() {
        let _ = get_inlining_position(&[0u8; 4], 0);
    }

    /// Начало за пределами буфера нарушает DCHECK эталона.
    #[test]
    #[should_panic]
    fn inlining_position_start_out_of_bounds_panics() {
        let _ = get_inlining_position(&[0u8; 4], 100);
    }

    /// Переполнение смещения элемента паникует.
    #[test]
    #[should_panic]
    fn inlining_position_overflow_panics() {
        let _ = get_inlining_position(&[0u8; 4], usize::MAX);
    }

    /// Переполнение конца элемента паникует.
    #[test]
    #[should_panic]
    fn inlining_position_end_overflow_panics() {
        let _ = get_inlining_position(&[0u8; 4], usize::MAX / super::INLINING_ELEMENT_SIZE);
    }

    /// ScriptOffset для внешней позиции нарушает DCHECK.
    #[test]
    #[should_panic]
    fn set_script_offset_external_panics() {
        let _ = source_position_with_script_offset(source_position_external(1, 1), 0);
    }

    /// ExternalLine для не-внешней позиции нарушает DCHECK.
    #[test]
    #[should_panic]
    fn set_external_line_javascript_panics() {
        let _ = source_position_with_external_line(0, 1);
    }

    /// Выход за 20-битное поле строки паникует.
    #[test]
    #[should_panic]
    fn set_external_line_out_of_range_panics() {
        let _ = source_position_with_external_line(source_position_external(1, 1), 1 << 20);
    }

    /// InliningId ниже −1 паникует.
    #[test]
    #[should_panic]
    fn set_inlining_id_below_min_panics() {
        let _ = source_position_with_inlining_id(0, -2);
    }

    /// ExternalFileId для не-внешней позиции нарушает DCHECK.
    #[test]
    #[should_panic]
    fn set_external_file_id_javascript_panics() {
        let _ = source_position_with_external_file_id(0, 1);
    }

    /// ExternalFileId вне 10-битного поля паникует.
    #[test]
    #[should_panic]
    fn set_external_file_id_out_of_range_panics() {
        let _ = source_position_with_external_file_id(source_position_external(1, 1), 1 << 10);
    }

    /// Отрицательная строка внешней позиции паникует.
    #[test]
    #[should_panic]
    fn set_external_line_negative_panics() {
        let _ = source_position_with_external_line(source_position_external(1, 1), -1);
    }

    /// ScriptOffset на верхней границе поля паникует (CHECK эталона).
    #[test]
    #[should_panic]
    fn set_script_offset_upper_bound_panics() {
        let _ = source_position_with_script_offset(0, (1 << 30) - 1);
    }

    /// InliningId на верхней границе поля паникует (CHECK эталона).
    #[test]
    #[should_panic]
    fn set_inlining_id_upper_bound_panics() {
        let _ = source_position_with_inlining_id(0, 1 << 16);
    }

    /// Конструктор позиции с script_offset ниже −1 паникует.
    #[test]
    #[should_panic]
    fn new_position_below_min_panics() {
        let _ = source_position_new(-2, 0);
    }
}
