//! Порт состояния `BackingStore` из `objects/backing-store.h`
//! эталона R0 для 64-битной цели без sandbox.
//!
//! BackingStore — нативный объект кучи вне V8 heap, владеющий
//! памятью буфера: buffer_start слово вызывающего слоя (nullptr
//! пустого в no-sandbox сборке EmptyBackingStoreBuffer), byte_length
//! атомарное слово relaxed, max_byte_length и byte_capacity plain,
//! id константный, flags EnumSet<Flag, uint16> атомарно:
//! shared/resizable/immutable/wasm/wasm64/holds-allocator/guard/
//! globally-registered/custom-deleter/empty-deleter биты 0..9.
//! PerIsolateAccountingLength оригинала: ноль для shared, wasm и
//! empty-deleter веток, иначе byte_length. Allocate/WrapAllocation
//! с page allocator и deleter-callback — слой кучи/аллокатора.


use super::js_array_buffer::{ImmutableFlag, ResizableFlag, SharedFlag};
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};

/// Бит IsShared в flags BackingStore (позиция enum Flag эталона).
pub const K_BS_FLAG_IS_SHARED: u16 = 0;
/// Бит IsResizableByJs в flags BackingStore.
pub const K_BS_FLAG_IS_RESIZABLE_BY_JS: u16 = 1;
/// Бит IsImmutable в flags BackingStore.
pub const K_BS_FLAG_IS_IMMUTABLE: u16 = 2;
/// Бит IsWasmMemory в flags BackingStore.
pub const K_BS_FLAG_IS_WASM_MEMORY: u16 = 3;
/// Бит IsWasmMemory64 в flags BackingStore.
pub const K_BS_FLAG_IS_WASM_MEMORY64: u16 = 4;
/// Бит HoldsSharedPtrToAllocator в flags BackingStore.
pub const K_BS_FLAG_HOLDS_SHARED_PTR_TO_ALLOCATOR: u16 = 5;
/// Бит HasGuardRegions в flags BackingStore.
pub const K_BS_FLAG_HAS_GUARD_REGIONS: u16 = 6;
/// Бит GloballyRegistered в flags BackingStore.
pub const K_BS_FLAG_GLOBALLY_REGISTERED: u16 = 7;
/// Бит CustomDeleter в flags BackingStore.
pub const K_BS_FLAG_CUSTOM_DELETER: u16 = 8;
/// Бит EmptyDeleter в flags BackingStore.
pub const K_BS_FLAG_EMPTY_DELETER: u16 = 9;

/// Wasm-флаг backing store (enum WasmMemoryFlag в эталоне).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmMemoryFlag {
    /// Не Wasm-память.
    NotWasm = 0,
    /// Wasm-память 32-битного адреса.
    WasmMemory32 = 1,
    /// Wasm-память 64-битного адреса.
    WasmMemory64 = 2,
}

/// Состояние BackingStore: слово buffer, атомарная длина, plain
/// максимумы/ёмкость/id и атомарный EnumSet флагов эталона.
pub struct BackingStoreState {
    buffer_start_word_: AtomicUsize,
    byte_length_: AtomicUsize,
    max_byte_length_: usize,
    byte_capacity_: usize,
    id_: u32,
    flags_: AtomicU16,
}

impl BackingStoreState {
    /// Создаёт состояние backing store из полей конструктора эталона:
    /// флаги shared/resizable/immutable/wasm/guard/custom/empty-deleter
    /// упаковываются в EnumSet биты по позициям enum Flag.
    ///
    /// Вход: `buffer_word`; `byte_length`; `max_byte_length`; `byte_capacity`;
    /// `shared`; `resizable`; `immutable`; `wasm_memory`; `guard_regions`;
    /// `custom_deleter`; `empty_deleter`; `id`.
    /// Выход: состояние. Зависимости: нет. Побочные эффекты: нет.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        buffer_word: usize,
        byte_length: usize,
        max_byte_length: usize,
        byte_capacity: usize,
        shared: SharedFlag,
        resizable: ResizableFlag,
        immutable: ImmutableFlag,
        wasm_memory: WasmMemoryFlag,
        guard_regions: bool,
        custom_deleter: bool,
        empty_deleter: bool,
        id: u32,
    ) -> Self {
        let mut flags: u16 = 0;
        if shared.value() {
            flags |= 1 << K_BS_FLAG_IS_SHARED;
        }
        if resizable.value() {
            flags |= 1 << K_BS_FLAG_IS_RESIZABLE_BY_JS;
        }
        if immutable.value() {
            flags |= 1 << K_BS_FLAG_IS_IMMUTABLE;
        }
        if wasm_memory != WasmMemoryFlag::NotWasm {
            flags |= 1 << K_BS_FLAG_IS_WASM_MEMORY;
        }
        if wasm_memory == WasmMemoryFlag::WasmMemory64 {
            flags |= 1 << K_BS_FLAG_IS_WASM_MEMORY64;
        }
        if guard_regions {
            flags |= 1 << K_BS_FLAG_HAS_GUARD_REGIONS;
        }
        if custom_deleter {
            flags |= 1 << K_BS_FLAG_CUSTOM_DELETER;
        }
        if empty_deleter {
            flags |= 1 << K_BS_FLAG_EMPTY_DELETER;
        }
        BackingStoreState {
            buffer_start_word_: AtomicUsize::new(buffer_word),
            byte_length_: AtomicUsize::new(byte_length),
            max_byte_length_: max_byte_length,
            byte_capacity_: byte_capacity,
            id_: id,
            flags_: AtomicU16::new(flags),
        }
    }

    /// Пустой backing store эталона: нулевые длины и указатель,
    /// заданный shared-флаг.
    ///
    /// Вход: `shared`. Выход: состояние. Зависимости: [`new`]. Побочные эффекты: нет.
    pub fn empty(shared: SharedFlag) -> Self {
        BackingStoreState::new(
            0,
            0,
            0,
            0,
            shared,
            ResizableFlag::NotResizable,
            ImmutableFlag::NotImmutable,
            WasmMemoryFlag::NotWasm,
            false,
            false,
            false,
            0,
        )
    }

    /// Задан ли флаг по позиции EnumSet relaxed-чтением.
    fn has_flag(&self, flag: u16) -> bool {
        self.flags_.load(Ordering::Relaxed) & (1 << flag) != 0
    }

    /// Устанавливает флаг атомарным fetch_or (CAS-цикл оригинала).
    fn set_flag(&self, flag: u16) {
        self.flags_.fetch_or(1 << flag, Ordering::Relaxed);
    }

    /// Снимает флаг атомарным fetch_and (CAS-цикл оригинала).
    fn clear_flag(&self, flag: u16) {
        self.flags_.fetch_and(!(1 << flag), Ordering::Relaxed);
    }

    /// Начало буфера вызывающего слоя; ноль — пустой в no-sandbox сборке.
    ///
    /// Вход: нет. Выход: слово buffer_start.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn buffer_start(&self) -> usize {
        self.buffer_start_word_.load(Ordering::Relaxed)
    }

    /// Длина в байтах relaxed-чтением атомарного поля.
    ///
    /// Вход: нет. Выход: byte_length.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn byte_length(&self) -> usize {
        self.byte_length_.load(Ordering::Relaxed)
    }

    /// Записывает byte_length relaxed-записью (поле resize-путей эталона).
    ///
    /// Вход: `value`. Выход: нет.
    /// Зависимости: нет. Побочные эффекты: записывает длину.
    pub fn set_byte_length(&self, value: usize) {
        self.byte_length_.store(value, Ordering::Relaxed);
    }

    /// Максимальная длина буфера plain-полем.
    ///
    /// Вход: нет. Выход: max_byte_length.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn max_byte_length(&self) -> usize {
        self.max_byte_length_
    }

    /// Ёмкость выделенной памяти plain-полем.
    ///
    /// Вход: нет. Выход: byte_capacity.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn byte_capacity(&self) -> usize {
        self.byte_capacity_
    }

    /// Уникальный id backing store (DevTools [[ArrayBufferData]] в эталоне).
    ///
    /// Вход: нет. Выход: id.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn id(&self) -> u32 {
        self.id_
    }

    /// Shared ли backing store по флагу.
    ///
    /// Вход: нет. Выход: SharedFlag.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn is_shared(&self) -> SharedFlag {
        if self.has_flag(K_BS_FLAG_IS_SHARED) {
            SharedFlag::Shared
        } else {
            SharedFlag::NotShared
        }
    }

    /// Resizable ли фактический backing store по флагу.
    ///
    /// Вход: нет. Выход: ResizableFlag.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn is_resizable_by_js(&self) -> ResizableFlag {
        if self.has_flag(K_BS_FLAG_IS_RESIZABLE_BY_JS) {
            ResizableFlag::Resizable
        } else {
            ResizableFlag::NotResizable
        }
    }

    /// Immutable ли backing store по флагу.
    ///
    /// Вход: нет. Выход: ImmutableFlag.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn is_immutable(&self) -> ImmutableFlag {
        if self.has_flag(K_BS_FLAG_IS_IMMUTABLE) {
            ImmutableFlag::Immutable
        } else {
            ImmutableFlag::NotImmutable
        }
    }

    /// Устанавливает/снимает immutable флаг (set_is_immutable эталона).
    ///
    /// Вход: `immutable`. Выход: нет.
    /// Зависимости: [`set_flag`], [`clear_flag`]. Побочные эффекты: записывает флаги.
    pub fn set_is_immutable(&self, immutable: bool) {
        if immutable {
            self.set_flag(K_BS_FLAG_IS_IMMUTABLE);
        } else {
            self.clear_flag(K_BS_FLAG_IS_IMMUTABLE);
        }
    }

    /// Wasm ли память по флагу.
    ///
    /// Вход: нет. Выход: признак wasm.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn is_wasm_memory(&self) -> bool {
        self.has_flag(K_BS_FLAG_IS_WASM_MEMORY)
    }

    /// Wasm64 ли память по флагу.
    ///
    /// Вход: нет. Выход: признак wasm64.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn is_wasm_memory64(&self) -> bool {
        self.has_flag(K_BS_FLAG_IS_WASM_MEMORY64)
    }

    /// WasmMemoryFlag по двум флагам (wasm_memory_flag эталона).
    ///
    /// Вход: нет. Выход: флаг wasm-памяти.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn wasm_memory_flag(&self) -> WasmMemoryFlag {
        if self.has_flag(K_BS_FLAG_IS_WASM_MEMORY64) {
            WasmMemoryFlag::WasmMemory64
        } else if self.has_flag(K_BS_FLAG_IS_WASM_MEMORY) {
            WasmMemoryFlag::WasmMemory32
        } else {
            WasmMemoryFlag::NotWasm
        }
    }

    /// Есть ли guard regions по флагу.
    ///
    /// Вход: нет. Выход: признак guard regions.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn has_guard_regions(&self) -> bool {
        self.has_flag(K_BS_FLAG_HAS_GUARD_REGIONS)
    }

    /// Custom deleter ли у backing store по флагу.
    ///
    /// Вход: нет. Выход: признак custom deleter.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn custom_deleter(&self) -> bool {
        self.has_flag(K_BS_FLAG_CUSTOM_DELETER)
    }

    /// Empty deleter ли у backing store по флагу.
    ///
    /// Вход: нет. Выход: признак empty deleter.
    /// Зависимости: [`has_flag`]. Побочные эффекты: нет.
    pub fn empty_deleter(&self) -> bool {
        self.has_flag(K_BS_FLAG_EMPTY_DELETER)
    }

    /// Пуст ли backing store: ёмкость равна нулю (IsEmpty эталона
    /// с DCHECK ёмкости не меньше длины как assert).
    ///
    /// Вход: нет. Выход: признак пустоты.
    /// Зависимости: нет. Побочные эффекты: паника при ёмкости меньше длины.
    pub fn is_empty(&self) -> bool {
        assert!(self.byte_capacity_ >= self.byte_length(), "IsEmpty: ёмкость меньше длины");
        self.byte_capacity_ == 0
    }

    /// Длина учёта на isolate (PerIsolateAccountingLength эталона):
    /// ноль для shared, wasm и empty-deleter веток, иначе byte_length.
    ///
    /// Вход: нет. Выход: длина учёта.
    /// Зависимости: [`has_flag`], [`byte_length`]. Побочные эффекты: нет.
    pub fn per_isolate_accounting_length(&self) -> usize {
        if self.has_flag(K_BS_FLAG_IS_SHARED) {
            return 0;
        }
        if self.is_wasm_memory() {
            return 0;
        }
        if self.has_flag(K_BS_FLAG_EMPTY_DELETER) {
            return 0;
        }
        self.byte_length()
    }
}

#[cfg(test)]
mod tests {
    use super::super::backing_store::*;
    use super::super::js_array_buffer::{ImmutableFlag, ResizableFlag, SharedFlag};

    /// Проверяет флаги, длины и accounting BackingStore.
    #[test]
    fn backing_store_flags_and_lengths() {
        assert_eq!(K_BS_FLAG_IS_SHARED, 0);
        assert_eq!(K_BS_FLAG_IS_RESIZABLE_BY_JS, 1);
        assert_eq!(K_BS_FLAG_IS_IMMUTABLE, 2);
        assert_eq!(K_BS_FLAG_IS_WASM_MEMORY, 3);
        assert_eq!(K_BS_FLAG_IS_WASM_MEMORY64, 4);
        assert_eq!(K_BS_FLAG_HAS_GUARD_REGIONS, 6);
        assert_eq!(K_BS_FLAG_CUSTOM_DELETER, 8);
        assert_eq!(K_BS_FLAG_EMPTY_DELETER, 9);
        let store = BackingStoreState::new(
            0x5000_0000,
            100,
            200,
            200,
            SharedFlag::NotShared,
            ResizableFlag::Resizable,
            ImmutableFlag::NotImmutable,
            WasmMemoryFlag::NotWasm,
            false,
            false,
            false,
            42,
        );
        assert_eq!(store.buffer_start(), 0x5000_0000);
        assert_eq!(store.byte_length(), 100);
        assert_eq!(store.max_byte_length(), 200);
        assert_eq!(store.byte_capacity(), 200);
        assert_eq!(store.id(), 42);
        assert_eq!(store.is_shared(), SharedFlag::NotShared);
        assert_eq!(store.is_resizable_by_js(), ResizableFlag::Resizable);
        assert_eq!(store.is_immutable(), ImmutableFlag::NotImmutable);
        assert!(!store.is_wasm_memory());
        assert!(!store.is_wasm_memory64());
        assert_eq!(store.wasm_memory_flag(), WasmMemoryFlag::NotWasm);
        assert!(!store.has_guard_regions());
        assert!(!store.is_empty());
        assert_eq!(store.per_isolate_accounting_length(), 100);
        store.set_is_immutable(true);
        assert_eq!(store.is_immutable(), ImmutableFlag::Immutable);
        store.set_is_immutable(false);
        assert_eq!(store.is_immutable(), ImmutableFlag::NotImmutable);
        store.set_byte_length(150);
        assert_eq!(store.byte_length(), 150);
        assert_eq!(store.per_isolate_accounting_length(), 150);
    }

    /// Проверяет пустой и wasm/shared accounting ветки.
    #[test]
    fn backing_store_empty_wasm_and_shared_accounting() {
        let empty = BackingStoreState::empty(SharedFlag::NotShared);
        assert_eq!(empty.buffer_start(), 0);
        assert_eq!(empty.byte_length(), 0);
        assert!(empty.is_empty());
        assert_eq!(empty.per_isolate_accounting_length(), 0);
        let shared = BackingStoreState::new(
            0x6000_0000,
            64,
            64,
            64,
            SharedFlag::Shared,
            ResizableFlag::NotResizable,
            ImmutableFlag::Immutable,
            WasmMemoryFlag::WasmMemory64,
            true,
            true,
            false,
            7,
        );
        assert_eq!(shared.is_shared(), SharedFlag::Shared);
        assert!(shared.is_wasm_memory());
        assert!(shared.is_wasm_memory64());
        assert_eq!(shared.wasm_memory_flag(), WasmMemoryFlag::WasmMemory64);
        assert!(shared.has_guard_regions());
        assert_eq!(shared.per_isolate_accounting_length(), 0);
        let empty_deleter = BackingStoreState::new(
            0x7000_0000,
            32,
            32,
            32,
            SharedFlag::NotShared,
            ResizableFlag::NotResizable,
            ImmutableFlag::NotImmutable,
            WasmMemoryFlag::WasmMemory32,
            false,
            false,
            true,
            9,
        );
        assert_eq!(empty_deleter.wasm_memory_flag(), WasmMemoryFlag::WasmMemory32);
        assert_eq!(empty_deleter.per_isolate_accounting_length(), 0);
    }
}
