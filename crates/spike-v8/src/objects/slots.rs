//! Порт частей `v8/src/objects/slots.h` и `slots-inl.h` эталона R0 для
//! конфигурации без сжатия указателей и без песочницы: SlotBase,
//! FullObjectSlot, FullHeapObjectSlot и tagged-memory функции.
//!
//! Соответствие имён: `SlotBase<Data>` → [`SlotBase`], `FullObjectSlot` →
//! [`FullObjectSlot`] (алиас [`ObjectSlot`]), `FullHeapObjectSlot` →
//! [`FullHeapObjectSlot`] (алиас [`HeapObjectSlot`]), `operator*` слота →
//! `deref_value`, cage_base-варианты оригинала тождественны без сжатия и
//! выражены обычными формами. Слоты внешних/косвенных указателей требуют
//! песочницы и таблиц хэндлов — отдельные слои; здесь их нет.
//! `HeapObjectReference` оригинала выражен сильным [`Tagged<HeapObject>`].

use super::tagged::{Address, Map, Object, Tagged, K_NULL_ADDRESS};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};

/// База слота с данными Data (SlotBase в эталоне).
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotBase<Data> {
    ptr_: Address,
    _data: PhantomData<Data>,
}

impl<Data> Clone for SlotBase<Data> {
    /// Клонирует адрес слота без требований к Data.
    fn clone(&self) -> Self {
        *self
    }
}

impl<Data> Copy for SlotBase<Data> {}

impl<Data> SlotBase<Data> {
    /// Размер данных слота в байтах (kSlotDataSize в эталоне).
    pub const SLOT_DATA_SIZE: usize = std::mem::size_of::<Data>();

    /// Создаёт слот по адресу с debug_assert выравнивания как в эталоне.
    ///
    /// Вход: `ptr_` — адрес слота.
    /// Выход: слот.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_address(ptr_: Address) -> Self {
        debug_assert!(ptr_.is_multiple_of(std::mem::align_of::<Data>()));
        SlotBase { ptr_, _data: PhantomData }
    }

    /// Адрес слота (`address()` в эталоне).
    pub const fn address(&self) -> Address {
        self.ptr_
    }

    /// Указатель на данные слота (`location()` в эталоне).
    pub const fn location(&self) -> *mut Data {
        self.ptr_ as *mut Data
    }

    /// Указатель в void виде (`ToVoidPtr()` в эталоне).
    pub const fn to_void_ptr(&self) -> *mut std::ffi::c_void {
        self.location() as *mut std::ffi::c_void
    }

    /// Префиксный инкремент на один слот.
    pub const fn prefix_inc(&mut self) -> &mut Self {
        self.ptr_ = self.ptr_.wrapping_add(Self::SLOT_DATA_SIZE);
        self
    }

    /// Постфиксный инкремент на один слот.
    pub const fn postfix_inc(&mut self) -> Self {
        let old = *self;
        self.prefix_inc();
        old
    }

    /// Префиксный декремент на один слот.
    pub const fn prefix_dec(&mut self) -> &mut Self {
        self.ptr_ = self.ptr_.wrapping_sub(Self::SLOT_DATA_SIZE);
        self
    }

    /// Постфиксный декремент на один слот.
    pub const fn postfix_dec(&mut self) -> Self {
        let old = *self;
        self.prefix_dec();
        old
    }
}

impl<Data> Default for SlotBase<Data> {
    /// Нулевой адрес как пустой слот эталона.
    fn default() -> Self {
        SlotBase { ptr_: K_NULL_ADDRESS, _data: PhantomData }
    }
}

impl<Data> std::ops::Add<u32> for SlotBase<Data> {
    type Output = Self;
    /// Сдвигает слот вперёд на i элементов.
    fn add(self, i: u32) -> Self {
        SlotBase { ptr_: self.ptr_.wrapping_add((i as usize).wrapping_mul(Self::SLOT_DATA_SIZE)), _data: PhantomData }
    }
}

impl<Data> std::ops::Sub<u32> for SlotBase<Data> {
    type Output = Self;
    /// Сдвигает слот назад на i элементов.
    fn sub(self, i: u32) -> Self {
        SlotBase { ptr_: self.ptr_.wrapping_sub((i as usize).wrapping_mul(Self::SLOT_DATA_SIZE)), _data: PhantomData }
    }
}

impl<Data> std::ops::AddAssign<u32> for SlotBase<Data> {
    /// Сдвигает слот вперёд на месте.
    fn add_assign(&mut self, i: u32) {
        self.ptr_ = self.ptr_.wrapping_add((i as usize).wrapping_mul(Self::SLOT_DATA_SIZE));
    }
}

impl<Data> std::ops::SubAssign<u32> for SlotBase<Data> {
    /// Сдвигает слот назад на месте.
    fn sub_assign(&mut self, i: u32) {
        self.ptr_ = self.ptr_.wrapping_sub((i as usize).wrapping_mul(Self::SLOT_DATA_SIZE));
    }
}

impl<Data> std::ops::Sub for SlotBase<Data> {
    type Output = usize;
    /// Расстояние в слотах между указателями (operator- по SlotBase в эталоне).
    fn sub(self, other: Self) -> usize {
        debug_assert!(self.ptr_ >= other.ptr_);
        (self.ptr_ - other.ptr_) / Self::SLOT_DATA_SIZE
    }
}

/// Макрос общих операций конкретного слота с размером слова 8 байтов.
#[macro_export]
macro_rules! impl_slot_ops {
    ($name:ident) => {
        impl $name {
            /// Создаёт слот по адресу с debug_assert выравнивания на 8.
            pub const fn from_address(ptr_: Address) -> Self {
                debug_assert!(ptr_.is_multiple_of(8));
                $name { ptr_ }
            }

            /// Сырое создание без проверок для арифметики, как Subclass(ptr).
            const fn with_raw(ptr_: Address) -> Self {
                $name { ptr_ }
            }

            /// Адрес слота.
            pub const fn address(&self) -> Address {
                self.ptr_
            }

            /// Указатель на данные слота.
            pub const fn location(&self) -> *mut Address {
                self.ptr_ as *mut Address
            }

            /// Указатель в void виде.
            pub const fn to_void_ptr(&self) -> *mut std::ffi::c_void {
                self.location() as *mut std::ffi::c_void
            }

            /// Префиксный инкремент на один слот.
            pub const fn prefix_inc(&mut self) -> &mut Self {
                self.ptr_ = self.ptr_.wrapping_add(8);
                self
            }

            /// Постфиксный инкремент на один слот.
            pub const fn postfix_inc(&mut self) -> Self {
                let old = *self;
                self.prefix_inc();
                old
            }

            /// Префиксный декремент на один слот.
            pub const fn prefix_dec(&mut self) -> &mut Self {
                self.ptr_ = self.ptr_.wrapping_sub(8);
                self
            }

            /// Постфиксный декремент на один слот.
            pub const fn postfix_dec(&mut self) -> Self {
                let old = *self;
                self.prefix_dec();
                old
            }
        }

        impl Default for $name {
            /// Нулевой адрес как пустой слот эталона.
            fn default() -> Self {
                $name { ptr_: K_NULL_ADDRESS }
            }
        }

        impl std::ops::Add<u32> for $name {
            type Output = Self;
            /// Сдвигает слот вперёд на i элементов.
            fn add(self, i: u32) -> Self {
                $name::with_raw(self.ptr_.wrapping_add((i as usize).wrapping_mul(8)))
            }
        }

        impl std::ops::Sub<u32> for $name {
            type Output = Self;
            /// Сдвигает слот назад на i элементов.
            fn sub(self, i: u32) -> Self {
                $name::with_raw(self.ptr_.wrapping_sub((i as usize).wrapping_mul(8)))
            }
        }

        impl std::ops::AddAssign<u32> for $name {
            /// Сдвигает слот вперёд на месте.
            fn add_assign(&mut self, i: u32) {
                self.ptr_ = self.ptr_.wrapping_add((i as usize).wrapping_mul(8));
            }
        }

        impl std::ops::SubAssign<u32> for $name {
            /// Сдвигает слот назад на месте.
            fn sub_assign(&mut self, i: u32) {
                self.ptr_ = self.ptr_.wrapping_sub((i as usize).wrapping_mul(8));
            }
        }

        impl std::ops::Sub for $name {
            type Output = usize;
            /// Расстояние в слотах между указателями.
            fn sub(self, other: Self) -> usize {
                debug_assert!(self.ptr_ >= other.ptr_);
                (self.ptr_ - other.ptr_) / 8
            }
        }
    };
}

/// Слот полного тегированного указателя (FullObjectSlot в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FullObjectSlot {
    ptr_: Address,
}

impl_slot_ops!(FullObjectSlot);

/// Алиас объектного слота без сжатия (ObjectSlot в эталоне).
pub type ObjectSlot = FullObjectSlot;
/// Алиас heap-объектного слота без сжатия (HeapObjectSlot в эталоне).
pub type HeapObjectSlot = FullHeapObjectSlot;

impl FullObjectSlot {
    /// Создаёт слот из константного указателя на слово (конструктор Address* оригинала).
    ///
    /// Вход: `ptr`.
    /// Выход: слот с адресом указателя.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn from_const_ptr(ptr: *const Address) -> Self {
        FullObjectSlot { ptr_: ptr as Address }
    }

    /// Создаёт слот из базового слота другого типа (шаблонный конструктор оригинала).
    ///
    /// Вход: `slot` — любой SlotBase с тем же размером данных.
    /// Выход: слот с адресом источника.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_slot_base<Data>(slot: SlotBase<Data>) -> Self {
        FullObjectSlot { ptr_: slot.address() }
    }

    /// Атомарное представление по адресу слота.
    ///
    /// Вход: нет.
    /// Выход: ссылка на AtomicUsize слота.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден и выровнен на время ссылки; требование безопасности.
    pub unsafe fn atomic_at(&self) -> &AtomicUsize {
        // SAFETY: контракт вызывающего — валидный выровненный слот.
        unsafe {
            &*(self.location() as *const AtomicUsize)
        }
    }

    /// Значение слота (`operator*()` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: Tagged<Object> из слова слота.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn deref_value(&self) -> Tagged<Object> {
        self.load()
    }

    /// Обычная загрузка слота.
    ///
    /// Вход: нет.
    /// Выход: значение слота.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn load(&self) -> Tagged<Object> {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            Tagged::from_raw(std::ptr::read(self.location()))
        }
    }

    /// Обычная запись слота.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает слово.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn store(&self, value: Tagged<Object>) {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            std::ptr::write(self.location(), value.ptr());
        }
    }

    /// Записывает карту в слот (store_map без упаковки).
    ///
    /// Вход: `map`.
    /// Выход: нет.
    /// Зависимости: [`FullObjectSlot::store`]. Побочные эффекты: записывает слово.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn store_map(&self, map: Tagged<Map>) {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            self.store(Tagged::from_raw(map.ptr()));
        }
    }

    /// Читает карту из слота (load_map без распаковки).
    ///
    /// Вход: нет.
    /// Выход: указатель карты.
    /// Зависимости: [`FullObjectSlot::load`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn load_map(&self) -> Tagged<Map> {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            Tagged::from_raw(self.load().ptr())
        }
    }

    /// Содержит ли слот заданное сырое map-значение (contains_map_value).
    ///
    /// Вход: `raw_value`.
    /// Выход: true при совпадении загруженной карты.
    /// Зависимости: [`FullObjectSlot::load_map`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn contains_map_value(&self, raw_value: Address) -> bool {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            self.load_map().ptr() == raw_value
        }
    }

    /// Расслабленно содержит ли слот сырое значение (Relaxed_ContainsMapValue).
    ///
    /// Вход: `raw_value`.
    /// Выход: true при совпадении атомарного слова.
    /// Зависимости: [`FullObjectSlot::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn relaxed_contains_map_value(&self, raw_value: Address) -> bool {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            self.atomic_at().load(Ordering::Relaxed) == raw_value
        }
    }

    /// Загрузка acquire.
    ///
    /// Вход: нет.
    /// Выход: значение слота.
    /// Зависимости: [`FullObjectSlot::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn acquire_load(&self) -> Tagged<Object> {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            Tagged::from_raw(self.atomic_at().load(Ordering::Acquire))
        }
    }

    /// Расслабленная загрузка.
    ///
    /// Вход: нет.
    /// Выход: значение слота.
    /// Зависимости: [`FullObjectSlot::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn relaxed_load(&self) -> Tagged<Object> {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            Tagged::from_raw(self.atomic_at().load(Ordering::Relaxed))
        }
    }

    /// Расслабленная загрузка сырого слова.
    ///
    /// Вход: нет.
    /// Выход: сырое слово слота.
    /// Зависимости: [`FullObjectSlot::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn relaxed_load_raw(&self) -> Address {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            self.atomic_at().load(Ordering::Relaxed)
        }
    }

    /// Сырое слово в Tagged<Object> (тождество без сжатия, RawToTagged).
    ///
    /// Вход: `raw`.
    /// Выход: тегированное значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn raw_to_tagged(raw: Address) -> Tagged<Object> {
        Tagged::from_raw(raw)
    }

    /// Расслабленная запись.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: [`FullObjectSlot::atomic_at`]. Побочные эффекты: записывает слово.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn relaxed_store(&self, value: Tagged<Object>) {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            self.atomic_at().store(value.ptr(), Ordering::Relaxed);
        }
    }

    /// Запись release.
    ///
    /// Вход: `value`.
    /// Выход: нет.
    /// Зависимости: [`FullObjectSlot::atomic_at`]. Побочные эффекты: записывает слово.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn release_store(&self, value: Tagged<Object>) {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            self.atomic_at().store(value.ptr(), Ordering::Release);
        }
    }

    /// Расслабленное сравнение с обменом; возвращает прежнее значение.
    ///
    /// Вход: `old`; `target`.
    /// Выход: прежнее значение слота.
    /// Зависимости: [`FullObjectSlot::atomic_at`]. Побочные эффекты: возможная запись.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn relaxed_compare_and_swap(
        &self,
        old: Tagged<Object>,
        target: Tagged<Object>,
    ) -> Tagged<Object> {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            let prev = self
                .atomic_at()
                .compare_exchange(old.ptr(), target.ptr(), Ordering::Relaxed, Ordering::Relaxed)
                .unwrap_or_else(|actual| actual);
            Tagged::from_raw(prev)
        }
    }

    /// Release-сравнение с обменом; возвращает прежнее значение.
    ///
    /// Вход: `old`; `target`.
    /// Выход: прежнее значение слота.
    /// Зависимости: [`FullObjectSlot::atomic_at`]. Побочные эффекты: возможная запись.
    ///
    /// # Safety
    /// Слот обязан быть валиден; требование безопасности.
    pub unsafe fn release_compare_and_swap(
        &self,
        old: Tagged<Object>,
        target: Tagged<Object>,
    ) -> Tagged<Object> {
        // SAFETY: контракт функции — валидный слот.
        unsafe {
            let prev = self
                .atomic_at()
                .compare_exchange(old.ptr(), target.ptr(), Ordering::Release, Ordering::Relaxed)
                .unwrap_or_else(|actual| actual);
            Tagged::from_raw(prev)
        }
    }
}

/// Реэкспорт heap-объектного слота (предел строк файла slots.rs).
pub use super::slots_heap::FullHeapObjectSlot;

/// Реэкспорт tagged-memory функций (предел строк файла slots.rs).
pub use super::slots_mem::{copy_tagged, memset_pointer, memset_tagged, memset_tagged_from_slot, relaxed_memset_tagged};

#[cfg(test)]
mod tests {
    use super::super::smi::from_int;
    use super::super::slots::{FullObjectSlot, ObjectSlot, SlotBase};
    use super::super::tagged::{Address, Map, Object, Tagged};

    /// Выровненные слова под слоты.
    #[repr(align(8))]
    struct Words([usize; 6]);

    /// Проверяет арифметику SlotBase и сравнение указателей слотов.
    #[test]
    fn slot_base_arithmetic() {
        let mut slot = SlotBase::<Address>::from_address(0x1000);
        assert_eq!(slot.address(), 0x1000);
        let old = slot.postfix_inc();
        assert_eq!(old.address(), 0x1000);
        assert_eq!(slot.address(), 0x1008);
        slot.prefix_inc();
        assert_eq!(slot.address(), 0x1010);
        slot.prefix_dec();
        assert_eq!(slot.address(), 0x1008);
        let moved = slot + 2u32;
        assert_eq!(moved.address(), 0x1018);
        assert_eq!(moved - slot, 2usize);
        assert!(slot < moved);
        assert_eq!(slot.location() as Address, slot.address());
    }

    /// Проверяет FullObjectSlot: load/store всеми порядками, map и CAS.
    #[test]
    fn full_object_slot_ops() {
        let mut words = Words([0; 6]);
        let base = std::ptr::addr_of_mut!(words.0) as Address;
        let slot = FullObjectSlot::from_address(base);
        let alias: ObjectSlot = slot;
        assert_eq!(FullObjectSlot::from_const_ptr(std::ptr::addr_of!(words.0[0])), slot);
        assert_eq!(FullObjectSlot::from_slot_base(SlotBase::<Address>::from_address(base)), slot);
        // SAFETY: слот внутри валидного выровненного буфера.
        unsafe {
            slot.store(Tagged::<Object>::from_raw(from_int(4).ptr()));
            assert_eq!(slot.load().ptr(), from_int(4).ptr());
            assert_eq!(slot.deref_value().ptr(), from_int(4).ptr());
            slot.relaxed_store(Tagged::<Object>::from_raw(from_int(5).ptr()));
            assert_eq!(slot.relaxed_load().ptr(), from_int(5).ptr());
            assert_eq!(slot.relaxed_load_raw(), from_int(5).ptr());
            assert_eq!(slot.acquire_load().ptr(), from_int(5).ptr());
            slot.release_store(Tagged::<Object>::from_raw(from_int(6).ptr()));
            assert_eq!(slot.load().ptr(), from_int(6).ptr());
            let prev = slot.relaxed_compare_and_swap(
                Tagged::<Object>::from_raw(from_int(6).ptr()),
                Tagged::<Object>::from_raw(from_int(7).ptr()),
            );
            assert_eq!(prev.ptr(), from_int(6).ptr());
            let prev2 = slot.release_compare_and_swap(
                Tagged::<Object>::from_raw(from_int(8).ptr()),
                Tagged::<Object>::from_raw(from_int(9).ptr()),
            );
            assert_eq!(prev2.ptr(), from_int(7).ptr());
            let map = Tagged::<Map>::from_heap_address(0x2000);
            slot.store_map(map);
            assert_eq!(slot.load_map(), map);
            assert!(slot.contains_map_value(map.ptr()));
            assert!(slot.relaxed_contains_map_value(map.ptr()));
            assert_eq!(FullObjectSlot::raw_to_tagged(map.ptr()).ptr(), map.ptr());
            assert_eq!(alias.address(), base);
        }
    }

}
