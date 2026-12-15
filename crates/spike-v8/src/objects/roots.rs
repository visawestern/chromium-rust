//! Порт носителя идентификационных корней из
//! `v8/src/objects/oddball-predicates.h` и списков ODDBALL_LIST/HOLE_LIST
//! (`object-list-macros.h`) эталона R0.
//!
//! Соответствие имён: `IsNull(obj, roots)` и аналоги → методы
//! [`ReadOnlyRoots::is_null`] и др. (сравнение по битам с корнем, как
//! не-static-roots ветка оригинала), `IsAnyHole` →
//! [`ReadOnlyRoots::is_any_hole`], `IsNullOrUndefined` →
//! [`ReadOnlyRoots::is_null_or_undefined`]. Значения корней выделяет
//! куча при старте isolate (слой heap) — здесь только носитель значений
//! без выдуманных адресов и без Default, как HashSeed-шов. Целевая
//! конфигурация: v8_enable_tdz_hole=true в gn args, поэтому в списке
//! дыр TdzHole, а не DisabledTdzHole. EarlyReadOnlyRoots в оригинале —
//! та же таблица до полного isolate; здесь одна форма носителя.

use super::tagged::{Object, Tagged};

/// Носитель read-only корней oddball и hole значений (фрагмент
/// таблицы корней эталона, достаточный для identity-предикатов).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadOnlyRoots {
    undefined_value_: Tagged<Object>,
    null_value_: Tagged<Object>,
    true_value_: Tagged<Object>,
    false_value_: Tagged<Object>,
    the_hole_value_: Tagged<Object>,
    property_cell_hole_value_: Tagged<Object>,
    hash_table_hole_value_: Tagged<Object>,
    promise_hole_value_: Tagged<Object>,
    tdz_hole_value_: Tagged<Object>,
    exception_: Tagged<Object>,
    termination_exception_: Tagged<Object>,
    uninitialized_value_: Tagged<Object>,
    arguments_marker_: Tagged<Object>,
    optimized_out_: Tagged<Object>,
    stale_register_: Tagged<Object>,
    self_reference_marker_: Tagged<Object>,
    basic_block_counters_marker_: Tagged<Object>,
}

macro_rules! root_accessor {
    ($getter:ident, $field:ident, $pred:ident, $label:literal) => {
        /// Значение корня.
        pub const fn $getter(self) -> Tagged<Object> {
            self.$field
        }

        /// Identity-предикат значения корня.
        pub const fn $pred(self, obj: Tagged<Object>) -> bool {
            obj.ptr() == self.$field.ptr()
        }
    };
}

impl ReadOnlyRoots {
    /// Создаёт носитель из значений корней массивом в порядке списков
    /// эталона: undefined, null, true, false, затем дыры the_hole,
    /// property_cell_hole, hash_table_hole, promise_hole, tdz_hole,
    /// exception, termination_exception, uninitialized, arguments_marker,
    /// optimized_out, stale_register, self_reference_marker,
    /// basic_block_counters_marker.
    ///
    /// Вход: `values` из 17 значений от слоя кучи. Выход: носитель.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new(values: [Tagged<Object>; 17]) -> Self {
        let [
            undefined_value_,
            null_value_,
            true_value_,
            false_value_,
            the_hole_value_,
            property_cell_hole_value_,
            hash_table_hole_value_,
            promise_hole_value_,
            tdz_hole_value_,
            exception_,
            termination_exception_,
            uninitialized_value_,
            arguments_marker_,
            optimized_out_,
            stale_register_,
            self_reference_marker_,
            basic_block_counters_marker_,
        ] = values;
        ReadOnlyRoots {
            undefined_value_,
            null_value_,
            true_value_,
            false_value_,
            the_hole_value_,
            property_cell_hole_value_,
            hash_table_hole_value_,
            promise_hole_value_,
            tdz_hole_value_,
            exception_,
            termination_exception_,
            uninitialized_value_,
            arguments_marker_,
            optimized_out_,
            stale_register_,
            self_reference_marker_,
            basic_block_counters_marker_,
        }
    }

    root_accessor!(undefined_value, undefined_value_, is_undefined, "undefined");
    root_accessor!(null_value, null_value_, is_null, "null");
    root_accessor!(true_value, true_value_, is_true, "true");
    root_accessor!(false_value, false_value_, is_false, "false");
    root_accessor!(the_hole_value, the_hole_value_, is_the_hole, "the_hole");
    root_accessor!(property_cell_hole_value, property_cell_hole_value_, is_property_cell_hole, "property_cell_hole");
    root_accessor!(hash_table_hole_value, hash_table_hole_value_, is_hash_table_hole, "hash_table_hole");
    root_accessor!(promise_hole_value, promise_hole_value_, is_promise_hole, "promise_hole");
    root_accessor!(tdz_hole_value, tdz_hole_value_, is_tdz_hole, "tdz_hole");
    root_accessor!(exception, exception_, is_exception_hole, "exception");
    root_accessor!(termination_exception, termination_exception_, is_termination_exception, "termination_exception");
    root_accessor!(uninitialized_value, uninitialized_value_, is_uninitialized_hole, "uninitialized");
    root_accessor!(arguments_marker, arguments_marker_, is_arguments_marker, "arguments_marker");
    root_accessor!(optimized_out, optimized_out_, is_optimized_out, "optimized_out");
    root_accessor!(stale_register, stale_register_, is_stale_register, "stale_register");
    root_accessor!(self_reference_marker, self_reference_marker_, is_self_reference_marker, "self_reference");
    root_accessor!(
        basic_block_counters_marker,
        basic_block_counters_marker_,
        is_basic_block_counters_marker,
        "basic_block_counters"
    );

    /// Является ли значение любой дырой из HOLE_LIST (IsAnyHole оригинала).
    ///
    /// Вход: `obj`. Выход: true при совпадении с любым корнем-дырой.
    /// Зависимости: identity-предикаты дыр. Побочные эффекты: нет.
    pub const fn is_any_hole(self, obj: Tagged<Object>) -> bool {
        self.is_the_hole(obj)
            || self.is_property_cell_hole(obj)
            || self.is_hash_table_hole(obj)
            || self.is_promise_hole(obj)
            || self.is_tdz_hole(obj)
            || self.is_exception_hole(obj)
            || self.is_termination_exception(obj)
            || self.is_uninitialized_hole(obj)
            || self.is_arguments_marker(obj)
            || self.is_optimized_out(obj)
            || self.is_stale_register(obj)
            || self.is_self_reference_marker(obj)
            || self.is_basic_block_counters_marker(obj)
    }

    /// Null или undefined по identity (IsNullOrUndefined эталона).
    ///
    /// Вход: `obj`. Выход: объединение двух предикатов.
    /// Зависимости: [`ReadOnlyRoots::is_null`], [`ReadOnlyRoots::is_undefined`]. Побочные эффекты: нет.
    pub const fn is_null_or_undefined(self, obj: Tagged<Object>) -> bool {
        self.is_null(obj) || self.is_undefined(obj)
    }
}

#[cfg(test)]
mod tests {
    use super::super::roots::ReadOnlyRoots;
    use super::super::smi::from_int;
    use super::super::tagged::{Object, Tagged};

    /// Значение корня по порядковому номеру фикстуры.
    fn root_value(index: usize) -> Tagged<Object> {
        Tagged::<Object>::from_heap_address(0x1000 + index * 0x100)
    }

    /// Собирает корни фикстуры в порядке списков эталона.
    fn fixture_roots() -> ReadOnlyRoots {
        ReadOnlyRoots::new([
            root_value(0),
            root_value(1),
            root_value(2),
            root_value(3),
            root_value(4),
            root_value(5),
            root_value(6),
            root_value(7),
            root_value(8),
            root_value(9),
            root_value(10),
            root_value(11),
            root_value(12),
            root_value(13),
            root_value(14),
            root_value(15),
            root_value(16),
        ])
    }

    /// Проверяет identity-предикаты корней по спискам ODDBALL_LIST и HOLE_LIST.
    #[test]
    fn roots_identity_predicates() {
        let roots = fixture_roots();
        assert!(roots.is_undefined(root_value(0)));
        assert!(!roots.is_undefined(root_value(1)));
        assert!(roots.is_null(root_value(1)));
        assert!(roots.is_true(root_value(2)));
        assert!(roots.is_false(root_value(3)));
        assert!(roots.is_null_or_undefined(root_value(0)));
        assert!(roots.is_null_or_undefined(root_value(1)));
        assert!(!roots.is_null_or_undefined(root_value(2)));
        assert!(roots.is_the_hole(root_value(4)));
        assert!(roots.is_property_cell_hole(root_value(5)));
        assert!(roots.is_hash_table_hole(root_value(6)));
        assert!(roots.is_promise_hole(root_value(7)));
        assert!(roots.is_tdz_hole(root_value(8)));
        assert!(roots.is_exception_hole(root_value(9)));
        assert!(roots.is_termination_exception(root_value(10)));
        assert!(roots.is_uninitialized_hole(root_value(11)));
        assert!(roots.is_arguments_marker(root_value(12)));
        assert!(roots.is_optimized_out(root_value(13)));
        assert!(roots.is_stale_register(root_value(14)));
        assert!(roots.is_self_reference_marker(root_value(15)));
        assert!(roots.is_basic_block_counters_marker(root_value(16)));
        for index in 4..=16 {
            assert!(roots.is_any_hole(root_value(index)), "hole #{index} не распознан");
        }
        assert!(!roots.is_any_hole(root_value(1)));
        assert!(!roots.is_any_hole(Tagged::<Object>::from_raw(from_int(3).ptr())));
        assert!(!roots.is_null(Tagged::<Object>::from_raw(from_int(3).ptr())));
        assert_eq!(roots.null_value(), root_value(1));
        assert_eq!(roots.undefined_value(), root_value(0));
        assert_eq!(roots.the_hole_value(), root_value(4));
    }
}
