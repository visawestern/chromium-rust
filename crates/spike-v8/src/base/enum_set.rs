//! Порт `v8/src/base/enum-set.h` эталона R0: битовое множество перечислений.
//!
//! Соответствие имён: `EnumSet<E, T>` → [`EnumSet`], `Mask(element)` →
//! [`EnumElement::enum_mask`], `empty()` → [`EnumSet::is_empty`],
//! `ToIntegral`/`FromIntegral` → [`EnumSet::to_integral`] /
//! [`EnumSet::from_integral`], вывод `operator<<` → `Debug` в формате
//! `{0, 2}`. Реализация элемента обязана возвращать маску `1 << index`
//! и индекс; в C++ это вычисляет сам EnumSet из underlying-значения.

use std::marker::PhantomData;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not, Sub, SubAssign};

/// Хранилище битов множества перечислений.
pub trait EnumStorage:
    Copy + Default + PartialEq + Eq + PartialOrd + Ord + BitOr<Output = Self> + BitAnd<Output = Self> + Not<Output = Self> + Sub<Output = Self>
{
    /// Единица хранилища для арифметики битов.
    const ONE: Self;
    /// Число младших нулевых битов ненулевого значения
    /// (`bits::CountTrailingZerosNonZero` в эталоне).
    fn trailing_zeros_nonzero(self) -> u32;
}

macro_rules! impl_enum_storage {
    ($($t:ty => $u:ty),+) => {
        $(
            impl EnumStorage for $t {
                /// Единица хранилища.
                const ONE: Self = 1;
                /// Число младших нулевых битов ненулевого значения.
                fn trailing_zeros_nonzero(self) -> u32 {
                    (self as $u).trailing_zeros()
                }
            }
        )*
    };
}

impl_enum_storage!(
    u8 => u8, u16 => u16, u32 => u32, u64 => u64, u128 => u128, usize => usize,
    i8 => u8, i16 => u16, i32 => u32, i64 => u64, i128 => u128, isize => usize
);

/// Элемент перечисления, укладываемый в хранилище `T` одной маской.
pub trait EnumElement<T>: Copy {
    /// Маска элемента в хранилище (`Mask(element)` в эталоне).
    fn enum_mask(self) -> T;
    /// Числовой индекс элемента для вывода (`static_cast<E>` в эталоне).
    fn enum_index(self) -> u32;
}

/// Битовое множество значений перечисления `E` в хранилище `T`.
pub struct EnumSet<E, T = i32> {
    bits_: T,
    _marker: PhantomData<E>,
}

impl<E, T> EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Пустое множество (bits равны нулю).
    ///
    /// Вход: нет.
    /// Выход: пустое множество.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn new() -> Self {
        EnumSet { bits_: T::default(), _marker: PhantomData }
    }

    /// Множество из списка элементов (initializer_list в эталоне).
    ///
    /// Вход: `elements` — начальные элементы.
    /// Выход: множество с битами элементов.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn from_elements(elements: &[E]) -> Self {
        let mut set = EnumSet::new();
        for element in elements {
            set.add(*element);
        }
        set
    }

    /// Множество из готовых битов (`FromIntegral` в эталоне).
    ///
    /// Вход: `bits` — биты хранилища как есть.
    /// Выход: множество с этими битами.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_integral(bits_: T) -> Self {
        EnumSet { bits_, _marker: PhantomData }
    }

    /// Готовые биты хранилища (`ToIntegral` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: биты хранилища.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn to_integral(&self) -> T {
        self.bits_
    }

    /// Пусто ли множество (`empty()` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: true при нулевых битах.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn is_empty(&self) -> bool {
        self.bits_ == T::default()
    }

    /// Содержит ли множество элемент.
    ///
    /// Вход: `element`.
    /// Выход: true при установленном бите элемента.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn contains(&self, element: E) -> bool {
        (self.bits_ & element.enum_mask()) != T::default()
    }

    /// Содержит ли множество все элементы другого (`contains_all`).
    ///
    /// Вход: `set`.
    /// Выход: true, когда все биты `set` установлены здесь.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn contains_all(&self, set: EnumSet<E, T>) -> bool {
        (self.bits_ & set.bits_) == set.bits_
    }

    /// Пересекается ли множество с другим (`contains_any`).
    ///
    /// Вход: `set`.
    /// Выход: true при хотя бы одном общем бите.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn contains_any(&self, set: EnumSet<E, T>) -> bool {
        (self.bits_ & set.bits_) != T::default()
    }

    /// Состоит ли множество ровно из одного элемента (`contains_only`).
    ///
    /// Вход: `element`.
    /// Выход: true при битах, равных маске элемента.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn contains_only(&self, element: E) -> bool {
        self.bits_ == element.enum_mask()
    }

    /// Является ли множество подмножеством другого (`is_subset_of`).
    ///
    /// Вход: `set`.
    /// Выход: true, когда все биты этого множества есть в `set`.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn is_subset_of(&self, set: EnumSet<E, T>) -> bool {
        (self.bits_ & set.bits_) == self.bits_
    }

    /// Добавляет элемент (`Add(E)` в эталоне).
    ///
    /// Вход: `element`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: устанавливает бит.
    pub fn add(&mut self, element: E) {
        self.bits_ = self.bits_ | element.enum_mask();
    }

    /// Добавляет все элементы другого множества (`Add(EnumSet)`).
    ///
    /// Вход: `set`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: устанавливает биты.
    pub fn add_set(&mut self, set: EnumSet<E, T>) {
        self.bits_ = self.bits_ | set.bits_;
    }

    /// Удаляет элемент (`Remove(E)` в эталоне).
    ///
    /// Вход: `element`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: сбрасывает бит.
    pub fn remove(&mut self, element: E) {
        self.bits_ = self.bits_ & !element.enum_mask();
    }

    /// Удаляет все элементы другого множества (`Remove(EnumSet)`).
    ///
    /// Вход: `set`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: сбрасывает биты.
    pub fn remove_set(&mut self, set: EnumSet<E, T>) {
        self.bits_ = self.bits_ & !set.bits_;
    }

    /// Очищает множество (`RemoveAll` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: сбрасывает все биты.
    pub fn remove_all(&mut self) {
        self.bits_ = T::default();
    }

    /// Оставляет только пересечение (`Intersect` в эталоне).
    ///
    /// Вход: `set`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: сбрасывает лишние биты.
    pub fn intersect(&mut self, set: EnumSet<E, T>) {
        self.bits_ = self.bits_ & set.bits_;
    }
}

impl<E, T> Default for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Пустое множество по умолчанию, как `EnumSet() = default` с bits_ = 0.
    fn default() -> Self {
        EnumSet::new()
    }
}

impl<E, T> Clone for EnumSet<E, T>
where
    T: Copy,
{
    /// Клонирует биты множества.
    fn clone(&self) -> Self {
        *self
    }
}

impl<E, T> Copy for EnumSet<E, T> where T: Copy {}

impl<E, T> PartialEq for EnumSet<E, T>
where
    T: PartialEq,
{
    /// Сравнивает биты множеств, как defaulted равенство в эталоне.
    fn eq(&self, other: &Self) -> bool {
        self.bits_ == other.bits_
    }
}

impl<E, T> Eq for EnumSet<E, T> where T: Eq {}

impl<E, T> PartialOrd for EnumSet<E, T>
where
    T: PartialOrd,
{
    /// Сравнивает биты множеств с частичным порядком.
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.bits_.partial_cmp(&other.bits_)
    }
}

impl<E, T> Ord for EnumSet<E, T>
where
    T: Ord,
{
    /// Сравнивает биты множеств, как defaulted `operator<=>` в эталоне.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.bits_.cmp(&other.bits_)
    }
}

impl<E, T> Not for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    type Output = Self;
    /// Инвертирует все биты хранилища, как `operator~` в эталоне.
    fn not(self) -> Self {
        EnumSet::from_integral(!self.bits_)
    }
}

impl<E, T> BitOr for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    type Output = Self;
    /// Объединяет два множества (`operator|` в эталоне).
    fn bitor(self, rhs: Self) -> Self {
        EnumSet::from_integral(self.bits_ | rhs.bits_)
    }
}

impl<E, T> BitAnd for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    type Output = Self;
    /// Пересекает два множества (`operator&` в эталоне).
    fn bitand(self, rhs: Self) -> Self {
        EnumSet::from_integral(self.bits_ & rhs.bits_)
    }
}

impl<E, T> Sub for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    type Output = Self;
    /// Вычитает биты другого множества (`operator-` в эталоне).
    fn sub(self, rhs: Self) -> Self {
        EnumSet::from_integral(self.bits_ & !rhs.bits_)
    }
}

impl<E, T> BitOr<E> for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    type Output = Self;
    /// Добавляет элемент к копии множества (`operator|(E)` в эталоне).
    fn bitor(self, rhs: E) -> Self {
        EnumSet::from_integral(self.bits_ | rhs.enum_mask())
    }
}

impl<E, T> BitAnd<E> for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    type Output = Self;
    /// Оставляет только бит элемента (`operator&(E)` в эталоне).
    fn bitand(self, rhs: E) -> Self {
        EnumSet::from_integral(self.bits_ & rhs.enum_mask())
    }
}

impl<E, T> Sub<E> for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    type Output = Self;
    /// Удаляет бит элемента из копии (`operator-(E)` в эталоне).
    fn sub(self, rhs: E) -> Self {
        EnumSet::from_integral(self.bits_ & !rhs.enum_mask())
    }
}

impl<E, T> BitOrAssign for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Добавляет элементы другого множества на месте (`operator|=` в эталоне).
    fn bitor_assign(&mut self, rhs: Self) {
        self.bits_ = self.bits_ | rhs.bits_;
    }
}

impl<E, T> BitAndAssign for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Пересекает с другим множеством на месте (`operator&=` в эталоне).
    fn bitand_assign(&mut self, rhs: Self) {
        self.bits_ = self.bits_ & rhs.bits_;
    }
}

impl<E, T> SubAssign for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Вычитает другое множество на месте (`operator-=` в эталоне).
    fn sub_assign(&mut self, rhs: Self) {
        self.bits_ = self.bits_ & !rhs.bits_;
    }
}

impl<E, T> BitOrAssign<E> for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Добавляет элемент на месте (`operator|=(E)` в эталоне).
    fn bitor_assign(&mut self, rhs: E) {
        self.bits_ = self.bits_ | rhs.enum_mask();
    }
}

impl<E, T> BitAndAssign<E> for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Оставляет только бит элемента на месте (`operator&=(E)` в эталоне).
    fn bitand_assign(&mut self, rhs: E) {
        self.bits_ = self.bits_ & rhs.enum_mask();
    }
}

impl<E, T> SubAssign<E> for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Удаляет бит элемента на месте (`operator-=(E)` в эталоне).
    fn sub_assign(&mut self, rhs: E) {
        self.bits_ = self.bits_ & !rhs.enum_mask();
    }
}

impl<E, T> std::fmt::Debug for EnumSet<E, T>
where
    E: EnumElement<T>,
    T: EnumStorage,
{
    /// Выводит индексы установленных битов через запятую, как `operator<<`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("{")?;
        let mut bits = self.bits_;
        let mut first = true;
        while bits != T::default() {
            if !first {
                f.write_str(", ")?;
            }
            first = false;
            let index = bits.trailing_zeros_nonzero();
            write!(f, "{index}")?;
            bits = bits & (bits - T::ONE);
        }
        f.write_str("}")
    }
}

#[cfg(test)]
mod tests {
    use super::super::enum_set::{EnumElement, EnumSet};

    /// Права файла как перечисление эталонного примера EnumSet.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[repr(i32)]
    enum Perm {
        /// Чтение.
        Read = 0,
        /// Запись.
        Write = 1,
        /// Исполнение.
        Exec = 2,
    }

    impl EnumElement<i32> for Perm {
        /// Возвращает маску элемента как сдвиг единицы на его индекс.
        fn enum_mask(self) -> i32 {
            1 << (self as i32)
        }

        /// Возвращает числовой индекс элемента.
        fn enum_index(self) -> u32 {
            self as u32
        }
    }

    /// Проверяет базовые операции множества перечисления.
    #[test]
    fn enum_set_operations() {
        let empty = EnumSet::<Perm, i32>::new();
        assert!(empty.is_empty());
        assert_eq!(empty.to_integral(), 0);
        let set = EnumSet::from_elements(&[Perm::Read, Perm::Exec]);
        assert_eq!(set.to_integral(), 0b101);
        assert!(set.contains(Perm::Read));
        assert!(!set.contains(Perm::Write));
        assert!(!set.is_empty());
        assert!(set.contains_all(EnumSet::from_elements(&[Perm::Read])));
        assert!(set.contains_any(EnumSet::from_elements(&[Perm::Write, Perm::Exec])));
        assert!(set.is_subset_of(EnumSet::from_integral(0b111)));
        assert!(!set.contains_only(Perm::Read));
        assert!(EnumSet::from_integral(0b010).contains_only(Perm::Write));
    }

    /// Проверяет изменение на месте, операторы и вывод по образцу operator<<.
    #[test]
    fn enum_set_mutation_and_ops() {
        let mut set = EnumSet::from_elements(&[Perm::Read]);
        set.add(Perm::Write);
        set.add_set(EnumSet::from_elements(&[Perm::Exec]));
        assert_eq!(set.to_integral(), 0b111);
        set.remove(Perm::Write);
        assert_eq!(set.to_integral(), 0b101);
        set.intersect(EnumSet::from_elements(&[Perm::Exec]));
        assert_eq!(set.to_integral(), 0b100);
        set.remove_all();
        assert!(set.is_empty());
        let a = EnumSet::from_elements(&[Perm::Read, Perm::Write]);
        let b = EnumSet::from_elements(&[Perm::Write, Perm::Exec]);
        assert_eq!((a | b).to_integral(), 0b111);
        assert_eq!((a & b).to_integral(), 0b010);
        assert_eq!((a - b).to_integral(), 0b001);
        assert_eq!((a | Perm::Exec).to_integral(), 0b111);
        assert_eq!((a & Perm::Read).to_integral(), 0b001);
        assert_eq!((a - Perm::Read).to_integral(), 0b010);
        assert_eq!((!EnumSet::<Perm, i32>::from_integral(0b101)).to_integral(), !0b101i32);
        assert_eq!(format!("{:?}", EnumSet::from_elements(&[Perm::Read, Perm::Exec])), "{0, 2}");
        let mut c = a;
        c |= b;
        assert_eq!(c.to_integral(), 0b111);
        c -= Perm::Read;
        assert_eq!(c.to_integral(), 0b110);
    }
}
