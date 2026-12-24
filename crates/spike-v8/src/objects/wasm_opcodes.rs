//! Кодирование `WasmOpcode` (`wasm-opcodes.h`/`wasm-opcodes-inl.h`)
//! эталона R0: префиксы, извлечение префикса и relaxed SIMD.
//!
//! Вход: значение WasmOpcode u32 вызывающего слоя.
//! Выход: префиксный байт, предикаты.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! Таблицы имён/сигнатур операций (FOREACH_OPCODE) остаются следующему
//! слою; здесь только документированное кодирование.
//! Безопасности: unsafe нет.

/// Префикс GC-операций (FOREACH_PREFIX).
pub const K_GC_PREFIX: u8 = 0xfb;

/// local.get.
pub const K_EXPR_LOCAL_GET: u32 = 0x20;
/// local.set.
pub const K_EXPR_LOCAL_SET: u32 = 0x21;
/// local.tee.
pub const K_EXPR_LOCAL_TEE: u32 = 0x22;

/// Префикс numeric-операций.
pub const K_NUMERIC_PREFIX: u8 = 0xfc;
/// Префикс SIMD-операций.
pub const K_SIMD_PREFIX: u8 = 0xfd;
/// Префикс atomic-операций.
pub const K_ATOMIC_PREFIX: u8 = 0xfe;

/// Извлекает префиксный байт (ExtractPrefix эталона): для операций
/// больше 0xffff сдвиг на 12, иначе на 8 бит.
pub const fn extract_prefix(opcode: u32) -> u8 {
    if opcode > 0xffff {
        (opcode >> 12) as u8
    } else {
        (opcode >> 8) as u8
    }
}

/// Является ли значение префиксом (IsPrefixOpcode эталона).
pub const fn is_prefix_opcode(opcode: u32) -> bool {
    opcode == K_GC_PREFIX as u32
        || opcode == K_NUMERIC_PREFIX as u32
        || opcode == K_SIMD_PREFIX as u32
        || opcode == K_ATOMIC_PREFIX as u32
}

/// Relaxed SIMD-операция (IsRelaxedSimdOpcode эталона): префикс SIMD,
/// четвёртый ниббл 1, то есть диапазон [0xfd100, 0xfd1ff].
pub const fn is_relaxed_simd_opcode(opcode: u32) -> bool {
    (opcode & 0xfff00) == 0xfd100
}

#[cfg(test)]
mod tests {
    use super::super::wasm_opcodes::*;

    /// Кодирует префиксную операцию по правилам эталона (обратная к
    /// ExtractPrefix).
    fn encode(prefix: u8, opcode: u16) -> u32 {
        if opcode <= 0xff {
            (u32::from(prefix) << 8) | u32::from(opcode)
        } else {
            (u32::from(prefix) << 12) | u32::from(opcode)
        }
    }

    /// Проверяет извлечение префикса для обычных и префиксных операций.
    #[test]
    fn extracts_prefix() {
        assert_eq!(K_GC_PREFIX, 0xfb);
        assert_eq!(K_NUMERIC_PREFIX, 0xfc);
        assert_eq!(K_SIMD_PREFIX, 0xfd);
        assert_eq!(K_ATOMIC_PREFIX, 0xfe);
        // Обычная операция: префикс 0.
        assert_eq!(extract_prefix(0x6a), 0);
        // Короткая префиксная операция.
        assert_eq!(extract_prefix(encode(0xfd, 0x0b)), 0xfd);
        // Длинная префиксная операция (relaxed simd).
        assert_eq!(extract_prefix(encode(0xfd, 0x105)), 0xfd);
        for prefix in [0xfb, 0xfc, 0xfd, 0xfe] {
            for opcode in [0u16, 1, 0xff, 0x100, 0xfff] {
                assert_eq!(extract_prefix(encode(prefix, opcode)), prefix);
            }
        }
    }

    /// Проверяет предикат префиксных операций.
    #[test]
    fn recognizes_prefix_opcode() {
        for prefix in [0xfb, 0xfc, 0xfd, 0xfe] {
            assert!(is_prefix_opcode(prefix));
        }
        assert!(!is_prefix_opcode(0x0a));
        assert!(!is_prefix_opcode(0xfa));
        assert!(!is_prefix_opcode(0xff));
    }

    /// Проверяет диапазон relaxed SIMD: [0xfd100, 0xfd1ff].
    #[test]
    fn is_relaxed_simd() {
        assert_eq!(K_SIMD_PREFIX, 0xfd);
        assert!(is_relaxed_simd_opcode(0xfd100));
        assert!(is_relaxed_simd_opcode(0xfd1ff));
        assert!(!is_relaxed_simd_opcode(0xfd0ff));
        assert!(!is_relaxed_simd_opcode(0xfd200));
        assert!(!is_relaxed_simd_opcode(0x0b));
    }
}
