//! Порт `PrintSignature` (`wasm-module.cc`) эталона R0: печать канонической
//! сигнатуры в буфер.
//!
//! Вход: буфер, каноническая сигнатура и разделитель.
//! Выход: число записанных символов без завершающего нуля.
//! Зависимости: [`super::wasm_function_signature`],
//! [`super::wasm_canonical_value_type`], [`super::wasm_value_kind`].
//! Побочные эффекты: пишет в буфер и завершает его нулём (если буфер не пуст).
//! Буфер `base::Vector<char>` эталона моделируется срезом `&mut [u8]`;
//! последний байт всегда остаётся под завершающий ноль; разделитель `char`
//! моделируется `u8` (на практике ASCII).
//! Безопасности: unsafe нет.

use super::wasm_function_signature::CanonicalSignature;

/// Дописывает символ, оставляя последний байт под завершающий ноль.
///
/// Вход: буфер, счётчик записанного и байт символа. Выход: нет.
/// Зависимости: нет. Побочные эффекты: изменяет буфер и счётчик.
fn append_char(buffer: &mut [u8], written: &mut usize, value: u8) {
    if buffer.len() - *written == 1 {
        return;
    }
    buffer[*written] = value;
    *written += 1;
}

/// Печатает сигнатуру в буфер (PrintSignature эталона).
///
/// Вход: буфер, каноническая сигнатура и разделитель. Выход: число
/// записанных символов без нуля; буфер всегда завершается нулём, если он не
/// пуст. Зависимости: [`CanonicalSignature`],
/// [`CanonicalValueType::short_name`](super::wasm_canonical_value_type::CanonicalValueType::short_name).
/// Побочные эффекты: изменяет буфер.
pub fn print_signature(
    buffer: &mut [u8],
    signature: &CanonicalSignature,
    delimiter: u8,
) -> usize {
    if buffer.is_empty() {
        return 0;
    }
    let mut written = 0;
    for parameter in signature.parameters() {
        append_char(buffer, &mut written, parameter.short_name() as u8);
    }
    append_char(buffer, &mut written, delimiter);
    for result in signature.returns() {
        append_char(buffer, &mut written, result.short_name() as u8);
    }
    buffer[written] = 0;
    written
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_function_signature::CanonicalSignature;
    use super::super::wasm_print_signature::*;
    use super::super::wasm_value_type::NumericKind;

    /// Сигнатура (i32, f64) -> i32.
    fn signature() -> CanonicalSignature {
        CanonicalSignature::build(
            &[CanonicalValueType::primitive(NumericKind::K_I32)],
            &[
                CanonicalValueType::primitive(NumericKind::K_I32),
                CanonicalValueType::primitive(NumericKind::K_F64),
            ],
        )
    }

    /// Печать в достаточный буфер: короткие имена, разделитель и ноль.
    #[test]
    fn prints_signature() {
        let mut buffer = [0xAAu8; 16];
        let written = print_signature(&mut buffer, &signature(), b':');
        assert_eq!(written, 4);
        assert_eq!(&buffer[..5], b"id:i\0");
    }

    /// Пустой буфер и буфер из одного байта ничего не печатают.
    #[test]
    fn handles_tiny_buffers() {
        let mut empty: [u8; 0] = [];
        assert_eq!(print_signature(&mut empty, &signature(), b':'), 0);

        let mut one = [0xAAu8; 1];
        assert_eq!(print_signature(&mut one, &signature(), b':'), 0);
        assert_eq!(one[0], 0);
    }

    /// При нехватке места печать усекается и всегда завершается нулём.
    #[test]
    fn truncates_and_terminates() {
        let mut buffer = [0xAAu8; 3];
        let written = print_signature(&mut buffer, &signature(), b':');
        assert_eq!(written, 2);
        assert_eq!(buffer, [b'i', b'd', 0]);
    }
}
