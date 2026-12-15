//! Порт `FunctionKind` из `v8/src/objects/function-kind.h` эталона R0:
//! значения перечисления по порядку объявления и диапазонные предикаты.

/// Число бит поля вида функции в деталях свойства.
pub const K_FUNCTION_KIND_BIT_SIZE: u32 = 5;

/// Вид функции (FunctionKind в эталоне, значения последовательны с нуля).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FunctionKind {
    /// Обычная функция.
    NormalFunction,
    /// Модуль.
    Module,
    /// Модуль с top-level await.
    ModuleWithTopLevelAwait,
    /// Базовый конструктор.
    BaseConstructor,
    /// Конструктор по умолчанию базового класса.
    DefaultBaseConstructor,
    /// Конструктор по умолчанию производного класса.
    DefaultDerivedConstructor,
    /// Производный конструктор.
    DerivedConstructor,
    /// Геттер.
    GetterFunction,
    /// Статический геттер.
    StaticGetterFunction,
    /// Сеттер.
    SetterFunction,
    /// Статический сеттер.
    StaticSetterFunction,
    /// Стрелочная функция.
    ArrowFunction,
    /// Асинхронная стрелочная функция.
    AsyncArrowFunction,
    /// Асинхронная функция.
    AsyncFunction,
    /// Асинхронный краткий метод.
    AsyncConciseMethod,
    /// Статический асинхронный краткий метод.
    StaticAsyncConciseMethod,
    /// Асинхронный краткий генераторный метод.
    AsyncConciseGeneratorMethod,
    /// Статический асинхронный краткий генераторный метод.
    StaticAsyncConciseGeneratorMethod,
    /// Асинхронная генераторная функция.
    AsyncGeneratorFunction,
    /// Генераторная функция.
    GeneratorFunction,
    /// Краткий генераторный метод.
    ConciseGeneratorMethod,
    /// Статический краткий генераторный метод.
    StaticConciseGeneratorMethod,
    /// Краткий метод.
    ConciseMethod,
    /// Статический краткий метод.
    StaticConciseMethod,
    /// Инициализатор членов класса.
    ClassMembersInitializerFunction,
    /// Инициализатор членов класса после статического блока.
    ClassMembersInitializerFunctionPrecededByStatic,
    /// Статический инициализатор класса.
    ClassStaticInitializerFunction,
    /// Статический инициализатор после члена класса.
    ClassStaticInitializerFunctionPrecededByMember,
    /// Неопределённый вид.
    Invalid,
}

impl FunctionKind {
    /// Последний допустимый вид (kLastFunctionKind эталона).
    pub const LAST: Self = Self::ClassStaticInitializerFunctionPrecededByMember;

    /// Числовое значение вида.
    pub const fn value(self) -> u32 {
        self as u32
    }

    /// Строит вид из сырого значения; недопустимые паникуют.
    pub const fn from_bits(value: u32) -> Self {
        match value {
            0 => FunctionKind::NormalFunction,
            1 => FunctionKind::Module,
            2 => FunctionKind::ModuleWithTopLevelAwait,
            3 => FunctionKind::BaseConstructor,
            4 => FunctionKind::DefaultBaseConstructor,
            5 => FunctionKind::DefaultDerivedConstructor,
            6 => FunctionKind::DerivedConstructor,
            7 => FunctionKind::GetterFunction,
            8 => FunctionKind::StaticGetterFunction,
            9 => FunctionKind::SetterFunction,
            10 => FunctionKind::StaticSetterFunction,
            11 => FunctionKind::ArrowFunction,
            12 => FunctionKind::AsyncArrowFunction,
            13 => FunctionKind::AsyncFunction,
            14 => FunctionKind::AsyncConciseMethod,
            15 => FunctionKind::StaticAsyncConciseMethod,
            16 => FunctionKind::AsyncConciseGeneratorMethod,
            17 => FunctionKind::StaticAsyncConciseGeneratorMethod,
            18 => FunctionKind::AsyncGeneratorFunction,
            19 => FunctionKind::GeneratorFunction,
            20 => FunctionKind::ConciseGeneratorMethod,
            21 => FunctionKind::StaticConciseGeneratorMethod,
            22 => FunctionKind::ConciseMethod,
            23 => FunctionKind::StaticConciseMethod,
            24 => FunctionKind::ClassMembersInitializerFunction,
            25 => FunctionKind::ClassMembersInitializerFunctionPrecededByStatic,
            26 => FunctionKind::ClassStaticInitializerFunction,
            27 => FunctionKind::ClassStaticInitializerFunctionPrecededByMember,
            28 => FunctionKind::Invalid,
            _ => panic!("недопустимый FunctionKind из битового поля"),
        }
    }

    /// Имя вида как FunctionKind2String эталона.
    pub const fn to_string_name(self) -> &'static str {
        match self {
            FunctionKind::NormalFunction => "NormalFunction",
            FunctionKind::ArrowFunction => "ArrowFunction",
            FunctionKind::GeneratorFunction => "GeneratorFunction",
            FunctionKind::ConciseMethod => "ConciseMethod",
            FunctionKind::StaticConciseMethod => "StaticConciseMethod",
            FunctionKind::DerivedConstructor => "DerivedConstructor",
            FunctionKind::BaseConstructor => "BaseConstructor",
            FunctionKind::GetterFunction => "GetterFunction",
            FunctionKind::StaticGetterFunction => "StaticGetterFunction",
            FunctionKind::SetterFunction => "SetterFunction",
            FunctionKind::StaticSetterFunction => "StaticSetterFunction",
            FunctionKind::AsyncFunction => "AsyncFunction",
            FunctionKind::Module => "Module",
            FunctionKind::ModuleWithTopLevelAwait => "AsyncModule",
            FunctionKind::ClassMembersInitializerFunction => "ClassMembersInitializerFunction",
            FunctionKind::ClassStaticInitializerFunction => "ClassStaticInitializerFunction",
            FunctionKind::ClassMembersInitializerFunctionPrecededByStatic => {
                "ClassMembersInitializerFunctionPrecededByStatic"
            }
            FunctionKind::ClassStaticInitializerFunctionPrecededByMember => {
                "ClassStaticInitializerFunctionPrecededByMember"
            }
            FunctionKind::DefaultBaseConstructor => "DefaultBaseConstructor",
            FunctionKind::DefaultDerivedConstructor => "DefaultDerivedConstructor",
            FunctionKind::AsyncArrowFunction => "AsyncArrowFunction",
            FunctionKind::AsyncConciseMethod => "AsyncConciseMethod",
            FunctionKind::StaticAsyncConciseMethod => "StaticAsyncConciseMethod",
            FunctionKind::ConciseGeneratorMethod => "ConciseGeneratorMethod",
            FunctionKind::StaticConciseGeneratorMethod => "StaticConciseGeneratorMethod",
            FunctionKind::AsyncConciseGeneratorMethod => "AsyncConciseGeneratorMethod",
            FunctionKind::StaticAsyncConciseGeneratorMethod => "StaticAsyncConciseGeneratorMethod",
            FunctionKind::AsyncGeneratorFunction => "AsyncGeneratorFunction",
            FunctionKind::Invalid => "Invalid",
        }
    }
}

impl crate::base::bit_field::BitFieldValue<u32> for FunctionKind {
    /// Преобразует вид в базовое слово приведением.
    fn to_base(self) -> u32 {
        self.value()
    }

    /// Преобразует слово обратно в вид.
    fn from_base(value: u32) -> Self {
        FunctionKind::from_bits(value)
    }
}

/// Диапазон видов включительно (IsInRange оригинала по bounds.h для u32).
const fn in_kind_range(kind: FunctionKind, first: FunctionKind, last: FunctionKind) -> bool {
    kind.value() >= first.value() && kind.value() <= last.value()
}

/// Стрелочная ли функция (Arrow..AsyncArrow).
pub const fn is_arrow_function(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::ArrowFunction, FunctionKind::AsyncArrowFunction)
}

/// Модуль ли (Module..ModuleWithTopLevelAwait).
pub const fn is_module(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::Module, FunctionKind::ModuleWithTopLevelAwait)
}

/// Модуль с top-level await ли.
pub const fn is_module_with_top_level_await(kind: FunctionKind) -> bool {
    matches!(kind, FunctionKind::ModuleWithTopLevelAwait)
}

/// Асинхронная генераторная ли функция (AsyncConciseGenerator..AsyncGenerator).
pub const fn is_async_generator_function(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::AsyncConciseGeneratorMethod, FunctionKind::AsyncGeneratorFunction)
}

/// Генераторная ли функция (AsyncConciseGenerator..StaticConciseGenerator).
pub const fn is_generator_function(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::AsyncConciseGeneratorMethod, FunctionKind::StaticConciseGeneratorMethod)
}

/// Асинхронная ли функция (AsyncArrow..AsyncGenerator).
pub const fn is_async_function(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::AsyncArrowFunction, FunctionKind::AsyncGeneratorFunction)
}

/// Возобновляемая ли функция (генератор, async или модуль).
pub const fn is_resumable_function(kind: FunctionKind) -> bool {
    is_generator_function(kind) || is_async_function(kind) || is_module(kind)
}

/// Краткий метод ли (две группы concise в заголовке).
pub const fn is_concise_method(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::AsyncConciseMethod, FunctionKind::StaticAsyncConciseGeneratorMethod)
        || in_kind_range(
            kind,
            FunctionKind::ConciseGeneratorMethod,
            FunctionKind::ClassStaticInitializerFunctionPrecededByMember,
        )
}

/// Строгая функция без prototype ли (диапазоны заголовка).
pub const fn is_strict_function_without_prototype(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::GetterFunction, FunctionKind::AsyncArrowFunction)
        || in_kind_range(kind, FunctionKind::AsyncConciseMethod, FunctionKind::StaticAsyncConciseGeneratorMethod)
        || in_kind_range(
            kind,
            FunctionKind::ConciseGeneratorMethod,
            FunctionKind::ClassStaticInitializerFunctionPrecededByMember,
        )
}

/// Геттер ли (Getter..StaticGetter).
pub const fn is_getter_function(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::GetterFunction, FunctionKind::StaticGetterFunction)
}

/// Сеттер ли (Setter..StaticSetter).
pub const fn is_setter_function(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::SetterFunction, FunctionKind::StaticSetterFunction)
}

/// Аксессор ли (Getter..StaticSetter).
pub const fn is_accessor_function(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::GetterFunction, FunctionKind::StaticSetterFunction)
}

/// Конструктор по умолчанию ли (DefaultBase..DefaultDerived).
pub const fn is_default_constructor(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::DefaultBaseConstructor, FunctionKind::DefaultDerivedConstructor)
}

/// Базовый конструктор ли (Base..DefaultBase).
pub const fn is_base_constructor(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::BaseConstructor, FunctionKind::DefaultBaseConstructor)
}

/// Производный конструктор ли (DefaultDerived..Derived).
pub const fn is_derived_constructor(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::DefaultDerivedConstructor, FunctionKind::DerivedConstructor)
}

/// Классовый конструктор ли (Base..Derived).
pub const fn is_class_constructor(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::BaseConstructor, FunctionKind::DerivedConstructor)
}

/// Инициализатор класса ли (MembersInit..PrecededByMember).
pub const fn is_class_initializer_function(kind: FunctionKind) -> bool {
    in_kind_range(
        kind,
        FunctionKind::ClassMembersInitializerFunction,
        FunctionKind::ClassStaticInitializerFunctionPrecededByMember,
    )
}

/// Инициализатор экземпляра класса ли (MembersInit..PrecededByStatic).
pub const fn is_class_instance_initializer_function(kind: FunctionKind) -> bool {
    in_kind_range(
        kind,
        FunctionKind::ClassMembersInitializerFunction,
        FunctionKind::ClassMembersInitializerFunctionPrecededByStatic,
    )
}

/// Статический инициализатор класса ли (ClassStaticInit..PrecededByMember).
pub const fn is_class_static_initializer_function(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::ClassStaticInitializerFunction, FunctionKind::ClassStaticInitializerFunctionPrecededByMember)
}

/// Конструируемая ли функция (Normal..Derived).
pub const fn is_constructable(kind: FunctionKind) -> bool {
    in_kind_range(kind, FunctionKind::NormalFunction, FunctionKind::DerivedConstructor)
}

/// Статическая ли функция (перечень заголовка).
pub const fn is_static(kind: FunctionKind) -> bool {
    matches!(
        kind,
        FunctionKind::StaticGetterFunction
            | FunctionKind::StaticSetterFunction
            | FunctionKind::StaticConciseMethod
            | FunctionKind::StaticConciseGeneratorMethod
            | FunctionKind::StaticAsyncConciseMethod
            | FunctionKind::StaticAsyncConciseGeneratorMethod
            | FunctionKind::ClassStaticInitializerFunction
            | FunctionKind::ClassStaticInitializerFunctionPrecededByMember
    )
}

/// Привязывает ли super (краткий метод, аксессор или конструктор класса).
pub const fn binds_super(kind: FunctionKind) -> bool {
    is_concise_method(kind) || is_accessor_function(kind) || is_class_constructor(kind)
}

#[cfg(test)]
mod tests {
    use super::super::function_kind::*;

    /// Проверяет значения FunctionKind и диапазонные предикаты заголовка.
    #[test]
    fn function_kind_values_and_predicates() {
        assert_eq!(FunctionKind::NormalFunction.value(), 0);
        assert_eq!(FunctionKind::Module.value(), 1);
        assert_eq!(FunctionKind::ModuleWithTopLevelAwait.value(), 2);
        assert_eq!(FunctionKind::BaseConstructor.value(), 3);
        assert_eq!(FunctionKind::DefaultBaseConstructor.value(), 4);
        assert_eq!(FunctionKind::DefaultDerivedConstructor.value(), 5);
        assert_eq!(FunctionKind::DerivedConstructor.value(), 6);
        assert_eq!(FunctionKind::GetterFunction.value(), 7);
        assert_eq!(FunctionKind::StaticGetterFunction.value(), 8);
        assert_eq!(FunctionKind::SetterFunction.value(), 9);
        assert_eq!(FunctionKind::StaticSetterFunction.value(), 10);
        assert_eq!(FunctionKind::ArrowFunction.value(), 11);
        assert_eq!(FunctionKind::AsyncArrowFunction.value(), 12);
        assert_eq!(FunctionKind::AsyncFunction.value(), 13);
        assert_eq!(FunctionKind::GeneratorFunction.value(), 19);
        assert_eq!(FunctionKind::ConciseMethod.value(), 22);
        assert_eq!(FunctionKind::ClassStaticInitializerFunctionPrecededByMember.value(), 27);
        assert_eq!(FunctionKind::Invalid.value(), 28);
        assert_eq!(FunctionKind::LAST.value(), 27);
        assert_eq!(K_FUNCTION_KIND_BIT_SIZE, 5);
        assert!(is_arrow_function(FunctionKind::AsyncArrowFunction));
        assert!(!is_arrow_function(FunctionKind::AsyncFunction));
        assert!(is_module(FunctionKind::ModuleWithTopLevelAwait));
        assert!(is_async_generator_function(FunctionKind::AsyncGeneratorFunction));
        assert!(is_generator_function(FunctionKind::GeneratorFunction));
        assert!(is_async_function(FunctionKind::AsyncConciseMethod));
        assert!(is_resumable_function(FunctionKind::GeneratorFunction));
        assert!(is_concise_method(FunctionKind::ClassStaticInitializerFunction));
        assert!(is_strict_function_without_prototype(FunctionKind::GetterFunction));
        assert!(is_getter_function(FunctionKind::StaticGetterFunction));
        assert!(is_setter_function(FunctionKind::SetterFunction));
        assert!(is_accessor_function(FunctionKind::StaticSetterFunction));
        assert!(is_default_constructor(FunctionKind::DefaultDerivedConstructor));
        assert!(is_base_constructor(FunctionKind::DefaultBaseConstructor));
        assert!(is_derived_constructor(FunctionKind::DerivedConstructor));
        assert!(is_class_constructor(FunctionKind::DerivedConstructor));
        assert!(is_class_initializer_function(FunctionKind::ClassMembersInitializerFunction));
        assert!(is_class_instance_initializer_function(FunctionKind::ClassMembersInitializerFunctionPrecededByStatic));
        assert!(is_class_static_initializer_function(FunctionKind::ClassStaticInitializerFunction));
        assert!(is_constructable(FunctionKind::DerivedConstructor));
        assert!(!is_constructable(FunctionKind::GetterFunction));
        assert!(is_static(FunctionKind::StaticConciseMethod));
        assert!(!is_static(FunctionKind::ConciseMethod));
        assert!(binds_super(FunctionKind::GetterFunction));
        assert!(!binds_super(FunctionKind::NormalFunction));
        assert_eq!(FunctionKind::AsyncArrowFunction.to_string_name(), "AsyncArrowFunction");
        assert_eq!(FunctionKind::ModuleWithTopLevelAwait.to_string_name(), "AsyncModule");
        assert_eq!(FunctionKind::Invalid.to_string_name(), "Invalid");
    }
}
