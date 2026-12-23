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
        let far_size = jump_table.size_for_number_of_far_jump_slots(
            layout.builtin_count,
            far_functions,
        );
        overhead = overhead.wrapping_add(round_up(
            far_size as usize,
            layout.code_alignment,
        ));
    }
    overhead
}

/// Оценка резервирования code space под wasm-код
/// (ReservationSizeForWasmCode эталона).
///
/// Вход: нужный размер, число объявленных функций, уже зарезервированное,
/// раскладки и максимум code space. Выход: резерв не меньше нужного и не
/// больше максимума. Зависимости: [`overhead_per_code_space`], [`round_up`].
/// Побочные эффекты: нет; паникует при минимуме больше максимума
/// (FatalProcessOutOfMemory эталона).
pub fn reservation_size_for_wasm_code(
    needed_size: usize,
    num_declared_functions: u32,
    total_reserved_so_far: usize,
    layout: CodeSpaceLayout,
    jump_table: JumpTableLayout,
    max_code_space_size: usize,
) -> usize {
    assert_eq!(
        needed_size == 0,
        num_declared_functions == 0,
        "ReservationSizeForWasmCode: нули согласованы"
    );
    if needed_size == 0 {
        return 0;
    }
    let overhead = overhead_per_code_space(num_declared_functions, layout, jump_table);
    let minimum_size = 2 * overhead;
    let suggested_size = (round_up(needed_size, layout.code_alignment) + overhead)
        .max(minimum_size)
        .max(total_reserved_so_far / 4);
    if minimum_size > max_code_space_size {
        panic!("ReservationSizeForWasmCode: превышен максимум code space");
    }
    suggested_size.min(max_code_space_size)
}

/// Оценка резервирования code space под обёртки
/// (ReservationSizeForWrappers эталона).
///
/// Вход: нужный размер, уже зарезервированное, раскладка и максимум code
/// space. Выход: резерв не меньше выровненного нужного размера и не больше
/// максимума. Зависимости: [`round_up`]. Побочные эффекты: нет; паникует при
/// нужном размере больше максимума (FatalProcessOutOfMemory эталона).
pub fn reservation_size_for_wrappers(
    needed_size: usize,
    total_reserved_so_far: usize,
    layout: CodeSpaceLayout,
    max_code_space_size: usize,
) -> usize {
    let needed_size =
        round_up(needed_size, layout.code_alignment) + layout.win64_reserved_area;
    let suggested_size = needed_size.max(total_reserved_so_far / 4);
    if needed_size > max_code_space_size {
        panic!("ReservationSizeForWrappers: превышен максимум code space");
    }
    suggested_size.min(max_code_space_size)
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

    /// Паники параметров раскладки и переполнения int.
    #[test]
    #[should_panic]
    fn zero_alignment_panics() {
        let _ = CodeSpaceLayout::new(0, false, 0, 0);
    }

    /// Нулевое выравнивание RoundUp паникует.
    #[test]
    #[should_panic]
    fn round_up_zero_alignment_panics() {
        let _ = round_up(1, 0);
    }

    /// Число функций, не помещающееся в int, паникует.
    #[test]
    #[should_panic]
    fn far_functions_overflow_panics() {
        let _ = num_wasm_functions_in_far_jump_table(i32::MAX as u32 + 1, true);
    }

    /// Резерв wasm-кода: нужный размер, рост по уже зарезервированному и
    /// предел.
    #[test]
    fn wasm_code_reservation() {
        let layout = CodeSpaceLayout::new(8, false, 2, 0);
        assert_eq!(
            reservation_size_for_wasm_code(0, 0, 0, layout, jump_table(), 1 << 20),
            0
        );
        assert_eq!(
            reservation_size_for_wasm_code(100, 3, 0, layout, jump_table(), 1 << 20),
            120
        );
        assert_eq!(
            reservation_size_for_wasm_code(100, 3, 1000, layout, jump_table(), 1 << 20),
            250
        );
    }

    /// Превышение максимума при резервировании было паникой, а не тихим
    /// усечением.
    #[test]
    #[should_panic]
    fn wasm_code_reservation_limit_panics() {
        let layout = CodeSpaceLayout::new(8, true, 2, 0);
        let _ = reservation_size_for_wasm_code(100, 3, 0, layout, jump_table(), 100);
    }

    /// Резерв обёрток: выравнивание, рост и предел.
    #[test]
    fn wrapper_reservation() {
        let layout = CodeSpaceLayout::new(8, false, 2, 0);
        assert_eq!(reservation_size_for_wrappers(100, 0, layout, 1 << 20), 104);
        assert_eq!(reservation_size_for_wrappers(100, 1000, layout, 1 << 20), 250);
    }

    /// Превышение максимума для обёрток паникует.
    #[test]
    #[should_panic]
    fn wrapper_reservation_limit_panics() {
        let layout = CodeSpaceLayout::new(8, false, 2, 0);
        let _ = reservation_size_for_wrappers(100, 0, layout, 100);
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
