//! `EmitSection`/`FixupSection` и вспомогательные `ZoneBuffer::reserve_u32v`/
//! `patch_u32v`/`write_string` (`wasm-module-builder.cc/.h`) эталона R0.
//!
//! Вход: код секции либо начало зарезервированного varint и значение.
//! Выход: смещение зарезервированного varint или пропатченные байты.
//! Зависимости: [`super::wasm_leb_helper`].
//! Побочные эффекты: дописывает и меняет байты буфера.
//! ZoneBuffer моделируется `Vec<u8>`/срезом; offset равен длине.
//! Безопасности: unsafe нет.

use super::wasm_leb_helper::{write_u32v, K_MAX_VAR_INT32_SIZE, K_PADDED_VAR_INT32_SIZE};

/// Пишет строку с LEB-длиной (ZoneBuffer::write_string эталона).
///
/// Вход: буфер и байты строки. Выход: нет. Зависимости: [`write_u32v`].
/// Побочные эффекты: дописывает длину и байты.
pub fn write_string(buffer: &mut Vec<u8>, name: &[u8]) {
    write_u32v(buffer, string_length(name.len()));
    buffer.extend_from_slice(name);
}

/// Длина строки как u32 (DCHECK_EQ эталона).
///
/// Вход: длина в байтах. Выход: та же длина u32. Зависимости: нет.
/// Побочных эффектов нет; паникует при длине больше u32::MAX.
fn string_length(length: usize) -> u32 {
    u32::try_from(length).expect("write_string: длина помещается в u32")
}

/// Резервирует место под padded u32v (ZoneBuffer::reserve_u32v).
///
/// Вход: буфер. Выход: смещение резерва. Зависимости:
/// [`K_MAX_VAR_INT32_SIZE`]. Побочные эффекты: увеличивает буфер на 5
/// нулевых байт.
pub fn reserve_u32v(buffer: &mut Vec<u8>) -> usize {
    let offset = buffer.len();
    buffer.resize(offset + K_MAX_VAR_INT32_SIZE, 0);
    offset
}

/// Патчит padded u32v по смещению (ZoneBuffer::patch_u32v).
///
/// Вход: буфер, смещение и значение. Выход: нет. Зависимости:
/// [`K_PADDED_VAR_INT32_SIZE`]. Побочные эффекты: меняет 5 байт буфера;
/// паникует, если резерв выходит за границы буфера.
pub fn patch_u32v(buffer: &mut [u8], offset: usize, mut value: u32) {
    assert!(
        offset + K_PADDED_VAR_INT32_SIZE <= buffer.len(),
        "patch_u32v: резерв в пределах буфера"
    );
    for position in 0..K_PADDED_VAR_INT32_SIZE {
        let next = value >> 7;
        let out = (value & 0x7f) as u8;
        if position != K_PADDED_VAR_INT32_SIZE - 1 {
            buffer[offset + position] = 0x80 | out;
            value = next;
        } else {
            buffer[offset + position] = out;
        }
    }
}

/// Пишет код секции и placeholder длины (EmitSection эталона).
///
/// Вход: код секции и буфер. Выход: смещение placeholder для
/// [`fixup_section`]. Зависимости: [`reserve_u32v`].
/// Побочные эффекты: дописывает код и 5 байт резерва.
pub fn emit_section(code: u8, buffer: &mut Vec<u8>) -> usize {
    buffer.push(code);
    reserve_u32v(buffer)
}

/// Патчит длину секции (FixupSection эталона).
///
/// Вход: буфер и смещение из [`emit_section`]. Выход: нет.
/// Зависимости: [`patch_u32v`]. Побочные эффекты: меняет placeholder на
/// длину содержимого после него; паникует при смещении без пяти байт.
pub fn fixup_section(buffer: &mut [u8], start: usize) {
    let value = (buffer.len() - start - K_PADDED_VAR_INT32_SIZE) as u32;
    patch_u32v(buffer, start, value);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Секция с двумя байтами содержимого патчится padded-длиной.
    #[test]
    fn emits_and_fixes_section() {
        let mut buffer = Vec::new();
        let start = emit_section(0x0a, &mut buffer);
        assert_eq!(start, 1);
        assert_eq!(buffer.len(), 6);
        buffer.extend([0xAA, 0xBB]);
        fixup_section(&mut buffer, start);
        assert_eq!(
            buffer,
            vec![0x0a, 0x82, 0x80, 0x80, 0x80, 0x00, 0xAA, 0xBB]
        );
    }

    /// Строка пишется с LEB-длиной.
    #[test]
    fn writes_string() {
        let mut buffer = Vec::new();
        write_string(&mut buffer, b"name");
        assert_eq!(buffer, b"\x04name");
        let mut empty = Vec::new();
        write_string(&mut empty, b"");
        assert_eq!(empty, vec![0]);
    }

    /// Длина строки больше u32::MAX паникует.
    #[test]
    #[should_panic]
    fn string_length_overflow_panics() {
        let _ = string_length(u32::MAX as usize + 1);
    }

    /// Padded-кодирование крайнего значения.
    #[test]
    fn patches_max_value() {
        let mut buffer = vec![0u8; 5];
        patch_u32v(&mut buffer, 0, u32::MAX);
        assert_eq!(buffer, vec![0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
    }
}
