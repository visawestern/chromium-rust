//! Раскладка jump table wasm (`JumpTableAssembler`) эталона R0: перевод
//! индексов и смещений слотов и размеры таблиц.
//!
//! Вход: параметры раскладки, индекс или смещение слота.
//! Выход: индекс/смещение слота или размер таблицы.
//! Зависимости: [`super::wasm_module`], [`super::wasm_module_utils`].
//! Побочные эффекты: нет.
//! Архитектурно-зависимые константы эталона передаются полями
//! [`JumpTableLayout`]; выбор значений для конкретной архитектуры остаётся
//! конфигурации сборки. Покрыты основная таблица, дальняя таблица и таблица
//! ленивой компиляции.
//! Безопасности: unsafe нет.

use super::wasm_module::WasmModule;
use super::wasm_module_utils::declared_function_index_of;

/// Параметры раскладки jump table (константы JumpTableAssembler эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpTableLayout {
    /// Размер строки таблицы.
    pub line_size: u32,
    /// Размер одного слота.
    pub slot_size: u32,
    /// Число слотов в строке.
    pub slots_per_line: u32,
    /// Размер слота дальней таблицы.
    pub far_slot_size: u32,
    /// Размер слота таблицы ленивой компиляции.
    pub lazy_compile_slot_size: u32,
}

impl JumpTableLayout {
    /// Раскладка из параметров; нули недопустимы (деления), а число слотов в
    /// строке обязано равняться line_size / slot_size (static_assert эталона).
    pub const fn new(
        line_size: u32,
        slot_size: u32,
        slots_per_line: u32,
        far_slot_size: u32,
        lazy_compile_slot_size: u32,
    ) -> Self {
        assert!(line_size > 0, "JumpTableLayout: line_size больше нуля");
        assert!(slot_size > 0, "JumpTableLayout: slot_size больше нуля");
        assert!(
            slots_per_line > 0,
            "JumpTableLayout: slots_per_line больше нуля"
        );
        assert!(
            slots_per_line == line_size / slot_size,
            "JumpTableLayout: slots_per_line = line_size / slot_size"
        );
        assert!(
            far_slot_size > 0,
            "JumpTableLayout: far_slot_size больше нуля"
        );
        assert!(
            lazy_compile_slot_size > 0,
            "JumpTableLayout: lazy_compile_slot_size больше нуля"
        );
        Self {
            line_size,
            slot_size,
            slots_per_line,
            far_slot_size,
            lazy_compile_slot_size,
        }
    }

    /// Смещение в таблице → индекс слота (SlotOffsetToIndex).
    ///
    /// Вход: смещение слота. Выход: индекс. Зависимости: поля раскладки.
    /// Побочные эффекты: нет; паникует на невыровненном смещении (DCHECK).
    pub const fn slot_offset_to_index(&self, slot_offset: u32) -> u32 {
        let line_index = slot_offset / self.line_size;
        let line_offset = slot_offset % self.line_size;
        assert!(
            line_offset.is_multiple_of(self.slot_size),
            "SlotOffsetToIndex: смещение кратно размеру слота"
        );
        line_index
            .wrapping_mul(self.slots_per_line)
            .wrapping_add(line_offset / self.slot_size)
    }

    /// Индекс слота → смещение в таблице (JumpSlotIndexToOffset).
    ///
    /// Вход: индекс слота. Выход: смещение. Зависимости: поля раскладки.
    /// Побочные эффекты: нет.
    pub const fn jump_slot_index_to_offset(&self, slot_index: u32) -> u32 {
        let line_index = slot_index / self.slots_per_line;
        let line_offset = (slot_index % self.slots_per_line) * self.slot_size;
        line_index
            .wrapping_mul(self.line_size)
            .wrapping_add(line_offset)
    }

    /// Размер таблицы для числа слотов (SizeForNumberOfSlots).
    ///
    /// Вход: число слотов. Выход: размер с округлением вверх до строки.
    /// Зависимости: поля раскладки. Побочные эффекты: нет.
    pub const fn size_for_number_of_slots(&self, slot_count: u32) -> u32 {
        slot_count
            .wrapping_add(self.slots_per_line.wrapping_sub(1))
            .wrapping_div(self.slots_per_line)
            .wrapping_mul(self.line_size)
    }

    /// Индекс дальнего слота → смещение (FarJumpSlotIndexToOffset).
    ///
    /// Вход: индекс. Выход: смещение. Зависимости: far_slot_size.
    /// Побочные эффекты: нет.
    pub const fn far_jump_slot_index_to_offset(&self, slot_index: u32) -> u32 {
        slot_index.wrapping_mul(self.far_slot_size)
    }

    /// Смещение дальнего слота → индекс (FarJumpSlotOffsetToIndex).
    ///
    /// Вход: смещение. Выход: индекс. Зависимости: far_slot_size.
    /// Побочные эффекты: нет; паникует на невыровненном смещении (DCHECK).
    pub const fn far_jump_slot_offset_to_index(&self, offset: u32) -> u32 {
        assert!(
            offset.is_multiple_of(self.far_slot_size),
            "FarJumpSlotOffsetToIndex: смещение кратно размеру слота"
        );
        offset / self.far_slot_size
    }

    /// Размер дальней таблицы (SizeForNumberOfFarJumpSlots).
    ///
    /// Вход: число runtime- и function-записей. Выход: размер. Зависимости:
    /// far_slot_size. Побочные эффекты: нет.
    pub const fn size_for_number_of_far_jump_slots(
        &self,
        num_runtime_slots: u32,
        num_function_slots: u32,
    ) -> u32 {
        num_runtime_slots
            .wrapping_add(num_function_slots)
            .wrapping_mul(self.far_slot_size)
    }

    /// Индекс слота → смещение в таблице ленивой компиляции
    /// (LazyCompileSlotIndexToOffset).
    ///
    /// Вход: индекс слота. Выход: смещение. Зависимости:
    /// lazy_compile_slot_size. Побочные эффекты: нет.
    pub const fn lazy_compile_slot_index_to_offset(&self, slot_index: u32) -> u32 {
        slot_index.wrapping_mul(self.lazy_compile_slot_size)
    }

    /// Размер таблицы ленивой компиляции (SizeForNumberOfLazyFunctions).
    ///
    /// Вход: число функций. Выход: размер. Зависимости:
    /// lazy_compile_slot_size. Побочные эффекты: нет.
    pub const fn size_for_number_of_lazy_functions(&self, slot_count: u32) -> u32 {
        slot_count.wrapping_mul(self.lazy_compile_slot_size)
    }
}

/// Смещение jump table для функции (JumpTableOffset эталона).
///
/// Вход: модуль, индекс функции и раскладка. Выход: смещение слота для
/// объявленной функции. Зависимости: [`declared_function_index_of`],
/// [`JumpTableLayout::jump_slot_index_to_offset`]. Побочные эффекты: нет.
pub fn jump_table_offset(module: &WasmModule, func_index: u32, layout: JumpTableLayout) -> u32 {
    layout.jump_slot_index_to_offset(declared_function_index_of(
        module.num_imported_functions,
        module.num_declared_functions,
        func_index,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::wasm_jump_table_layout::*;
    use super::super::wasm_module::WasmModule;

    /// Простая раскладка: 2 слота по 4 байта в строке 8 байт, дальний слот
    /// 16, слот ленивой компиляции 10.
    fn layout() -> JumpTableLayout {
        JumpTableLayout::new(8, 4, 2, 16, 10)
    }

    /// Перевод смещения строки в индекс слота.
    #[test]
    fn slot_offset_to_index() {
        let layout = layout();
        assert_eq!(layout.slot_offset_to_index(0), 0);
        assert_eq!(layout.slot_offset_to_index(4), 1);
        assert_eq!(layout.slot_offset_to_index(8), 2);
        assert_eq!(layout.slot_offset_to_index(12), 3);
    }

    /// Невыровненное смещение нарушает DCHECK эталона.
    #[test]
    #[should_panic]
    fn misaligned_slot_offset_panics() {
        let _ = layout().slot_offset_to_index(3);
    }

    /// Обратный перевод индекса в смещение.
    #[test]
    fn jump_slot_index_to_offset() {
        let layout = layout();
        assert_eq!(layout.jump_slot_index_to_offset(0), 0);
        assert_eq!(layout.jump_slot_index_to_offset(1), 4);
        assert_eq!(layout.jump_slot_index_to_offset(2), 8);
        assert_eq!(layout.jump_slot_index_to_offset(3), 12);
    }

    /// Размер таблицы округляет число слотов вверх до строки; переполнение
    /// суммы оборачивается как в эталоне.
    #[test]
    fn size_for_number_of_slots() {
        let layout = layout();
        assert_eq!(layout.size_for_number_of_slots(0), 0);
        assert_eq!(layout.size_for_number_of_slots(1), 8);
        assert_eq!(layout.size_for_number_of_slots(2), 8);
        assert_eq!(layout.size_for_number_of_slots(3), 16);
        assert_eq!(layout.size_for_number_of_slots(u32::MAX), 0);
    }

    /// Дальняя таблица: прямой и обратный перевод и размер по двум счётчикам.
    #[test]
    fn far_jump_table() {
        let layout = layout();
        assert_eq!(layout.far_jump_slot_index_to_offset(3), 48);
        assert_eq!(layout.far_jump_slot_offset_to_index(48), 3);
        assert_eq!(layout.size_for_number_of_far_jump_slots(2, 2), 64);
        assert_eq!(
            layout.far_jump_slot_index_to_offset(u32::MAX),
            ((u32::MAX as u64 * 16) & 0xFFFF_FFFF) as u32
        );
    }

    /// Ленивая таблица компиляции: перевод индекса и размер.
    #[test]
    fn lazy_compile_table() {
        let layout = layout();
        assert_eq!(layout.lazy_compile_slot_index_to_offset(3), 30);
        assert_eq!(layout.size_for_number_of_lazy_functions(4), 40);
    }

    /// slots_per_line обязан совпадать с line_size / slot_size.
    #[test]
    #[should_panic]
    fn inconsistent_layout_panics() {
        let _ = JumpTableLayout::new(8, 4, 3, 16, 10);
    }

    /// Смещение невыровненного дальнего слота нарушает DCHECK.
    #[test]
    #[should_panic]
    fn misaligned_far_offset_panics() {
        let _ = layout().far_jump_slot_offset_to_index(5);
    }

    /// JumpTableOffset: объявленный индекс функции переводится в смещение.
    #[test]
    fn offset_for_function() {
        let module = WasmModule {
            num_imported_functions: 2,
            num_declared_functions: 3,
            ..WasmModule::new()
        };
        assert_eq!(jump_table_offset(&module, 2, layout()), 0);
        assert_eq!(jump_table_offset(&module, 3, layout()), 4);
        assert_eq!(jump_table_offset(&module, 4, layout()), 8);
    }
}
