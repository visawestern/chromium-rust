//! `FindNameSection`, `DecodeNameMapInternal` и `DecodeFunctionNames`
//! (`module-decoder.cc`) эталона R0: имена функций из секции имён.
//!
//! Вход: wire-байты модуля.
//! Выход: карта index→WireBytesRef имени (AdaptiveMap).
//! Зависимости: [`super::wasm_section_iterator`],
//! [`super::wasm_adaptive_map`], [`super::wasm_decoder_leb`],
//! [`super::wasm_module_primitives`], [`super::wasm_constants`],
//! [`crate::base::unicode`].
//! Побочные эффекты: заполняет и завершает карту.
//! Декодер эталона моделируется позицией в срезе; ошибки останавливают
//! разбор, как decoder.failed().
//! Безопасности: unsafe нет.


use super::wasm_adaptive_map::AdaptiveMap;
use super::wasm_constants::K_NAME_SECTION_CODE;
use super::wasm_decoder_leb::read_leb_u32;
use super::wasm_module_primitives::WireBytesRef;
use super::wasm_section_iterator::WasmSectionIterator;
use crate::base::unicode::is_valid_utf8_of;

/// Размер заголовка модуля (kModuleHeaderSize).
pub const K_MODULE_HEADER_SIZE: usize = 8;
/// Код function-подсекции имён (NameSectionKindCode::kFunctionCode).
pub const K_NAME_SECTION_FUNCTION_CODE: u8 = 1;

/// Сохранять ли пустые имена.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyNames {
    /// Сохранять (kAllowNames).
    Allow,
    /// Пропускать (kSkipNames).
    Skip,
}

/// Читает LEB-u32, продвигая позицию; None при ошибке.
fn read_u32_of(wire_bytes: &[u8], position: &mut usize) -> Option<u32> {
    let result = read_leb_u32(&wire_bytes[*position..]).ok()?;
    *position += result.length as usize;
    Some(result.value)
}

/// Читает строку: LEB-длину и байты (consume_string без валидации UTF-8);
/// позиция после строки, ссылка абсолютная.
fn consume_string_of(wire_bytes: &[u8], position: &mut usize) -> Option<WireBytesRef> {
    let length = read_u32_of(wire_bytes, position)?;
    let start = *position;
    if wire_bytes.len() - start < length as usize {
        return None;
    }
    *position += length as usize;
    Some(WireBytesRef::new(start as u32, length))
}

/// FindNameSection эталона: пропускает заголовок модуля и секции до секции
/// имён; возвращает абсолютную позицию её payload (после строки имени).
pub fn find_name_section_of(wire_bytes: &[u8]) -> Option<usize> {
    if wire_bytes.len() < K_MODULE_HEADER_SIZE {
        return None;
    }
    let mut iter = WasmSectionIterator::new(&wire_bytes[K_MODULE_HEADER_SIZE..]);
    while iter.more() {
        let header = iter.next_section().ok()??;
        if header.section_code == K_NAME_SECTION_CODE {
            return Some(K_MODULE_HEADER_SIZE + header.payload_start);
        }
    }
    None
}

/// DecodeNameMapInternal эталона: count пар index→имя; отбрасываются индекс
/// сверх kMaxKey, пустое имя при Skip и невалидный UTF-8; карта
/// завершается в любом случае.
pub fn decode_name_map_internal(
    target: &mut AdaptiveMap<WireBytesRef>,
    wire_bytes: &[u8],
    position: &mut usize,
    empty_names: EmptyNames,
) {
    let Some(count) = read_u32_of(wire_bytes, position) else {
        target.finish_initialization();
        return;
    };
    for _ in 0..count {
        let Some(index) = read_u32_of(wire_bytes, position) else {
            break;
        };
        let Some(name) = consume_string_of(wire_bytes, position) else {
            break;
        };
        if index > AdaptiveMap::<WireBytesRef>::K_MAX_KEY {
            continue;
        }
        if matches!(empty_names, EmptyNames::Skip) && name.is_empty() {
            continue;
        }
        if !is_valid_utf8_of(&wire_bytes[name.offset() as usize..name.end_offset() as usize]) {
            continue;
        }
        target.put(index, name);
    }
    target.finish_initialization();
}

/// DecodeFunctionNames эталона: находит секцию имён, идёт по подсекциям
/// (varuint7 имя типа), пропускает чужие, разбирает первую function-подсекцию
/// с разрешёнными пустыми именами и останавливается.
pub fn decode_function_names(wire_bytes: &[u8], names: &mut AdaptiveMap<WireBytesRef>) {
    let Some(mut position) = find_name_section_of(wire_bytes) else {
        return;
    };
    while position < wire_bytes.len() {
        let name_type = wire_bytes[position];
        position += 1;
        if name_type & 0x80 != 0 {
            break;
        }
        let Some(payload_length) = read_u32_of(wire_bytes, &mut position) else {
            break;
        };
        let payload_length = payload_length as usize;
        if wire_bytes.len() - position < payload_length {
            break;
        }
        if name_type != K_NAME_SECTION_FUNCTION_CODE {
            position += payload_length;
            continue;
        }
        decode_name_map_internal(names, wire_bytes, &mut position, EmptyNames::Allow);
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_adaptive_map::AdaptiveMap;
    use super::super::wasm_function_names::*;
    use super::super::wasm_module_primitives::WireBytesRef;

    /// Кодирует u32 как LEB.
    fn leb32(mut value: u32) -> Vec<u8> {
        let mut out = Vec::new();
        while value >= 0x80 {
            out.push((value as u8 & 0x7f) | 0x80);
            value >>= 7;
        }
        out.push(value as u8);
        out
    }

    /// Заголовок модуля.
    fn header() -> Vec<u8> {
        vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00]
    }

    /// Модуль с секцией имён: function-подсекция с payload имён.
    fn module_with_function_names(names_payload: &[u8]) -> Vec<u8> {
        let mut subsection = vec![0x01];
        subsection.extend(leb32(names_payload.len() as u32));
        subsection.extend_from_slice(names_payload);
        let mut section_payload = vec![0x04];
        section_payload.extend_from_slice(b"name");
        section_payload.extend(subsection);
        let mut module = header();
        module.push(0x00);
        module.extend(leb32(section_payload.len() as u32));
        module.extend(section_payload);
        module
    }

    /// Байты имени по ссылке.
    fn name_bytes<'a>(module: &'a [u8], reference: &WireBytesRef) -> &'a [u8] {
        &module[reference.offset() as usize..reference.end_offset() as usize]
    }

    /// Payload имён: 5 записей, включая пустую, сверх kMaxKey, невалидный
    /// UTF-8 и отбрасываемые.
    fn names_payload() -> Vec<u8> {
        let mut payload = leb32(5);
        payload.extend(leb32(3));
        payload.extend(leb32(3));
        payload.extend_from_slice(b"foo");
        payload.extend(leb32(0));
        payload.extend(leb32(0));
        payload.extend(leb32(10_000_001));
        payload.extend(leb32(3));
        payload.extend_from_slice(b"big");
        payload.extend(leb32(4));
        payload.extend(leb32(1));
        payload.push(0xFF);
        payload.extend(leb32(5));
        payload.extend(leb32(3));
        payload.extend_from_slice(b"bar");
        payload
    }

    /// Поиск секции имён: без неё None, с предшествующей type-секцией
    /// абсолютная позиция payload.
    #[test]
    fn finds_name_section() {
        assert_eq!(find_name_section_of(&header()), None);
        let mut module = header();
        module.extend_from_slice(&[0x01, 0x02, 0xAA, 0xBB]);
        let names = module_with_function_names(&names_payload());
        module.extend_from_slice(&names[8..]);
        // Payload имени: 8 (заголовок) + 4 (type-секция) + 2 (код и длина
        // секции имён) + 5 (строка "name").
        assert_eq!(find_name_section_of(&module), Some(8 + 4 + 2 + 5));
    }

    /// Разбор имён функций: пустое имя сохраняется, сверх kMaxKey и
    /// невалидный UTF-8 отбрасываются.
    #[test]
    fn decodes_function_names() {
        let module = module_with_function_names(&names_payload());
        let mut names = AdaptiveMap::<WireBytesRef>::new();
        decode_function_names(&module, &mut names);
        assert!(names.is_set());
        assert_eq!(name_bytes(&module, names.get(3).expect("foo")), b"foo");
        assert_eq!(names.get(0).expect("пустое имя").length(), 0);
        assert_eq!(names.get(10_000_001), None);
        assert_eq!(names.get(4), None);
        assert_eq!(name_bytes(&module, names.get(5).expect("bar")), b"bar");
        assert_eq!(names.get(9), None);
    }

    /// Вариант Skip: пустые имена не сохраняются.
    #[test]
    fn skips_empty_names() {
        let module = module_with_function_names(&names_payload());
        let mut position = find_name_section_of(&module).expect("секция имён");
        // Заголовок подсекции: id и LEB-длина.
        assert_eq!(module[position], 0x01);
        position += 1;
        let payload_len = module[position] as usize;
        position += 1;
        assert_eq!(payload_len, names_payload().len());
        let mut names = AdaptiveMap::<WireBytesRef>::new();
        decode_name_map_internal(&mut names, &module, &mut position, EmptyNames::Skip);
        assert!(names.is_set());
        assert_eq!(names.get(0), None);
        assert!(names.get(3).is_some());
    }

    /// Обрезанное имя: разбор останавливается, карта всё равно
    /// завершается, прочитанное до ошибки сохраняется.
    #[test]
    fn truncated_name_stops() {
        let mut payload = leb32(2);
        payload.extend(leb32(7));
        payload.extend(leb32(2));
        payload.extend_from_slice(b"ok");
        payload.extend(leb32(8));
        // Заявлено 5 байт, а есть только 1.
        payload.extend(leb32(5));
        payload.push(b'x');
        let module = module_with_function_names(&payload);
        let mut names = AdaptiveMap::<WireBytesRef>::new();
        decode_function_names(&module, &mut names);
        assert!(names.is_set());
        assert_eq!(name_bytes(&module, names.get(7).expect("ok")), b"ok");
        assert_eq!(names.get(8), None);
    }

    /// Нет секции имён: карта остаётся в фазе инициализации (как в
    /// эталоне).
    #[test]
    fn missing_name_section_leaves_map_unfinished() {
        let module = header();
        let mut names = AdaptiveMap::<WireBytesRef>::new();
        decode_function_names(&module, &mut names);
        assert!(!names.is_set());
        assert_eq!(names.get(0), None);
    }
}
