//! `ModuleDecoder::CalculateGlobalOffsets` (`module-decoder-impl.h`)
//! эталона R0: раскладка глобальных переменных по буферам инстанса.
//!
//! Вход: описания глобальных (изменяемость, импорт, ссылочность, размер) и
//! текущие размеры буферов.
//! Выход: план раскладки (индексы, размеры, число импортированных
//! изменяемых) или None, если раскладка уже выполнена.
//! Зависимости: [`super::wasm_module_entities`].
//! Побочные эффекты: нет (план вместо мутации модуля).
//! Ранний выход эталона (пустой список или непустые буферы) моделируется None
//! без изменений.
//! Безопасности: unsafe нет.

use super::wasm_module_entities::GlobalBufferIndex;

/// Описание глобальной для раскладки.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalDescriptor {
    /// Изменяемая ли.
    pub mutability: bool,
    /// Импортированная ли.
    pub imported: bool,
    /// Ссылочного ли типа.
    pub is_ref: bool,
    /// Размер числового вида в байтах (для не-ссылок).
    pub value_kind_size: u32,
}

/// План раскладки глобальных.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalOffsetsPlan {
    /// Итоговый размер нетэгированного буфера.
    pub untagged_globals_buffer_size: u32,
    /// Итоговый размер тегированного буфера (по одному слоту на ссылку).
    pub tagged_globals_buffer_size: u32,
    /// Индекс буфера для каждой глобальной.
    pub indices: Vec<GlobalBufferIndex>,
    /// Число импортированных изменяемых глобальных.
    pub num_imported_mutable_globals: u32,
}

/// CalculateGlobalOffsets эталона: уже посчитанная раскладка (пустой список
/// или непустые буферы) не пересчитывается и даёт None.
pub fn calculate_global_offsets_of(
    globals: &[GlobalDescriptor],
    untagged_globals_buffer_size: u32,
    tagged_globals_buffer_size: u32,
) -> Option<GlobalOffsetsPlan> {
    if globals.is_empty()
        || untagged_globals_buffer_size != 0
        || tagged_globals_buffer_size != 0
    {
        return None;
    }
    let mut untagged_index = 0u32;
    let mut tagged_index = 0u32;
    let mut num_imported_mutable_globals = 0u32;
    let mut indices = Vec::with_capacity(globals.len());
    for global in globals {
        if global.mutability && global.imported {
            indices.push(GlobalBufferIndex::MutableImported(
                num_imported_mutable_globals,
            ));
            num_imported_mutable_globals += 1;
        } else if global.is_ref {
            indices.push(GlobalBufferIndex::InBuffer(tagged_index));
            // Каждая запись тегированного буфера занимает один слот.
            tagged_index += 1;
        } else {
            let size = global.value_kind_size;
            assert!(
                size.is_power_of_two(),
                "CalculateGlobalOffsets: размер вида степень двойки"
            );
            // Выравнивание вверх до размера.
            untagged_index = (untagged_index + size - 1) & !(size - 1);
            indices.push(GlobalBufferIndex::InBuffer(untagged_index));
            untagged_index += size;
        }
    }
    Some(GlobalOffsetsPlan {
        untagged_globals_buffer_size: untagged_index,
        tagged_globals_buffer_size: tagged_index,
        indices,
        num_imported_mutable_globals,
    })
}

#[cfg(test)]
mod tests {
    use super::super::wasm_global_offsets::*;
    use super::super::wasm_module_entities::GlobalBufferIndex;

    /// Глобальная: изменяемая, импортированная, ссылочная, размер.
    fn global(mutability: bool, imported: bool, is_ref: bool, size: u32) -> GlobalDescriptor {
        GlobalDescriptor {
            mutability,
            imported,
            is_ref,
            value_kind_size: size,
        }
    }

    /// Пустой список и уже посчитанные буферы дают None (ранний выход).
    #[test]
    fn early_exit() {
        assert_eq!(calculate_global_offsets_of(&[], 0, 0), None);
        assert_eq!(
            calculate_global_offsets_of(&[global(false, false, false, 4)], 8, 0),
            None
        );
        assert_eq!(
            calculate_global_offsets_of(&[global(false, false, false, 4)], 0, 1),
            None
        );
    }

    /// Раскладка смешанных глобальных: импортируемая изменяемая, ссылки и
    /// выравнивание числовых.
    #[test]
    fn mixed_layout() {
        let globals = [
            global(true, true, false, 4),
            global(false, false, true, 0),
            global(false, false, false, 4),
            global(false, false, false, 8),
            global(false, false, true, 0),
        ];
        let plan = calculate_global_offsets_of(&globals, 0, 0).expect("раскладка");
        assert_eq!(plan.num_imported_mutable_globals, 1);
        assert_eq!(plan.untagged_globals_buffer_size, 16);
        assert_eq!(plan.tagged_globals_buffer_size, 2);
        assert_eq!(plan.indices[0], GlobalBufferIndex::MutableImported(0));
        assert_eq!(plan.indices[1], GlobalBufferIndex::InBuffer(0));
        assert_eq!(plan.indices[2], GlobalBufferIndex::InBuffer(0));
        assert_eq!(plan.indices[3], GlobalBufferIndex::InBuffer(8));
        assert_eq!(plan.indices[4], GlobalBufferIndex::InBuffer(1));
    }

    /// Упакованный байт после i32 не выравнивается, а ещё один i32
    /// выравнивается по 4.
    #[test]
    fn packed_alignment() {
        let globals = [
            global(false, false, false, 4),
            global(false, false, false, 1),
            global(false, false, false, 4),
        ];
        let plan = calculate_global_offsets_of(&globals, 0, 0).expect("раскладка");
        assert_eq!(plan.indices[0], GlobalBufferIndex::InBuffer(0));
        assert_eq!(plan.indices[1], GlobalBufferIndex::InBuffer(4));
        assert_eq!(plan.indices[2], GlobalBufferIndex::InBuffer(8));
        assert_eq!(plan.untagged_globals_buffer_size, 12);
    }
}
