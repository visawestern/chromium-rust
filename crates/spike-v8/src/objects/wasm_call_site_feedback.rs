//! `wasm::CallSiteFeedback` (`wasm-module.h`) эталона R0: обратная
//! связь места вызова.
//!
//! Вход: индекс функции/число вызовов, случаи или вид мегаморфной.
//! Выход: число случаев, индексы и частоты, флаг неинлайнабельных целей.
//! Зависимости: нет.
//! Побочные эффекты: set_has_non_inlineable_targets меняет флаг.
//! Внешнее хранилище полиморфных случаев и move-семантика эталона
//! моделируются владеющим Vec и clone.
//! Безопасности: unsafe нет.


/// Случай полиморфной обратной связи (CallSiteFeedback::PolymorphicCase).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolymorphicCase {
    /// Индекс функции.
    pub function_index: i32,
    /// Абсолютная частота вызова.
    pub absolute_call_frequency: i32,
}

/// Вид обратной связи.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Kind {
    /// Неизвестно/не инициализировано.
    #[default]
    Invalid,
    /// Мегаморфная.
    Megamorphic,
    /// Мономорфная: индекс функции и число вызовов.
    Monomorphic {
        /// Индекс функции.
        function_index: i32,
        /// Число вызовов.
        call_count: i32,
    },
    /// Полиморфная: случаи.
    Polymorphic(Vec<PolymorphicCase>),
}

/// Обратная связь места вызова (CallSiteFeedback эталона).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CallSiteFeedback {
    kind: Kind,
    has_non_inlineable_targets: bool,
}

impl CallSiteFeedback {
    /// Неизвестная обратная связь (конструктор по умолчанию эталона).
    pub fn new() -> Self {
        Self {
            kind: Kind::Invalid,
            has_non_inlineable_targets: false,
        }
    }

    /// Мегаморфная обратная связь.
    pub fn create_megamorphic() -> Self {
        Self {
            kind: Kind::Megamorphic,
            has_non_inlineable_targets: false,
        }
    }

    /// Мономорфная обратная связь (индекс неотрицателен, как требует
    /// тег эталона).
    pub fn monomorphic(function_index: i32, call_count: i32) -> Self {
        assert!(
            function_index >= 0,
            "CallSiteFeedback: мономорфный индекс неотрицателен"
        );
        Self {
            kind: Kind::Monomorphic {
                function_index,
                call_count,
            },
            has_non_inlineable_targets: false,
        }
    }

    /// Полиморфная обратная связь (не меньше двух случаев по тегу
    /// эталона).
    pub fn polymorphic(cases: Vec<PolymorphicCase>) -> Self {
        assert!(
            cases.len() >= 2,
            "CallSiteFeedback: полиморфная связь от двух случаев"
        );
        Self {
            kind: Kind::Polymorphic(cases),
            has_non_inlineable_targets: false,
        }
    }

    /// Мономорфна ли (приватный предикат эталона).
    fn is_monomorphic(&self) -> bool {
        matches!(self.kind, Kind::Monomorphic { .. })
    }

    /// Недействительна ли.
    fn is_invalid(&self) -> bool {
        matches!(self.kind, Kind::Invalid)
    }

    /// Число случаев.
    pub fn num_cases(&self) -> usize {
        if self.is_monomorphic() {
            return 1;
        }
        if self.is_invalid() || self.is_megamorphic() {
            return 0;
        }
        match &self.kind {
            Kind::Polymorphic(cases) => cases.len(),
            _ => 0,
        }
    }

    /// Индекс функции случая (DCHECK не invalid/мегаморфной как assert).
    pub fn function_index(&self, i: usize) -> i32 {
        assert!(
            !self.is_invalid() && !self.is_megamorphic(),
            "CallSiteFeedback: случаи у мономорфной/полиморфной"
        );
        match &self.kind {
            Kind::Monomorphic { function_index, .. } => {
                assert_eq!(i, 0, "CallSiteFeedback: мономорфный случай один");
                *function_index
            }
            Kind::Polymorphic(cases) => cases[i].function_index,
            _ => unreachable!("вид проверен"),
        }
    }

    /// Частота вызова случая.
    pub fn call_count(&self, i: usize) -> i32 {
        assert!(
            !self.is_invalid() && !self.is_megamorphic(),
            "CallSiteFeedback: случаи у мономорфной/полиморфной"
        );
        match &self.kind {
            Kind::Monomorphic { call_count, .. } => {
                assert_eq!(i, 0, "CallSiteFeedback: мономорфный случай один");
                *call_count
            }
            Kind::Polymorphic(cases) => cases[i].absolute_call_frequency,
            _ => unreachable!("вид проверен"),
        }
    }

    /// Есть ли неинлайнабельные цели.
    pub fn has_non_inlineable_targets(&self) -> bool {
        self.has_non_inlineable_targets
    }

    /// Устанавливает флаг неинлайнабельных целей.
    pub fn set_has_non_inlineable_targets(&mut self, value: bool) {
        self.has_non_inlineable_targets = value;
    }

    /// Мегаморфна ли обратная связь.
    pub fn is_megamorphic(&self) -> bool {
        matches!(self.kind, Kind::Megamorphic)
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_call_site_feedback::*;

    /// Недействительная обратная связь: ноль случаев, не мегаморфна,
    /// доступ к случаям паникует.
    #[test]
    fn invalid_feedback() {
        let feedback = CallSiteFeedback::new();
        assert_eq!(feedback.num_cases(), 0);
        assert!(!feedback.is_megamorphic());
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            feedback.function_index(0)
        }))
        .is_err());
        assert_eq!(feedback, CallSiteFeedback::default());
    }

    /// Мегаморфная обратная связь.
    #[test]
    fn megamorphic_feedback() {
        let feedback = CallSiteFeedback::create_megamorphic();
        assert!(feedback.is_megamorphic());
        assert_eq!(feedback.num_cases(), 0);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            feedback.call_count(0)
        }))
        .is_err());
    }

    /// Мономорфная обратная связь и флаг non-inlineable.
    #[test]
    fn monomorphic_feedback() {
        let mut feedback = CallSiteFeedback::monomorphic(7, 42);
        assert_eq!(feedback.num_cases(), 1);
        assert_eq!(feedback.function_index(0), 7);
        assert_eq!(feedback.call_count(0), 42);
        assert!(!feedback.has_non_inlineable_targets());
        feedback.set_has_non_inlineable_targets(true);
        assert!(feedback.has_non_inlineable_targets());
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            feedback.function_index(1)
        }))
        .is_err());
    }

    /// Полиморфная обратная связь и клонирование.
    #[test]
    fn polymorphic_feedback() {
        let cases = vec![
            PolymorphicCase {
                function_index: 3,
                absolute_call_frequency: 10,
            },
            PolymorphicCase {
                function_index: 4,
                absolute_call_frequency: 20,
            },
        ];
        let feedback = CallSiteFeedback::polymorphic(cases);
        assert_eq!(feedback.num_cases(), 2);
        assert_eq!(feedback.function_index(1), 4);
        assert_eq!(feedback.call_count(1), 20);
        let clone = feedback.clone();
        assert_eq!(clone.num_cases(), 2);
        assert_eq!(clone.function_index(0), 3);
    }

    /// Полиморфная связь требует не меньше двух случаев.
    #[test]
    #[should_panic]
    fn polymorphic_single_case_panics() {
        let _ = CallSiteFeedback::polymorphic(vec![PolymorphicCase {
            function_index: 1,
            absolute_call_frequency: 1,
        }]);
    }
}
