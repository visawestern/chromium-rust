//! Порт `UnalignedSlot<T>` из `v8/src/objects/slots.h` эталона R0:
//! итератор по невыровненным значениям через Reference-прокси.
//!
//! Соответствие имён: `UnalignedSlot` → [`UnalignedSlot`],
//! `Reference` → [`UnalignedReference`], `operator*` →
//! [`UnalignedSlot::deref_ref`], `operator[]` → [`UnalignedSlot::index`],
//! неявное преобразование Reference в T → [`UnalignedReference::value`]
//! (в Rust чтение сырого адреса остаётся unsafe-контрактом).
//! Выравнивание в заголовке равно 1: проверок адреса нет.

use super::tagged::{Address, K_NULL_ADDRESS};
use std::marker::PhantomData;

/// Итератор невыровненных значений типа T (UnalignedSlot в эталоне).
pub struct UnalignedSlot<T> {
    ptr_: Address,
    _t: PhantomData<T>,
}

impl<T> Clone for UnalignedSlot<T> {
    /// Клонирует адрес слота.
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for UnalignedSlot<T> {}

impl<T> PartialEq for UnalignedSlot<T> {
    /// Сравнивает адреса слотов.
    fn eq(&self, other: &Self) -> bool {
        self.ptr_ == other.ptr_
    }
}

impl<T> Eq for UnalignedSlot<T> {}

impl<T> PartialOrd for UnalignedSlot<T> {
    /// Сравнивает адреса слотов с частичным порядком.
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for UnalignedSlot<T> {
    /// Сравнивает адреса слотов.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.ptr_.cmp(&other.ptr_)
    }
}

impl<T> std::fmt::Debug for UnalignedSlot<T> {
    /// Форматирует адрес слота.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "UnalignedSlot({:#x})", self.ptr_)
    }
}

impl<T> Default for UnalignedSlot<T> {
    /// Нулевой адрес как пустой итератор эталона.
    fn default() -> Self {
        UnalignedSlot { ptr_: K_NULL_ADDRESS, _t: PhantomData }
    }
}

impl<T> UnalignedSlot<T> {
    /// Создаёт итератор по адресу без проверки выравнивания.
    ///
    /// Вход: `ptr_` — адрес элемента (выравнивание не требуется).
    /// Выход: итератор.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_address(ptr_: Address) -> Self {
        UnalignedSlot { ptr_, _t: PhantomData }
    }

    /// Создаёт итератор из сырого указателя (конструктор T* в эталоне).
    ///
    /// Вход: `ptr`.
    /// Выход: итератор с адресом указателя.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn from_ptr(ptr: *const T) -> Self {
        UnalignedSlot { ptr_: ptr as Address, _t: PhantomData }
    }

    /// Адрес текущего элемента.
    pub const fn address(&self) -> Address {
        self.ptr_
    }

    /// Ссылка-прокси на текущий элемент (`operator*` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: прокси на адрес слота.
    /// Зависимости: [`UnalignedReference`]. Побочные эффекты: нет.
    pub const fn deref_ref(&self) -> UnalignedReference<T> {
        UnalignedReference { address_: self.ptr_, _t: PhantomData }
    }

    /// Ссылка-прокси на элемент со знакомым индексом (`operator[]`).
    ///
    /// Вход: `i` — знаковое смещение в элементах.
    /// Выход: прокси по адресу со сдвигом i * size_of::<T>().
    /// Зависимости: [`UnalignedReference`]. Побочные эффекты: нет.
    pub const fn index(&self, i: i32) -> UnalignedReference<T> {
        UnalignedReference {
            address_: ((self.ptr_ as isize).wrapping_add(i as isize * std::mem::size_of::<T>() as isize)) as Address,
            _t: PhantomData,
        }
    }

    /// Префиксный инкремент на один элемент.
    pub const fn prefix_inc(&mut self) -> &mut Self {
        self.ptr_ = self.ptr_.wrapping_add(std::mem::size_of::<T>());
        self
    }

    /// Постфиксный инкремент на один элемент.
    pub const fn postfix_inc(&mut self) -> Self {
        let old = *self;
        self.prefix_inc();
        old
    }

    /// Префиксный декремент на один элемент.
    pub const fn prefix_dec(&mut self) -> &mut Self {
        self.ptr_ = self.ptr_.wrapping_sub(std::mem::size_of::<T>());
        self
    }

    /// Постфиксный декремент на один элемент.
    pub const fn postfix_dec(&mut self) -> Self {
        let old = *self;
        self.prefix_dec();
        old
    }
}

impl<T> std::ops::Add<u32> for UnalignedSlot<T> {
    type Output = Self;
    /// Сдвигает итератор вперёд на i элементов.
    fn add(self, i: u32) -> Self {
        UnalignedSlot {
            ptr_: self.ptr_.wrapping_add((i as usize).wrapping_mul(std::mem::size_of::<T>())),
            _t: PhantomData,
        }
    }
}

impl<T> std::ops::Sub<u32> for UnalignedSlot<T> {
    type Output = Self;
    /// Сдвигает итератор назад на i элементов.
    fn sub(self, i: u32) -> Self {
        UnalignedSlot {
            ptr_: self.ptr_.wrapping_sub((i as usize).wrapping_mul(std::mem::size_of::<T>())),
            _t: PhantomData,
        }
    }
}

impl<T> std::ops::AddAssign<u32> for UnalignedSlot<T> {
    /// Сдвигает итератор вперёд на месте.
    fn add_assign(&mut self, i: u32) {
        self.ptr_ = self.ptr_.wrapping_add((i as usize).wrapping_mul(std::mem::size_of::<T>()));
    }
}

impl<T> std::ops::SubAssign<u32> for UnalignedSlot<T> {
    /// Сдвигает итератор назад на месте.
    fn sub_assign(&mut self, i: u32) {
        self.ptr_ = self.ptr_.wrapping_sub((i as usize).wrapping_mul(std::mem::size_of::<T>()));
    }
}

impl<T> std::ops::Sub for UnalignedSlot<T> {
    type Output = i32;
    /// Знаковая разница в элементах (difference_type = int в эталоне).
    fn sub(self, other: Self) -> i32 {
        (self.ptr_ as isize).wrapping_sub(other.ptr_ as isize).wrapping_div(std::mem::size_of::<T>() as isize) as i32
    }
}

/// Прокси-ссылка на невыровненное значение (Reference в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnalignedReference<T> {
    address_: Address,
    _t: PhantomData<T>,
}

impl<T> UnalignedReference<T> {
    /// Создаёт прокси по адресу.
    ///
    /// Вход: `address_` — адрес значения.
    /// Выход: прокси.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_address(address_: Address) -> Self {
        UnalignedReference { address_, _t: PhantomData }
    }

    /// Адрес проксируемого значения.
    pub const fn address(&self) -> Address {
        self.address_
    }

    /// Читает значение без выравнивания.
    ///
    /// Вход: нет.
    /// Выход: значение по адресу.
    /// Зависимости: [`crate::base::memory::read_unaligned_value_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Адрес обязан быть валиден на size_of::<T>() байтов; требование безопасности.
    pub unsafe fn value(&self) -> T
    where
        T: Copy,
    {
        // SAFETY: контракт функции — валидные входные байты по адресу.
        unsafe {
            crate::base::memory::read_unaligned_value_at::<T>(self.address_ as *const u8)
        }
    }

    /// Записывает значение без выравнивания.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: [`crate::base::memory::write_unaligned_value_at`]. Побочные эффекты: записывает значение.
    ///
    /// # Safety
    /// Адрес обязан быть валиден на size_of::<T>() байтов; требование безопасности.
    pub unsafe fn set_value(&mut self, value: T)
    where
        T: Copy,
    {
        // SAFETY: контракт функции — валидные выходные байты по адресу.
        unsafe {
            crate::base::memory::write_unaligned_value_at::<T>(self.address_ as *mut u8, value);
        }
    }

    /// Присваивает значение из другого прокси (operator= в эталоне).
    ///
    /// Вход: `other`.
    /// Выход: нет.
    /// Зависимости: [`UnalignedReference::value`], [`UnalignedReference::set_value`].
    /// Побочные эффекты: записывает значение.
    ///
    /// # Safety
    /// Оба адреса обязаны быть валидны на size_of::<T>() байтов; требование безопасности.
    pub unsafe fn assign_from(&mut self, other: &Self)
    where
        T: Copy,
    {
        // SAFETY: контракт функции — валидные адреса обоих прокси.
        unsafe {
            let v = other.value();
            self.set_value(v);
        }
    }

    /// Обменивает значения с другим прокси (swap в эталоне).
    ///
    /// Вход: `other`.
    /// Выход: нет.
    /// Зависимости: [`UnalignedReference::value`], [`UnalignedReference::set_value`].
    /// Побочные эффекты: записывает оба адреса.
    ///
    /// # Safety
    /// Оба адреса обязаны быть валидны и непересекающимися; требование безопасности.
    pub unsafe fn swap(&mut self, other: &mut Self)
    where
        T: Copy,
    {
        // SAFETY: контракт функции — валидные непересекающиеся адреса.
        unsafe {
            let tmp = self.value();
            self.set_value(other.value());
            other.set_value(tmp);
        }
    }

    /// Меньше ли значение другого прокси (`operator<` Reference в эталоне).
    ///
    /// Вход: `other`.
    /// Выход: сравнение прочитанных значений.
    /// Зависимости: [`UnalignedReference::value`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Оба адреса обязаны быть валидны на size_of::<T>() байтов; требование безопасности.
    pub unsafe fn value_lt(&self, other: &Self) -> bool
    where
        T: Copy + PartialOrd,
    {
        // SAFETY: контракт функции — валидные адреса обоих прокси.
        unsafe {
            self.value() < other.value()
        }
    }

    /// Равны ли значения прокси (`operator==` Reference в эталоне).
    ///
    /// Вход: `other`.
    /// Выход: сравнение прочитанных значений.
    /// Зависимости: [`UnalignedReference::value`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Оба адреса обязаны быть валидны на size_of::<T>() байтов; требование безопасности.
    pub unsafe fn value_eq(&self, other: &Self) -> bool
    where
        T: Copy + PartialEq,
    {
        // SAFETY: контракт функции — валидные адреса обоих прокси.
        unsafe {
            self.value() == other.value()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::unaligned_slot::UnalignedSlot;

    /// Проверяет невыровненный доступ через Reference по смещению 1.
    #[test]
    fn unaligned_reference_access() {
        let mut buf = [0u8; 16];
        let slot = UnalignedSlot::<u32>::from_address((std::ptr::addr_of_mut!(buf) as *mut u8).wrapping_add(1) as usize);
        // SAFETY: доступ к 4 байтам внутри буфера со сдвигом 1 и соседним слотам.
        unsafe {
            let mut r = slot.deref_ref();
            r.set_value(0x1122_3344);
            assert_eq!(r.value(), 0x1122_3344);
            let next = slot.index(1);
            assert_eq!(next.address(), slot.address() + 4);
            let mut other = slot.index(1);
            other.set_value(0x5566_7788);
            assert!(r.value_lt(&other));
            assert!(r.value_eq(&slot.deref_ref()));
            let mut third = slot.index(1);
            r.swap(&mut third);
            assert_eq!(r.value(), 0x5566_7788);
        }
        assert_eq!(&buf[1..5], &0x5566_7788u32.to_le_bytes());
    }

    /// Проверяет арифметику итератора UnalignedSlot со знаковой разностью.
    #[test]
    fn unaligned_slot_arithmetic() {
        let mut slot = UnalignedSlot::<u32>::from_address(0x1001);
        let old = slot.postfix_inc();
        assert_eq!(old.address(), 0x1001);
        assert_eq!(slot.address(), 0x1005);
        let moved = slot + 2u32;
        assert_eq!(moved.address(), 0x100d);
        assert_eq!(moved - slot, 2i32);
        assert_eq!(slot - moved, -2i32);
        assert!(slot < moved);
        slot.prefix_dec();
        assert_eq!(slot.address(), 0x1001);
        let from_ptr = UnalignedSlot::<u16>::from_ptr(std::ptr::null::<u16>());
        assert_eq!(from_ptr.address(), 0);
    }
}
