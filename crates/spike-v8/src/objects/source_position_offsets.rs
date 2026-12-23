//! `SourcePosition::ScriptOffset`, `WasmCode::GetSourceOffsetBefore` и
//! `WasmCode::GetInliningPosition` (`source-position.h`,
//! `wasm-code-manager.cc`) эталона R0.
//!
//! Вход: сырая позиция, закодированная таблица позиций и смещение кода либо
//! байты inlining-позиций и id.
//! Выход: внешняя ли позиция, скриптовое смещение, смещение перед кодом,
//! id инлайнинга, известность позиции, декодированная inlining-позиция.
//! Зависимости: [`super::source_position_table`].
//! Побочные эффекты: нет.
//! Поля SourcePosition: 1 бит external, 30 бит script_offset со сдвигом 1,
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

/// Внешняя позиция из строки и file id (SourcePosition::External эталона).
///
/// Вход: неотрицательные line (< 2^20) и file_id (< 2^10). Выход: сырое
/// значение с external-битом и inlining id −1.
/// Зависимости: нет. Побочных эффектов нет; паникует при выходе за поле.
pub fn source_position_external(line: i32, file_id: i32) -> i64 {
    assert!((0..(1 << 20)).contains(&line), "SourcePosition: line в поле");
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
    use super::*;
    use super::super::source_position_table::{
        FunctionEntryFilter, IterationFilter, PositionTableEntry, SourcePositionTableBuilder,
        SourcePositionTableIterator, K_FUNCTION_ENTRY_BYTECODE_OFFSET,
    };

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
        assert!(source_position_is_external(external));
        assert_eq!(source_position_external_line(external), 123);
        assert_eq!(source_position_external_file_id(external), 7);
        assert_eq!(source_position_inlining_id(external), -1);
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
}
