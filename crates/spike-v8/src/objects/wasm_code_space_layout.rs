//! Оценка накладных расходов code space (`NumWasmFunctionsInFarJumpTable`,
//! `OverheadPerCodeSpace` в `wasm-code-manager.cc`) эталона R0.
//!
//! Вход: число объявленных функций, параметры раскладки и jump table.
//! Выход: число функций в дальней таблице и размер накладных расходов.
//! Зависимости: [`super::wasm_jump_table_layout`].
//! Побочные эффекты: нет.
//! Архитектурные константы и резерв Win64 передаются полями
//! [`CodeSpaceLayout`]; RoundUp моделируется [`round_up`].
//! Безопасности: unsafe нет.

use super::wasm_jump_table_layout::JumpTableLayout;

/// Параметры раскладки code space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeSpaceLayout {
    /// Выравнивание кода (kCodeAlignment).
    pub code_alignment: usize,
    /// Нужны ли дальние переходы между code space
    /// (NativeModule::kNeedsFarJumpsBetweenCodeSpaces).
    pub needs_far_jumps: bool,
    /// Число встроенных функций (BuiltinLookup::BuiltinCount).
    pub builtin_count: u32,
    /// Зарезервированная область Win64 (0 на других ОС).
    pub win64_reserved_area: usize,
}

impl CodeSpaceLayout {
    /// Раскладка из параметров; выравнивание больше нуля.
    pub const fn new(
        code_alignment: usize,
        needs_far_jumps: bool,
        builtin_count: u32,
        win64_reserved_area: usize,
    ) -> Self {
        assert!(
            code_alignment > 0,
            "CodeSpaceLayout: выравнивание больше нуля"
        );
        Self {
            code_alignment,
            needs_far_jumps,
            builtin_count,
            win64_reserved_area,
        }
    }
}

/// Округление вверх до кратного alignment (RoundUp эталона).
///
/// Вход: значение и выравнивание. Выход: округлённое значение.
/// Зависимости: нет. Побочные эффекты: нет; переполнение оборачивается.
pub const fn round_up(value: usize, alignment: usize) -> usize {
    assert!(alignment > 0, "RoundUp: выравнивание больше нуля");
    value
        .wrapping_add(alignment - 1)
        .wrapping_div(alignment)
        .wrapping_mul(alignment)
}

/// Число функций в дальней jump table (NumWasmFunctionsInFarJumpTable).
///
/// Вход: число объявленных функций и нужны ли дальние переходы.
/// Выход: число функций или 0. Зависимости: нет. Побочные эффекты: нет;
/// паникует, если число не помещается в int.
pub fn num_wasm_functions_in_far_jump_table(
    num_declared_functions: u32,
    needs_far_jumps: bool,
) -> i32 {
    if !needs_far_jumps {
        return 0;
    }
    assert!(
        num_declared_functions <= i32::MAX as u32,
        "NumWasmFunctionsInFarJumpTable: помещается в int"
    );
    num_declared_functions as i32
}

/// Верхняя оценка накладных расходов на code space (OverheadPerCodeSpace).
///
/// Вход: число объявленных функций, раскладка code space и jump table.
/// Выход: размер с выравниванием jump table, резервом Win64 и дальней
/// таблицей при необходимости. Зависимости: [`round_up`],
/// [`num_wasm_functions_in_far_jump_table`],
/// [`JumpTableLayout::size_for_number_of_slots`],
/// [`JumpTableLayout::size_for_number_of_far_jump_slots`].
/// Побочные эффекты: нет.
pub fn overhead_per_code_space(
    num_declared_functions: u32,
    layout: CodeSpaceLayout,
    jump_table: JumpTableLayout,
) -> usize {
    let mut overhead = round_up(
        jump_table.size_for_number_of_slots(num_declared_functions) as usize,
        layout.code_alignment,
    );
    overhead = overhead.wrapping_add(layout.win64_reserved_area);
    if layout.needs_far_jumps {
        let far_functions = num_wasm_functions_in_far_jump_table(
            num_declared_functions,
            layout.needs_far_jumps,
        ) as u32;
        overhead = overhead.wrapping_add(round_up(
            jump_table.size_for_number_of_far_jump_slots(
                layout.builtin_count,
                far_functions,
            ) as usize,
            layout.code_alignment,
        ));
    }
    overhead
}

#[cfg(test)]
mod tests {
    use super::super::wasm_code_space_layout::*;
    use super::super::wasm_jump_table_layout::JumpTableLayout;

    /// Jump table из тестов раунда 404.
    fn jump_table() -> JumpTableLayout {
        JumpTableLayout::new(8, 4, 2, 16, 10)
    }

    /// Округление и число функций дальней таблицы.
    #[test]
    fn round_up_and_far_functions() {
        assert_eq!(round_up(0, 8), 0);
        assert_eq!(round_up(1, 8), 8);
        assert_eq!(round_up(16, 8), 16);
        assert_eq!(num_wasm_functions_in_far_jump_table(5, true), 5);
        assert_eq!(num_wasm_functions_in_far_jump_table(5, false), 0);
    }

    /// Накладные расходы: jump table, резерв Win64 и дальняя таблица.
    #[test]
    fn code_space_overhead() {
        let layout = CodeSpaceLayout::new(8, false, 2, 0);
        // SizeForNumberOfSlots(3) = 16, уже кратно 8.
        assert_eq!(overhead_per_code_space(3, layout, jump_table()), 16);

        let with_reserve = CodeSpaceLayout::new(8, false, 2, 5);
        assert_eq!(overhead_per_code_space(3, with_reserve, jump_table()), 21);

        let with_far = CodeSpaceLayout::new(8, true, 2, 0);
        // Far slots (2 builtins + 3 функции) * 16 = 80.
        assert_eq!(overhead_per_code_space(3, with_far, jump_table()), 96);
    }
}
