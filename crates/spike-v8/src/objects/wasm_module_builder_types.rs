//! `WriteHeapType`/`WriteValueType` (`wasm-module-builder.cc`) эталона R0:
//! запись кодировки wasm-типа в буфер.
//!
//! Вход: буфер и ValueType (heap-тип).
//! Выход: байты кодировки в буфере.
//! Зависимости: [`super::wasm_heap_type`], [`super::wasm_leb_helper`],
//! [`super::wasm_constants`], [`super::wasm_value_type_encoding`].
//! Побочные эффекты: дописывает байты в буфер.
//! ZoneBuffer эталона моделируется `Vec<u8>`.
//! Безопасности: unsafe нет.

use super::wasm_constants::{K_EXACT_CODE, K_SHARED_FLAG_CODE};
use super::wasm_heap_type::heap_type_code_of;
use super::wasm_leb_helper::write_i32v;
use super::wasm_value_type::ValueType;
use super::wasm_value_type_encoding::{
    encoding_needs_exact_of, encoding_needs_heap_type_of, encoding_needs_shared_of,
    value_type_code_of,
};

/// Пишет heap-тип (WriteHeapType эталона).
///
/// Вход: буфер и тип. Выход: нет. Зависимости: [`encoding_needs_exact_of`],
/// [`heap_type_code_of`]. Побочные эффекты: дописывает exact-код и LEB-код.
pub fn write_heap_type(buffer: &mut Vec<u8>, type_of: ValueType) {
    if encoding_needs_exact_of(type_of) {
        buffer.push(K_EXACT_CODE);
    }
    write_i32v(buffer, heap_type_code_of(type_of));
}

/// Пишет value-тип (WriteValueType эталона).
///
/// Вход: буфер и тип. Выход: нет. Зависимости: [`value_type_code_of`],
/// [`encoding_needs_shared_of`], [`encoding_needs_heap_type_of`],
/// [`write_heap_type`]. Побочные эффекты: дописывает код, shared-флаг и
/// heap-тип.
pub fn write_value_type(buffer: &mut Vec<u8>, type_of: ValueType) {
    buffer.push(value_type_code_of(type_of));
    if encoding_needs_shared_of(type_of) {
        buffer.push(K_SHARED_FLAG_CODE);
    }
    if encoding_needs_heap_type_of(type_of) {
        write_heap_type(buffer, type_of);
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_module_builder_types::*;
    use super::super::wasm_module_primitives::CanonicalTypeIndex;
    use super::super::wasm_value_type::{
        Exactness, GenericKind, NumericKind, RefTypeKind, SharedFlag, ValueType,
    };

    /// Числовой тип и абстрактная func-ссылка пишутся одним кодом.
    #[test]
    fn writes_simple_types() {
        let mut buffer = Vec::new();
        write_value_type(&mut buffer, ValueType::primitive(NumericKind::K_I32));
        assert_eq!(buffer, vec![0x7f]);

        let func = ValueType::generic(
            GenericKind::K_FUNC,
            super::super::wasm_value_type::Nullability::Nullable,
            SharedFlag::Unshared,
        );
        let mut buffer = Vec::new();
        write_value_type(&mut buffer, func);
        assert_eq!(buffer, vec![0x70]);
    }

    /// Shared-флаг и heap-тип абстрактной ссылки.
    #[test]
    fn writes_shared_heap_type() {
        let func = ValueType::generic(
            GenericKind::K_FUNC,
            super::super::wasm_value_type::Nullability::Nullable,
            SharedFlag::Shared,
        );
        let mut buffer = Vec::new();
        write_value_type(&mut buffer, func);
        assert_eq!(buffer, vec![0x63, 0x65, 0x70]);
    }

    /// Exact-индекс кодируется exact-кодом и LEB-индексом.
    #[test]
    fn writes_exact_index() {
        let indexed = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(3),
            SharedFlag::Unshared,
            RefTypeKind::Struct,
        )
        .as_exact(Exactness::Exact)
        .value_type();
        let mut buffer = Vec::new();
        write_value_type(&mut buffer, indexed);
        assert_eq!(buffer, vec![0x63, 0x62, 3]);

        let mut buffer = Vec::new();
        write_heap_type(&mut buffer, indexed);
        assert_eq!(buffer, vec![0x62, 3]);
    }
}
