//! Порт `wasm::LEBHelper` (`src/wasm/leb-helper.h`) эталона R0: запись и
//! чтение LEB128.
//!
//! Вход: значения u32/i32/u64/i64 или байтовый источник.
//! Выход: байты LEB или прочитанное значение с продвинутым источником.
//! Зависимости: нет.
//! Побочные эффекты: пишет в `Vec`, продвигает срез-источник.
//! Источник в эталоне `const uint8_t**`, здесь `&mut &[u8]`; буфер записи
//! `uint8_t**`, здесь `&mut Vec<u8>`.
//! Безопасности: unsafe нет; паника при нехватке байтов источника.


/// Размер дополненного varint32.
pub const K_PADDED_VAR_INT32_SIZE: usize = 5;
/// Максимальный размер varint32.
pub const K_MAX_VAR_INT32_SIZE: usize = 5;
/// Максимальный размер varint64.
pub const K_MAX_VAR_INT64_SIZE: usize = 10;

/// Записывает беззнаковый LEB32.
pub fn write_u32v(dest: &mut Vec<u8>, mut val: u32) {
    while val >= 0x80 {
        dest.push(0x80 | (val & 0x7F) as u8);
        val >>= 7;
    }
    dest.push((val & 0x7F) as u8);
}

/// Записывает знаковый LEB32 (с предотвращением знакового расширения).
pub fn write_i32v(dest: &mut Vec<u8>, mut val: i32) {
    if val >= 0 {
        while val >= 0x40 {
            dest.push(0x80 | (val & 0x7F) as u8);
            val >>= 7;
        }
        dest.push((val & 0xFF) as u8);
    } else {
        while (val >> 6) != -1 {
            dest.push(0x80 | (val & 0x7F) as u8);
            val >>= 7;
        }
        dest.push((val & 0x7F) as u8);
    }
}

/// Записывает беззнаковый LEB64.
pub fn write_u64v(dest: &mut Vec<u8>, mut val: u64) {
    while val >= 0x80 {
        dest.push(0x80 | (val & 0x7F) as u8);
        val >>= 7;
    }
    dest.push((val & 0x7F) as u8);
}

/// Записывает знаковый LEB64.
pub fn write_i64v(dest: &mut Vec<u8>, mut val: i64) {
    if val >= 0 {
        while val >= 0x40 {
            dest.push(0x80 | (val & 0x7F) as u8);
            val >>= 7;
        }
        dest.push((val & 0xFF) as u8);
    } else {
        while (val >> 6) != -1 {
            dest.push(0x80 | (val & 0x7F) as u8);
            val >>= 7;
        }
        dest.push((val & 0x7F) as u8);
    }
}

/// Читает следующий байт источника, продвигая его.
fn next_byte(src: &mut &[u8]) -> u8 {
    let (byte, rest) = src.split_first().expect("LEB: байт источника есть");
    let byte = *byte;
    *src = rest;
    byte
}

/// Читает беззнаковый LEB32, продвигая источник.
pub fn read_u32v(src: &mut &[u8]) -> u32 {
    let mut shift = 0u32;
    let mut byte = next_byte(src);
    let mut result = u32::from(byte & 0x7f);
    while byte & 0x80 != 0 {
        byte = next_byte(src);
        shift += 7;
        assert!(shift <= 28, "read_u32v: сдвиг не больше 28");
        result |= u32::from(byte & 0x7f) << shift;
    }
    result
}

/// Размер значения как LEB32.
pub fn sizeof_u32v(mut val: usize) -> usize {
    let mut size = 0;
    loop {
        size += 1;
        val >>= 7;
        if val == 0 {
            break;
        }
    }
    size
}

/// Размер значения как знаковый LEB32.
pub fn sizeof_i32v(mut val: i32) -> usize {
    let mut size = 1;
    if val >= 0 {
        while val >= 0x40 {
            size += 1;
            val >>= 7;
        }
    } else {
        while (val >> 6) != -1 {
            size += 1;
            val >>= 7;
        }
    }
    size
}

/// Размер значения как беззнаковый LEB64.
pub fn sizeof_u64v(mut val: u64) -> usize {
    let mut size = 0;
    loop {
        size += 1;
        val >>= 7;
        if val == 0 {
            break;
        }
    }
    size
}

#[cfg(test)]
mod tests {
    use super::super::wasm_leb_helper::*;

    /// Проверяет запись беззнаковых LEB32/LEB64.
    #[test]
    fn write_unsigned() {
        let mut out = Vec::new();
        write_u32v(&mut out, 0);
        assert_eq!(out, vec![0x00]);
        let mut out = Vec::new();
        write_u32v(&mut out, 127);
        assert_eq!(out, vec![0x7F]);
        let mut out = Vec::new();
        write_u32v(&mut out, 128);
        assert_eq!(out, vec![0x80, 0x01]);
        let mut out = Vec::new();
        write_u32v(&mut out, 624485);
        assert_eq!(out, vec![0xE5, 0x8E, 0x26]);
        let mut out = Vec::new();
        write_u64v(&mut out, u64::MAX);
        assert_eq!(out.len(), 10);
    }

    /// Проверяет запись знаковых LEB32/LEB64.
    #[test]
    fn write_signed() {
        let mut out = Vec::new();
        write_i32v(&mut out, 0);
        assert_eq!(out, vec![0x00]);
        let mut out = Vec::new();
        write_i32v(&mut out, 63);
        assert_eq!(out, vec![0x3F]);
        let mut out = Vec::new();
        write_i32v(&mut out, 64);
        assert_eq!(out, vec![0xC0, 0x00]);
        let mut out = Vec::new();
        write_i32v(&mut out, -1);
        assert_eq!(out, vec![0x7F]);
        let mut out = Vec::new();
        write_i32v(&mut out, -65);
        assert_eq!(out, vec![0xBF, 0x7F]);
        let mut out = Vec::new();
        write_i64v(&mut out, i64::MIN);
        assert_eq!(out.len(), 10);
    }

    /// Проверяет чтение LEB32 и продвижение источника.
    #[test]
    fn read_unsigned() {
        let bytes = [0xE5, 0x8E, 0x26, 0xAA];
        let mut src = &bytes[..];
        assert_eq!(read_u32v(&mut src), 624485);
        assert_eq!(src, &[0xAA]);
        let mut src = &[0x00u8][..];
        assert_eq!(read_u32v(&mut src), 0);
    }

    /// Проверяет круговой обход запись→чтение для нескольких значений.
    #[test]
    fn roundtrip_u32() {
        for value in [0u32, 1, 127, 128, 624485, u32::MAX] {
            let mut out = Vec::new();
            write_u32v(&mut out, value);
            let mut src = &out[..];
            assert_eq!(read_u32v(&mut src), value);
            assert!(src.is_empty());
        }
    }

    /// Проверяет размеры LEB32/LEB64.
    #[test]
    fn sizes() {
        assert_eq!(sizeof_u32v(0), 1);
        assert_eq!(sizeof_u32v(127), 1);
        assert_eq!(sizeof_u32v(128), 2);
        assert_eq!(sizeof_u32v(u32::MAX as usize), 5);
        assert_eq!(sizeof_i32v(0), 1);
        assert_eq!(sizeof_i32v(63), 1);
        assert_eq!(sizeof_i32v(64), 2);
        assert_eq!(sizeof_i32v(-1), 1);
        assert_eq!(sizeof_i32v(-65), 2);
        assert_eq!(sizeof_u64v(0), 1);
        assert_eq!(sizeof_u64v(u64::MAX), 10);
        let mut out = Vec::new();
        write_u32v(&mut out, 624485);
        assert_eq!(sizeof_u32v(624485), out.len());
    }
}
