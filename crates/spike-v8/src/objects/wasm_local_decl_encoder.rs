//! Порт `LocalDeclEncoder` (`local-decl-encoder.cc`) эталона R0: кодирование
//! локальных объявлений функции.
//!
//! Вход: число параметров сигнатуры, группы локальных (count, type).
//! Выход: байты секции локальных и её размер.
//! Зависимости: [`super::wasm_leb_helper`],
//! [`super::wasm_value_type_encoding`], [`super::wasm_value_type`],
//! [`super::wasm_heap_type`], [`super::wasm_constants`].
//! Побочные эффекты: AddLocals меняет накопленные группы.
//! Указатель сигнатуры эталона моделируется числом параметров; буфер Emit
//! возвращается как Vec.
//! Безопасности: unsafe нет.

use super::wasm_constants::{K_EXACT_CODE, K_SHARED_FLAG_CODE};
use super::wasm_heap_type::heap_type_code_of;
use super::wasm_leb_helper::{sizeof_i32v, sizeof_u32v, write_i32v, write_u32v};
use super::wasm_value_type::ValueType;
use super::wasm_value_type_encoding::{
    encoding_needs_exact_of, encoding_needs_heap_type_of, encoding_needs_shared_of,
    value_type_code_of,
};

/// Кодировщик локальных объявлений (LocalDeclEncoder эталона).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalDeclEncoder {
    local_decls: Vec<(u32, ValueType)>,
    total: u32,
    signature: Option<u32>,
}

impl LocalDeclEncoder {
    /// Энкодер для необязательной сигнатуры с числом параметров.
    pub const fn new(signature: Option<u32>) -> Self {
        Self {
            local_decls: Vec::new(),
            total: 0,
            signature,
        }
    }

    /// Есть ли сигнатура (has_sig эталона).
    pub const fn has_sig(&self) -> bool {
        self.signature.is_some()
    }

    /// Устанавливает сигнатуру по числу параметров (set_sig эталона).
    pub fn set_sig(&mut self, signature: Option<u32>) {
        self.signature = signature;
    }

    /// Добавляет локальные (AddLocals эталона).
    ///
    /// Вход: число локальных и их тип. Выход: индекс первого нового
    /// локального (параметры впереди). Зависимости: поля энкодера.
    /// Побочные эффекты: сливает соседнюю группу того же типа и добавляет
    /// новую; счётчики оборачиваются как uint32_t.
    pub fn add_locals(&mut self, mut count: u32, type_of: ValueType) -> u32 {
        let result = self.total.wrapping_add(self.signature.unwrap_or(0));
        self.total = self.total.wrapping_add(count);
        if let Some((last_count, last_type)) = self.local_decls.last().copied() {
            if last_type == type_of {
                count = count.wrapping_add(last_count);
                self.local_decls.pop();
            }
        }
        self.local_decls.push((count, type_of));
        result
    }

    /// Размер закодированных объявлений (Size эталона).
    ///
    /// Вход: нет. Выход: число байт Emit. Зависимости: LEB-размеры и
    /// кодировочные предикаты. Побочных эффектов нет.
    pub fn size(&self) -> usize {
        let mut size = sizeof_u32v(self.local_decls.len());
        for (count, type_of) in &self.local_decls {
            size += sizeof_u32v(*count as usize)
                + 1
                + usize::from(encoding_needs_shared_of(*type_of))
                + usize::from(encoding_needs_exact_of(*type_of))
                + if encoding_needs_heap_type_of(*type_of) {
                    sizeof_i32v(heap_type_code_of(*type_of))
                } else {
                    0
                };
        }
        size
    }

    /// Кодирует объявления (Emit эталона).
    ///
    /// Вход: нет. Выход: байты секции локальных. Зависимости: LEB-запись,
    /// [`value_type_code_of`], кодировочные предикаты и
    /// [`heap_type_code_of`]. Побочных эффектов нет; паникует, если Emit
    /// разошёлся с Size (DCHECK эталона).
    pub fn emit(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_u32v(&mut out, self.local_decls.len() as u32);
        for (count, type_of) in &self.local_decls {
            write_u32v(&mut out, *count);
            out.push(value_type_code_of(*type_of));
            if encoding_needs_shared_of(*type_of) {
                out.push(K_SHARED_FLAG_CODE);
            }
            if encoding_needs_heap_type_of(*type_of) {
                if encoding_needs_exact_of(*type_of) {
                    out.push(K_EXACT_CODE);
                }
                write_i32v(&mut out, heap_type_code_of(*type_of));
            }
        }
        assert_eq!(out.len(), self.size(), "LocalDeclEncoder: Emit равен Size");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_canonical_value_type::CanonicalValueType;
    use super::super::wasm_local_decl_encoder::*;
    use super::super::wasm_module_primitives::CanonicalTypeIndex;
    use super::super::wasm_value_type::{Exactness, NumericKind, RefTypeKind, SharedFlag, ValueType};

    /// i32-тип для групп.
    fn i32_type() -> ValueType {
        ValueType::primitive(NumericKind::K_I32)
    }

    /// i64-тип для групп.
    fn i64_type() -> ValueType {
        ValueType::primitive(NumericKind::K_I64)
    }

    /// Сигнатура необязательна: has_sig и set_sig меняют поправку индекса.
    #[test]
    fn signature_is_optional() {
        let mut encoder = LocalDeclEncoder::new(None);
        assert!(!encoder.has_sig());
        assert_eq!(encoder.add_locals(1, i32_type()), 0);
        encoder.set_sig(Some(3));
        assert!(encoder.has_sig());
        assert_eq!(encoder.add_locals(1, i32_type()), 4);
    }

    /// AddLocals возвращает индекс первого нового локального (с учётом
    /// параметров) и сливает соседнюю группу того же типа.
    #[test]
    fn add_locals_merges() {
        let mut encoder = LocalDeclEncoder::new(Some(2));
        assert_eq!(encoder.add_locals(3, i32_type()), 2);
        assert_eq!(encoder.add_locals(2, i32_type()), 5);
        assert_eq!(encoder.add_locals(1, i64_type()), 7);
        assert_eq!(encoder.emit(), vec![2, 5, 0x7f, 1, 0x7e]);
        assert_eq!(encoder.size(), 5);
    }

    /// Пустой энкодер и размер групп.
    #[test]
    fn size_and_emit() {
        let empty = LocalDeclEncoder::new(None);
        assert_eq!(empty.emit(), vec![0]);
        assert_eq!(empty.size(), 1);

        let mut encoder = LocalDeclEncoder::new(None);
        encoder.add_locals(1, i32_type());
        encoder.add_locals(2, i64_type());
        assert_eq!(encoder.emit(), vec![2, 1, 0x7f, 2, 0x7e]);
        assert_eq!(encoder.size(), 5);
    }

    /// Абстрактная shared-ссылка кодирует флаг shared.
    #[test]
    fn emit_shared_flag() {
        let type_of = ValueType::generic(
            super::super::wasm_value_type::GenericKind::K_FUNC,
            super::super::wasm_value_type::Nullability::Nullable,
            SharedFlag::Shared,
        );
        let mut encoder = LocalDeclEncoder::new(None);
        encoder.add_locals(1, type_of);
        assert_eq!(encoder.emit(), vec![1, 1, 0x63, 0x65, 0x70]);
        assert_eq!(encoder.size(), 5);
    }

    /// Индексированная exact-ссылка кодирует heap-тип.
    #[test]
    fn emit_ref_exact() {
        let type_of = CanonicalValueType::ref_null(
            CanonicalTypeIndex::from_index(3),
            SharedFlag::Shared,
            RefTypeKind::Struct,
        )
        .as_exact(Exactness::Exact)
        .value_type();
        let mut encoder = LocalDeclEncoder::new(None);
        encoder.add_locals(1, type_of);
        assert_eq!(encoder.emit(), vec![1, 1, 0x63, 0x62, 3]);
        assert_eq!(encoder.size(), 5);
    }
}
