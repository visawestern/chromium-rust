//! Порт `v8/src/base/strong-alias.h` эталона R0: сильно типизированные
//! алиасы базовых значений с теговым типом (`SafeHeapObjectSize` и т.п.).
//!
//! Соответствие имён: `StrongAlias<TagType, UnderlyingType>` →
//! [`StrongAlias`], `is_strong_alias<T>` → [`IsStrongAlias`], `hash_value`
//! → реализация [`super::hashing::V8Hash`], `std::hash` → `std::hash::Hash`.
//! Разные теги дают разные типы Rust, поэтому смешение алиасов с одним
//! базовым типом не компилируется, как и в эталоне.

use std::marker::PhantomData;

/// Сильно типизированный алиас значения `T` с тегом `Tag`.
pub struct StrongAlias<Tag, T> {
    value_: T,
    _tag: PhantomData<Tag>,
}

/// Признак того, что тип является сильным алиасом (`is_strong_alias`).
pub trait IsStrongAlias {
    /// Теговый тип алиаса.
    type TagType;
    /// Базовый тип алиаса.
    type UnderlyingType;
}

impl<Tag, T> IsStrongAlias for StrongAlias<Tag, T> {
    /// Теговый тип алиаса.
    type TagType = Tag;
    /// Базовый тип алиаса.
    type UnderlyingType = T;
}

impl<Tag, T> StrongAlias<Tag, T> {
    /// Создаёт алиас из базового значения (explicit-конструктор эталона).
    ///
    /// Вход: `value` — базовое значение.
    /// Выход: алиас с этим значением.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new(value_: T) -> Self {
        StrongAlias { value_, _tag: PhantomData }
    }

    /// Ссылка на базовое значение (`value() &` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: ссылка на значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn value(&self) -> &T {
        &self.value_
    }

    /// Мутабельная ссылка на базовое значение.
    ///
    /// Вход: нет.
    /// Выход: изменяемая ссылка.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn value_mut(&mut self) -> &mut T {
        &mut self.value_
    }

    /// Забирает базовое значение (`value() &&` в эталоне).
    ///
    /// Вход: нет (self по значению).
    /// Выход: базовое значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn into_value(self) -> T {
        self.value_
    }

    /// Ссылка на базовое значение как `AsRef` (`operator const T&` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: ссылка на значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn as_underlying(&self) -> &T {
        &self.value_
    }
}

impl<Tag, T> Default for StrongAlias<Tag, T>
where
    T: Default,
{
    /// Значение по умолчанию из базового типа, как `StrongAlias() = default`.
    fn default() -> Self {
        StrongAlias { value_: T::default(), _tag: PhantomData }
    }
}

impl<Tag, T> Clone for StrongAlias<Tag, T>
where
    T: Clone,
{
    /// Клонирует базовое значение.
    fn clone(&self) -> Self {
        StrongAlias { value_: self.value_.clone(), _tag: PhantomData }
    }
}

impl<Tag, T> Copy for StrongAlias<Tag, T> where T: Copy {}

impl<Tag, T> PartialEq for StrongAlias<Tag, T>
where
    T: PartialEq,
{
    /// Сравнивает базовые значения, как defaulted `operator==` в эталоне.
    fn eq(&self, other: &Self) -> bool {
        self.value_ == other.value_
    }
}

impl<Tag, T> Eq for StrongAlias<Tag, T> where T: Eq {}

impl<Tag, T> PartialOrd for StrongAlias<Tag, T>
where
    T: PartialOrd,
{
    /// Сравнивает базовые значения с частичным порядком.
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.value_.partial_cmp(&other.value_)
    }
}

impl<Tag, T> Ord for StrongAlias<Tag, T>
where
    T: Ord,
{
    /// Сравнивает базовые значения, как defaulted `operator<=>` в эталоне.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.value_.cmp(&other.value_)
    }
}

impl<Tag, T> std::hash::Hash for StrongAlias<Tag, T>
where
    T: std::hash::Hash,
{
    /// Хеширует базовое значение, как `std::hash<StrongAlias>` в эталоне.
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.value_.hash(state);
    }
}

impl<Tag, T> std::ops::Deref for StrongAlias<Tag, T> {
    type Target = T;
    /// Доступ к базовому значению как в `operator->` эталона.
    fn deref(&self) -> &T {
        &self.value_
    }
}

impl<Tag, T> std::ops::DerefMut for StrongAlias<Tag, T> {
    /// Мутабельный доступ к базовому значению как в `operator*` эталона.
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value_
    }
}

impl<Tag, T> AsRef<T> for StrongAlias<Tag, T> {
    /// Базовое значение по ссылке, как преобразование в `const T&`.
    fn as_ref(&self) -> &T {
        &self.value_
    }
}

impl<Tag, T> std::fmt::Debug for StrongAlias<Tag, T>
where
    T: std::fmt::Debug,
{
    /// Форматирует базовое значение.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.value_.fmt(f)
    }
}

impl<Tag, T> std::fmt::Display for StrongAlias<Tag, T>
where
    T: std::fmt::Display,
{
    /// Выводит базовое значение, как `operator<<` в эталоне.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.value_.fmt(f)
    }
}

impl<Tag, T> super::hashing::V8Hash for StrongAlias<Tag, T>
where
    T: super::hashing::V8Hash,
{
    /// Хеш базового значения, как `hash_value` в эталоне.
    fn v8_hash(&self) -> usize {
        self.value_.v8_hash()
    }
}

#[cfg(test)]
mod tests {
    use super::super::hashing::V8Hash;
    use super::super::strong_alias::{IsStrongAlias, StrongAlias};

    /// Теговый тип размера heap object из heap-object.h эталона.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct HeapObjectSizeTag;

    /// Другой теговый тип того же базового типа для проверки несовместимости.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct OtherTag;

    /// Проверяет доступ к значению, сравнение и хеш сильного алиаса.
    #[test]
    fn alias_value_compare_hash() {
        type Size = StrongAlias<HeapObjectSizeTag, u32>;
        let a = Size::new(10);
        assert_eq!(*a.value(), 10);
        assert_eq!(*a, 10);
        let mut b = Size::new(20);
        *b.value_mut() = 10;
        assert_eq!(a, b);
        assert!(Size::new(1) < Size::new(2));
        assert_eq!(a.v8_hash(), 10u32.v8_hash());
        assert_eq!(a.into_value(), 10);
        let defaulted = Size::default();
        assert_eq!(*defaulted.value(), 0);
    }

    /// Проверяет признак сильного алиаса и совместимость с обёртками из эталона.
    #[test]
    fn alias_trait_recognition() {
        /// Требует реализацию признака сильного алиаса для типа `T`.
        fn assert_alias<T: IsStrongAlias>() {}
        assert_alias::<StrongAlias<OtherTag, u64>>();
        assert_alias::<StrongAlias<HeapObjectSizeTag, bool>>();
    }
}
