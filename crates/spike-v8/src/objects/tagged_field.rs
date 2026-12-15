//! Порт `v8/src/base/../objects/tagged-field.h` (TaggedField часть) и
//! `tagged-field-inl.h` эталона R0 для конфигурации без сжатия указателей.
//!
//! Соответствие имён: `TaggedField<T, kFieldOffset>` → [`TaggedField`],
//! `TaggedT` → [`TaggedT`], `WriteBarrierMode` → [`WriteBarrierMode`],
//! `tagged_to_full`/`full_to_tagged` — тождества без сжатия указателей.
//! Сырые map-word доступы оригинала (инстанциация TaggedField<MapWord>)
//! выражены методами на сыром слове [`TaggedT`]; класс MapWord —
//! отдельный следующий слой. WriteBarrierMode и хук барьера принадлежат
//! этому заголовку как интерфейс-шёв: реализация барьера кучи придёт со
//! слоем heap, [`NoWriteBarrier`] соответствует отключённым барьерам, а
//! [`RecordingBarrier`] — записывающая реализация для проверок.

use super::tagged::{Address, HeapObject, InternalizedString, Number, Object, Smi, String, Tagged, TaggedIndex};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Тип тегированного слова без сжатия (TaggedT в эталоне).
pub type TaggedT = Address;

/// Режим write barrier (`enum WriteBarrierMode` в objects.h эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WriteBarrierMode {
    /// Пропустить барьер (статическое снятие).
    SkipWriteBarrier,
    /// Пропустить барьер (снятие скоупа времени выполнения).
    SkipWriteBarrierScope,
    /// Пропустить барьер во время GC-паузы.
    SkipWriteBarrierForGc,
    /// Небезопасный пропуск в CSA/TurboFan.
    UnsafeSkipWriteBarrier,
    /// Специальный барьер ключа эфемерона.
    UpdateEphemeronKeyWriteBarrier,
    /// Обычный барьер записи.
    UpdateWriteBarrier,
}

/// Хук write barrier, вызываемый при записи в TaggedMember
/// (WriteBarrier::ForValue / ForProtectedPointer в эталоне; реализация
/// кучи придёт со слоем heap).
pub trait WriteBarrierHook {
    /// Сообщает о записи значения в слот.
    fn for_value(&mut self, host: Address, slot: Address, value: Address, mode: WriteBarrierMode);
}

/// Реализация хука для отключённых барьеров (V8_DISABLE_WRITE_BARRIERS):
/// запись уже выполнена вызывающим, действие барьера отсутствует.
///
/// Вход: нет.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: нет.
pub struct NoWriteBarrier;

impl WriteBarrierHook for NoWriteBarrier {
    /// Намеренно без действия: семантика отключённых барьеров эталона.
    fn for_value(&mut self, _host: Address, _slot: Address, _value: Address, _mode: WriteBarrierMode) {}
}

/// Записывающая реализация хука для проверок и отладки.
///
/// Вход: нет.
/// Выход: нет.
/// Зависимости: нет. Побочные эффекты: счётчики вызовов.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RecordingBarrier {
    /// Число вызовов барьера.
    pub calls: usize,
    /// Режим последнего вызова.
    pub last_mode: Option<WriteBarrierMode>,
    /// Значение последнего вызова.
    pub last_value: Address,
}

impl WriteBarrierHook for RecordingBarrier {
    /// Записывает вызов в счётчики.
    fn for_value(&mut self, _host: Address, _slot: Address, value: Address, mode: WriteBarrierMode) {
        self.calls += 1;
        self.last_mode = Some(mode);
        self.last_value = value;
    }
}

/// Тип поля с признаками оригинала (kIsSmi / kIsHeapObject в эталоне).
pub trait FieldTypeKind {
    /// Поле содержит Smi.
    const IS_SMI: bool;
    /// Поле содержит HeapObject (без MapWord, класс которого отдельным слоем).
    const IS_HEAP_OBJECT: bool;
}

impl FieldTypeKind for Object {
    /// Object неизвестен до проверки тега.
    const IS_SMI: bool = false;
    /// Object сам не является подтипом HeapObject.
    const IS_HEAP_OBJECT: bool = false;
}

impl FieldTypeKind for HeapObject {
    /// HeapObject не Smi.
    const IS_SMI: bool = false;
    /// HeapObject по определению heap object.
    const IS_HEAP_OBJECT: bool = true;
}

impl FieldTypeKind for Smi {
    /// Smi по определению Smi-поле.
    const IS_SMI: bool = true;
    /// Smi не heap object.
    const IS_HEAP_OBJECT: bool = false;
}

impl FieldTypeKind for String {
    /// String — подтип HeapObject, не Smi.
    const IS_SMI: bool = false;
    /// String по наследству heap object.
    const IS_HEAP_OBJECT: bool = true;
}

impl FieldTypeKind for Number {
    /// Number — объединение Smi и HeapNumber, не чистый Smi.
    const IS_SMI: bool = false;
    /// Number не является чистым heap object полем.
    const IS_HEAP_OBJECT: bool = false;
}

impl FieldTypeKind for InternalizedString {
    /// InternalizedString — подтип String, не Smi.
    const IS_SMI: bool = false;
    /// InternalizedString по наследству heap object.
    const IS_HEAP_OBJECT: bool = true;
}

impl FieldTypeKind for TaggedIndex {
    /// TaggedIndex выглядит как Smi, но полем Smi не является.
    const IS_SMI: bool = false;
    /// TaggedIndex не heap object.
    const IS_HEAP_OBJECT: bool = false;
}

/// Тегированное поле типа T на смещении OFFSET внутри HeapObject
/// (TaggedField<T, kFieldOffset> в эталоне; без сжатия указателей).
pub struct TaggedField<T, const OFFSET: isize = 0> {
    _marker: PhantomData<fn() -> T>,
}

impl<T, const OFFSET: isize> TaggedField<T, OFFSET>
where
    T: FieldTypeKind,
{
    /// Поле содержит Smi (kIsSmi в эталоне).
    pub const IS_SMI: bool = T::IS_SMI;
    /// Поле содержит HeapObject (kIsHeapObject в эталоне, без MapWord).
    pub const IS_HEAP_OBJECT: bool = T::IS_HEAP_OBJECT;

    /// Создаёт описатель поля.
    ///
    /// Вход: нет.
    /// Выход: описатель поля на смещении OFFSET.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn new() -> Self {
        TaggedField { _marker: PhantomData }
    }

    /// Полный адрес из тегированного слова (тождество без сжатия).
    ///
    /// Вход: `tagged_value`.
    /// Выход: то же значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn tagged_to_full(tagged_value: TaggedT) -> Address {
        tagged_value
    }

    /// Тегированное слово из полного адреса (тождество без сжатия).
    ///
    /// Вход: `value`.
    /// Выход: то же значение.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn full_to_tagged(value: Address) -> TaggedT {
        value
    }

    /// Адрес поля внутри хоста (`address(host, offset)` в эталоне).
    ///
    /// Вход: `host`; `offset` — дополнительное смещение от OFFSET.
    /// Выход: адрес слота поля.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn address(&self, host: Tagged<HeapObject>, offset: isize) -> Address {
        host.address().wrapping_add((OFFSET + offset) as usize)
    }

    /// Указатель на слот поля (location в эталоне).
    ///
    /// Вход: `host`; `offset`.
    /// Выход: адресованный указатель на TaggedT слот.
    /// Зависимости: [`TaggedField::address`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем на OFFSET+offset; требование безопасности.
    pub unsafe fn location(&self, host: Tagged<HeapObject>, offset: isize) -> *mut TaggedT {
        self.address(host, offset) as *mut TaggedT
    }

    /// Атомарное представление слота (AsAtomicTagged в эталоне).
    ///
    /// Вход: `ptr` — указатель на слот из [`TaggedField::location`].
    /// Выход: ссылка на AtomicUsize по тому же адресу.
    /// Зависимости: нет. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Указатель обязан быть валиден, выровнен и жив на время ссылки; требование безопасности.
    pub unsafe fn atomic_at<'a>(ptr: *const TaggedT) -> &'a AtomicUsize {
        // SAFETY: контракт функции — валидный выровненный слот.
        unsafe {
            &*(ptr as *const AtomicUsize)
        }
    }

    /// Обычная загрузка поля (load в эталоне, без атомарности).
    ///
    /// Вход: `host`; `offset`.
    /// Выход: значение поля.
    /// Зависимости: [`TaggedField::tagged_to_full`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn load(&self, host: Tagged<HeapObject>, offset: isize) -> Tagged<T> {
        debug_assert_ne!(OFFSET + offset, 0, "поле не должно быть map-словом");
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            let value = std::ptr::read(self.location(host, offset));
            Tagged::from_raw(Self::tagged_to_full(value))
        }
    }

    /// Обычная запись поля (store в эталоне, неатомарная ветка снимка).
    ///
    /// Вход: `host`; `offset`; `value`.
    /// Выход: нет.
    /// Зависимости: [`TaggedField::full_to_tagged`]. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn store(&self, host: Tagged<HeapObject>, offset: isize, value: Tagged<T>) {
        debug_assert_ne!(OFFSET + offset, 0, "поле не должно быть map-словом");
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            std::ptr::write(self.location(host, offset), Self::full_to_tagged(value.ptr()));
        }
    }

    /// Расслабленная загрузка поля.
    ///
    /// Вход: `host`; `offset`.
    /// Выход: значение поля.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn relaxed_load(&self, host: Tagged<HeapObject>, offset: isize) -> Tagged<T> {
        debug_assert_ne!(OFFSET + offset, 0, "поле не должно быть map-словом");
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            let value = Self::atomic_at(self.location(host, offset)).load(Ordering::Relaxed);
            Tagged::from_raw(Self::tagged_to_full(value))
        }
    }

    /// Загрузка acquire без распаковки (тождество без сжатия).
    ///
    /// Вход: `host`; `offset`.
    /// Выход: значение поля.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn acquire_load_no_unpack(&self, host: Tagged<HeapObject>, offset: isize) -> Tagged<T> {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            let value = Self::atomic_at(self.location(host, offset)).load(Ordering::Acquire);
            Tagged::from_raw(value)
        }
    }

    /// Загрузка acquire.
    ///
    /// Вход: `host`; `offset`.
    /// Выход: значение поля.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn acquire_load(&self, host: Tagged<HeapObject>, offset: isize) -> Tagged<T> {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            let value = Self::atomic_at(self.location(host, offset)).load(Ordering::Acquire);
            Tagged::from_raw(Self::tagged_to_full(value))
        }
    }

    /// Загрузка seq_cst.
    ///
    /// Вход: `host`; `offset`.
    /// Выход: значение поля.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn seq_cst_load(&self, host: Tagged<HeapObject>, offset: isize) -> Tagged<T> {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            let value = Self::atomic_at(self.location(host, offset)).load(Ordering::SeqCst);
            Tagged::from_raw(Self::tagged_to_full(value))
        }
    }

    /// Расслабленная запись поля.
    ///
    /// Вход: `host`; `offset`; `value`.
    /// Выход: нет.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn relaxed_store(&self, host: Tagged<HeapObject>, offset: isize, value: Tagged<T>) {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            Self::atomic_at(self.location(host, offset))
                .store(Self::full_to_tagged(value.ptr()), Ordering::Relaxed);
        }
    }

    /// Запись release.
    ///
    /// Вход: `host`; `offset`; `value`.
    /// Выход: нет.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn release_store(&self, host: Tagged<HeapObject>, offset: isize, value: Tagged<T>) {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            Self::atomic_at(self.location(host, offset))
                .store(Self::full_to_tagged(value.ptr()), Ordering::Release);
        }
    }

    /// Запись seq_cst.
    ///
    /// Вход: `host`; `offset`; `value`.
    /// Выход: нет.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn seq_cst_store(&self, host: Tagged<HeapObject>, offset: isize, value: Tagged<T>) {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            Self::atomic_at(self.location(host, offset))
                .store(Self::full_to_tagged(value.ptr()), Ordering::SeqCst);
        }
    }

    /// Атомарный обмен seq_cst; возвращает прежнее значение поля.
    ///
    /// Вход: `host`; `offset`; `value`.
    /// Выход: прежнее значение поля.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn seq_cst_swap(
        &self,
        host: Tagged<HeapObject>,
        offset: isize,
        value: Tagged<T>,
    ) -> Tagged<T> {
        debug_assert_ne!(OFFSET + offset, 0, "поле не должно быть map-словом");
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            let old = Self::atomic_at(self.location(host, offset))
                .swap(Self::full_to_tagged(value.ptr()), Ordering::SeqCst);
            Tagged::from_raw(Self::tagged_to_full(old))
        }
    }

    /// Расслабленное сравнение с обменом; возвращает СЫРОЕ прежнее слово,
    /// как тип возврата TaggedT в эталоне для этой ветки.
    ///
    /// Вход: `host`; `old`; `value` (без дополнительного offset, как в эталоне).
    /// Выход: прежнее сырое слово слота.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: возможная запись.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn relaxed_compare_and_swap(
        &self,
        host: Tagged<HeapObject>,
        old: Tagged<T>,
        value: Tagged<T>,
    ) -> TaggedT {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            crate::base::atomicops::relaxed_compare_and_swap(
                self.location(host, 0) as *mut isize,
                Self::full_to_tagged(old.ptr()) as isize,
                Self::full_to_tagged(value.ptr()) as isize,
            ) as TaggedT
        }
    }

    /// Release-сравнение с обменом; возвращает сырое прежнее слово (TaggedT).
    ///
    /// Вход: `host`; `old`; `value`.
    /// Выход: прежнее сырое слово слота.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: возможная запись.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn release_compare_and_swap(
        &self,
        host: Tagged<HeapObject>,
        old: Tagged<T>,
        value: Tagged<T>,
    ) -> TaggedT {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            crate::base::atomicops::release_compare_and_swap(
                self.location(host, 0) as *mut isize,
                Self::full_to_tagged(old.ptr()) as isize,
                Self::full_to_tagged(value.ptr()) as isize,
            ) as TaggedT
        }
    }

    /// SeqCst-сравнение с обменом; возвращает прежнее значение поля.
    ///
    /// Вход: `host`; `offset`; `old`; `value`.
    /// Выход: прежнее значение поля.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: возможная запись.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn seq_cst_compare_and_swap(
        &self,
        host: Tagged<HeapObject>,
        offset: isize,
        old: Tagged<T>,
        value: Tagged<T>,
    ) -> Tagged<T> {
        debug_assert_ne!(OFFSET + offset, 0, "поле не должно быть map-словом");
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            let prev = crate::base::atomicops::seq_cst_compare_and_swap(
                self.location(host, offset) as *mut isize,
                Self::full_to_tagged(old.ptr()) as isize,
                Self::full_to_tagged(value.ptr()) as isize,
            ) as TaggedT;
            Tagged::from_raw(Self::tagged_to_full(prev))
        }
    }

    /// Расслабленная загрузка сырого map-слова (offset 0).
    ///
    /// Вход: `host`.
    /// Выход: сырое слово слота OFFSET.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: нет.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn relaxed_load_map_word(&self, host: Tagged<HeapObject>) -> TaggedT {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            Self::atomic_at(self.location(host, 0)).load(Ordering::Relaxed)
        }
    }

    /// Расслабленная запись сырого map-слова.
    ///
    /// Вход: `host`; `value` — сырое слово.
    /// Выход: нет.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn relaxed_store_map_word(&self, host: Tagged<HeapObject>, value: TaggedT) {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            Self::atomic_at(self.location(host, 0)).store(value, Ordering::Relaxed);
        }
    }

    /// Release-запись сырого map-слова.
    ///
    /// Вход: `host`; `value` — сырое слово.
    /// Выход: нет.
    /// Зависимости: [`TaggedField::atomic_at`]. Побочные эффекты: записывает слот.
    ///
    /// # Safety
    /// Хост обязан быть валидным объектом с полем; требование безопасности.
    pub unsafe fn release_store_map_word(&self, host: Tagged<HeapObject>, value: TaggedT) {
        // SAFETY: контракт функции — валидный слот хоста.
        unsafe {
            Self::atomic_at(self.location(host, 0)).store(value, Ordering::Release);
        }
    }
}

impl<T, const OFFSET: isize> Default for TaggedField<T, OFFSET>
where
    T: FieldTypeKind,
{
    /// Описатель поля по умолчанию (как статический класс в эталоне).
    fn default() -> Self {
        TaggedField::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::smi::{from_int, to_int};
    use super::super::tagged::{HeapObject, Object, Smi, Tagged};
    use super::super::tagged_field::TaggedField;

    /// Выровненный буфер-слово как поддельный объект кучи для полей.
    #[repr(align(8))]
    struct Words([usize; 4]);

    /// Проверяет адрес поля, plain и ordered load/store.
    #[test]
    fn field_load_store_orders() {
        let words = Words([0; 4]);
        let host = Tagged::<HeapObject>::from_heap_address(words_addr(&words));
        let field = TaggedField::<Object, 8>::new();
        assert_eq!(field.address(host, 8), host.address() + 16);
        let v1 = Tagged::<Object>::from_raw(from_int(11).ptr());
        // SAFETY: поля внутри валидного выровненного буфера.
        unsafe {
            field.store(host, 0, v1);
            assert_eq!(field.load(host, 0), v1);
            field.relaxed_store(host, 0, Tagged::<Object>::from_raw(from_int(22).ptr()));
            assert_eq!(to_int(field.relaxed_load(host, 0)), 22);
            assert_eq!(to_int(field.acquire_load(host, 0)), 22);
            assert_eq!(to_int(field.acquire_load_no_unpack(host, 0)), 22);
            field.release_store(host, 0, Tagged::<Object>::from_raw(from_int(33).ptr()));
            assert_eq!(to_int(field.seq_cst_load(host, 0)), 33);
            field.seq_cst_store(host, 0, Tagged::<Object>::from_raw(from_int(44).ptr()));
            assert_eq!(words.0[1], from_int(44).ptr());
        }
    }

    /// Адрес буфера для host в тестах.
    fn words_addr(words: &Words) -> usize {
        std::ptr::addr_of!(words.0) as usize
    }

    /// Проверяет swap, CAS, map-word сырое слово и Smi-поле.
    #[test]
    fn field_swap_cas_and_smi() {
        let words = Words([0; 4]);
        let host = Tagged::<HeapObject>::from_heap_address(std::ptr::addr_of!(words.0) as usize);
        let field = TaggedField::<Object, 8>::new();
        let map_field = TaggedField::<Object, 0>::new();
        let smi_field = TaggedField::<Smi, 16>::new();
        // SAFETY: поля внутри валидного выровненного буфера.
        unsafe {
            field.store(host, 0, Tagged::<Object>::from_raw(from_int(5).ptr()));
            let old = field.seq_cst_swap(host, 0, Tagged::<Object>::from_raw(from_int(6).ptr()));
            assert_eq!(to_int(old), 5);
            assert_eq!(to_int(field.load(host, 0)), 6);
            let raw_old = field.relaxed_compare_and_swap(
                host,
                Tagged::<Object>::from_raw(from_int(6).ptr()),
                Tagged::<Object>::from_raw(from_int(7).ptr()),
            );
            assert_eq!(raw_old, from_int(6).ptr());
            let prev = field.seq_cst_compare_and_swap(
                host,
                0,
                Tagged::<Object>::from_raw(from_int(7).ptr()),
                Tagged::<Object>::from_raw(from_int(8).ptr()),
            );
            assert_eq!(to_int(prev), 7);
            let released = field.release_compare_and_swap(
                host,
                Tagged::<Object>::from_raw(from_int(99).ptr()),
                Tagged::<Object>::from_raw(from_int(100).ptr()),
            );
            assert_eq!(released, from_int(8).ptr());
            assert_eq!(to_int(field.load(host, 0)), 8);
            smi_field.store(host, 0, from_int(-3));
            assert_eq!(smi_field.load(host, 0).value(), -3);
            map_field.relaxed_store_map_word(host, 0x1234usize);
            assert_eq!(map_field.relaxed_load_map_word(host), 0x1234usize);
            map_field.release_store_map_word(host, 0x5678usize);
            assert_eq!(map_field.relaxed_load_map_word(host), 0x5678usize);
        }
    }
}
