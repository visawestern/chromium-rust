//! `wasm::WasmModuleSignatureStorage` (`wasm-module.h`) эталона R0:
//! арена для сигнатур с устойчивыми адресами выделений.
//!
//! Вход: длина и выравнивание (или число элементов T).
//! Выход: дескриптор блока с доступом к байтам и адресу.
//! Зависимости: нет.
//! Побочные эффекты: выделение растит чанки.
//! Указатели эталона моделируются дескриптором (чанк, смещение, длина):
//! внутренние буферы Vec не перемещаются при росте внешнего вектора
//! чанков, поэтому адреса остаются устойчивыми. Начальная ёмкость первого
//! чанка передаётся параметром.
//! Безопасности: unsafe нет.


/// Дескриптор выделенного блока арены: чанк, смещение и длина.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureHandle {
    chunk: usize,
    offset: usize,
    length: usize,
}

impl SignatureHandle {
    /// Номер чанка.
    pub fn chunk(&self) -> usize {
        self.chunk
    }

    /// Смещение в чанке.
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Длина блока в байтах.
    pub fn length(&self) -> usize {
        self.length
    }
}

/// Арена сигнатур (WasmModuleSignatureStorage эталона): векторы байтов,
/// внутренние буферы которых не перемещаются при росте.
///
/// Указатель эталона моделируется [`SignatureHandle`]; начальная ёмкость
/// первого чанка (4 * (sizeof(FunctionSig) + 4) в эталоне) передаётся
/// параметром.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmModuleSignatureStorage {
    storage: Vec<Vec<u8>>,
    initial_chunk_capacity: usize,
}

impl WasmModuleSignatureStorage {
    /// Пустая арена с начальной ёмкостью первого чанка.
    pub fn new(initial_chunk_capacity: usize) -> Self {
        Self {
            storage: Vec::new(),
            initial_chunk_capacity,
        }
    }

    /// Число чанков (для проверок).
    pub fn chunk_count(&self) -> usize {
        self.storage.len()
    }

    /// Байты блока.
    pub fn get(&self, handle: SignatureHandle) -> &[u8] {
        &self.storage[handle.chunk][handle.offset..handle.offset + handle.length]
    }

    /// Изменяемые байты блока.
    pub fn get_mut(&mut self, handle: SignatureHandle) -> &mut [u8] {
        &mut self.storage[handle.chunk][handle.offset..handle.offset + handle.length]
    }

    /// Адрес блока (модель указателя эталона).
    pub fn address_of(&self, handle: SignatureHandle) -> usize {
        self.storage[handle.chunk].as_ptr() as usize + handle.offset
    }

    /// Суммарный зарезервированный размер (TotalReservedSize): размер
    /// вектора плюс его ёмкость по каждому чанку.
    pub fn total_reserved_size(&self) -> usize {
        self.storage
            .iter()
            .map(|chunk| std::mem::size_of::<Vec<u8>>() + chunk.capacity())
            .sum()
    }

    /// Выделяет `length` байт с выравниванием `align` (Allocate эталона).
    pub fn allocate(&mut self, length: usize, align: usize) -> SignatureHandle {
        assert!(
            align.is_power_of_two(),
            "Allocate: выравнивание степень двойки"
        );
        if self.storage.is_empty() {
            return self.expand_and_allocate(length, align);
        }
        let last = self.storage.last().expect("чанк есть");
        let last_size = last.len();
        let pointer = last.as_ptr() as usize + last_size;
        let padding = pointer.wrapping_neg() & (align - 1);
        if last.capacity() - last_size < length + padding {
            return self.expand_and_allocate(length, align);
        }
        self.allocate_unchecked(length, align)
    }

    /// Выделяет массив элементов T (AllocateArray): размер с проверкой
    /// переполнения и выравнивание T. Типизированное чтение остаётся
    /// вызывающему.
    pub fn allocate_array<T>(&mut self, count: usize) -> SignatureHandle {
        let length = count
            .checked_mul(std::mem::size_of::<T>())
            .expect("AllocateArray: без переполнения");
        self.allocate(length, std::mem::align_of::<T>())
    }

    /// Выделение с гарантией расширения (ExpandAndAllocate).
    fn expand_and_allocate(&mut self, length: usize, align: usize) -> SignatureHandle {
        self.allocate_more_storage(length + align - 1);
        self.allocate_unchecked(length, align)
    }

    /// Добавляет чанк достаточной ёмкости (AllocateMoreStorage): не меньше
    /// запроса, для непустой арены не меньше ёмкости последнего чанка.
    fn allocate_more_storage(&mut self, min_length: usize) {
        let new_length = std::cmp::max(
            min_length,
            if self.storage.is_empty() {
                self.initial_chunk_capacity
            } else {
                self.storage
                    .last()
                    .expect("чанк есть")
                    .capacity()
            },
        );
        self.storage.push(Vec::with_capacity(new_length));
    }

    /// Выделение в последнем чанке с DCHECK места (AllocateUnchecked).
    fn allocate_unchecked(&mut self, length: usize, align: usize) -> SignatureHandle {
        let chunk_index = self.storage.len() - 1;
        let last = self.storage.last_mut().expect("чанк есть");
        let last_size = last.len();
        let pointer = last.as_ptr() as usize + last_size;
        let padding = pointer.wrapping_neg() & (align - 1);
        assert!(
            last_size + length + padding <= last.capacity(),
            "AllocateUnchecked: места достаточно"
        );
        last.resize(last_size + length + padding, 0);
        let offset = last_size + padding;
        debug_assert_eq!(
            (last.as_ptr() as usize + offset) & (align - 1),
            0,
            "AllocateUnchecked: выравнивание"
        );
        SignatureHandle {
            chunk: chunk_index,
            offset,
            length,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_signature_storage::*;

    /// Проверяет выравнивание выделений и длину дескриптора.
    #[test]
    fn alignment() {
        let mut storage = WasmModuleSignatureStorage::new(64);
        for (length, align) in [(3usize, 1usize), (8, 8), (16, 16)] {
            let handle = storage.allocate(length, align);
            assert_eq!(handle.length(), length);
            assert_eq!(storage.address_of(handle) % align, 0, "align {align}");
        }
    }

    /// Выравнивание обязано быть степенью двойки.
    #[test]
    #[should_panic]
    fn non_power_of_two_align_panics() {
        let mut storage = WasmModuleSignatureStorage::new(16);
        let _ = storage.allocate(1, 3);
    }

    /// Проверяет расширение при нехватке места и переиспользование
    /// последнего чанка.
    #[test]
    fn expansion() {
        let mut storage = WasmModuleSignatureStorage::new(8);
        let first = storage.allocate(6, 1);
        assert_eq!(storage.chunk_count(), 1);
        // В последнем чанке осталось 2 байта: требуется новый.
        let second = storage.allocate(6, 1);
        assert_eq!(storage.chunk_count(), 2);
        assert_ne!(first.chunk(), second.chunk());
        // Новый чанк ёмкостью 8: ещё 1 байт помещается без расширения.
        let _third = storage.allocate(1, 1);
        assert_eq!(storage.chunk_count(), 2);
    }

    /// Новая арена: первый чанк ёмкостью параметра.
    #[test]
    fn first_chunk_capacity() {
        let mut storage = WasmModuleSignatureStorage::new(4);
        let _handle = storage.allocate(4, 1);
        // Ёмкость 4 исчерпана: следующий чанк тоже на 4 (по последней).
        let _next = storage.allocate(4, 1);
        assert_eq!(storage.chunk_count(), 2);
    }

    /// Данные ранних выделений не меняются после расширений (устойчивость).
    #[test]
    fn stable_data_and_address() {
        let mut storage = WasmModuleSignatureStorage::new(16);
        let first = storage.allocate(4, 1);
        storage.get_mut(first).copy_from_slice(&[1, 2, 3, 4]);
        let address = storage.address_of(first);
        let _big = storage.allocate(32, 8);
        assert_eq!(storage.get(first), &[1, 2, 3, 4]);
        assert_eq!(storage.address_of(first), address);
    }

    /// Проверяет суммарный зарезервированный размер и массив типизированных
    /// элементов.
    #[test]
    fn reserved_size_and_array() {
        let mut storage = WasmModuleSignatureStorage::new(16);
        let empty_size = storage.total_reserved_size();
        let handle = storage.allocate_array::<u32>(4);
        assert_eq!(handle.length(), 16);
        assert_eq!(storage.address_of(handle) % std::mem::align_of::<u32>(), 0);
        assert!(storage.total_reserved_size() > empty_size);
    }

    /// Переполнение при подсчёте размера массива.
    #[test]
    #[should_panic]
    fn array_overflow_panics() {
        let mut storage = WasmModuleSignatureStorage::new(16);
        let _ = storage.allocate_array::<u64>(usize::MAX);
    }
}
