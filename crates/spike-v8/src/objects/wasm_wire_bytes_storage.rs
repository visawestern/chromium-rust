//! `WireBytesStorage` и события компиляции
//! (`compilation-environment.h`) эталона R0.
//!
//! Вход: ссылка на wire-байты.
//! Выход: срез кода и байты модуля (если хранилище их знает).
//! Зависимости: [`super::wasm_module_wire_bytes`],
//! [`super::wasm_module_primitives`].
//! Побочные эффекты: нет.
//! Абстрактный класс эталона моделируется трейтом; реализация для
//! ModuleWireBytes даёт байты модуля, потоковое хранилище — None.
//! Безопасности: unsafe нет.


use super::wasm_module_primitives::WireBytesRef;
use super::wasm_module_wire_bytes::ModuleWireBytes;

/// Хранилище wire-байтов (WireBytesStorage эталона).
pub trait WireBytesStorage {
    /// Код по ссылке.
    fn get_code(&self, reference: WireBytesRef) -> &[u8];

    /// Байты модуля, если хранилище их поддерживает.
    fn get_module_bytes(&self) -> Option<ModuleWireBytes<'_>>;
}

impl WireBytesStorage for ModuleWireBytes<'_> {
    /// Код по ссылке с DCHECK границ как assert.
    fn get_code(&self, reference: WireBytesRef) -> &[u8] {
        assert!(
            self.bounds_check(reference),
            "WireBytesStorage: ссылка в пределах"
        );
        &self.module_bytes()[reference.offset() as usize..reference.end_offset() as usize]
    }

    /// Байты модуля доступны.
    fn get_module_bytes(&self) -> Option<ModuleWireBytes<'_>> {
        Some(*self)
    }
}

/// Событие компиляции (CompilationEvent эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompilationEvent {
    /// Базовая компиляция завершена.
    FinishedBaselineCompilation,
    /// Очередной чанк компиляции завершён.
    FinishedCompilationChunk,
    /// Компиляция не удалась.
    FailedCompilation,
}

/// Callback события компиляции (CompilationEventCallback эталона).
pub trait CompilationEventCallback {
    /// Вызывается событием.
    fn call(&mut self, event: CompilationEvent);

    /// Освобождать ли callback после финального события (по умолчанию да).
    fn release_after_final_event(&self) -> ReleaseAfterFinalEvent {
        ReleaseAfterFinalEvent::ReleaseAfterFinalEvent
    }
}

/// Освобождать ли callback после финального события
/// (ReleaseAfterFinalEvent эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseAfterFinalEvent {
    /// Освободить.
    ReleaseAfterFinalEvent,
    /// Оставить.
    KeepAfterFinalEvent,
}

#[cfg(test)]
mod tests {
    use super::super::wasm_module_primitives::WireBytesRef;
    use super::super::wasm_module_wire_bytes::ModuleWireBytes;
    use super::super::wasm_wire_bytes_storage::*;

    /// Хранилище потока без байтов модуля (как у StreamingDecoder).
    struct StreamingStorage(Vec<u8>);

    impl WireBytesStorage for StreamingStorage {
        /// Код по ссылке из потока.
        fn get_code(&self, reference: WireBytesRef) -> &[u8] {
            &self.0[reference.offset() as usize..reference.end_offset() as usize]
        }

        /// Поток не хранит байты модуля.
        fn get_module_bytes(&self) -> Option<ModuleWireBytes<'_>> {
            None
        }
    }

    /// ModuleWireBytes даёт код и байты модуля; потоковое хранилище не даёт
    /// байтов модуля.
    #[test]
    fn module_bytes_storage() {
        let data: Vec<u8> = (0u8..20).collect();
        let wire = ModuleWireBytes::new(&data);
        assert_eq!(wire.get_code(WireBytesRef::new(4, 3)), &data[4..7]);
        let bytes = wire.get_module_bytes().expect("байты модуля");
        assert_eq!(bytes.module_bytes(), data.as_slice());
        let streaming = StreamingStorage(data.clone());
        assert_eq!(streaming.get_code(WireBytesRef::new(1, 2)), &data[1..3]);
        assert!(streaming.get_module_bytes().is_none());
    }

    /// Ссылка за границами паникует.
    #[test]
    #[should_panic]
    fn out_of_bounds_panics() {
        let data = [0u8; 4];
        let wire = ModuleWireBytes::new(&data);
        let _ = wire.get_code(WireBytesRef::new(3, 2));
    }

    /// Callback, собирающий события; политика по умолчанию.
    struct Collector(Vec<CompilationEvent>);

    impl CompilationEventCallback for Collector {
        /// Запоминает событие.
        fn call(&mut self, event: CompilationEvent) {
            self.0.push(event);
        }
    }

    /// Callback, который остаётся после финального события.
    struct Keeper;

    impl CompilationEventCallback for Keeper {
        /// Ничего не делает.
        fn call(&mut self, _event: CompilationEvent) {}

        /// Просит сохранить callback.
        fn release_after_final_event(&self) -> ReleaseAfterFinalEvent {
            ReleaseAfterFinalEvent::KeepAfterFinalEvent
        }
    }

    /// Проверяет вызовы callback и политику освобождения.
    #[test]
    fn callbacks() {
        let mut collector = Collector(Vec::new());
        collector.call(CompilationEvent::FinishedCompilationChunk);
        collector.call(CompilationEvent::FailedCompilation);
        assert_eq!(
            collector.0,
            vec![
                CompilationEvent::FinishedCompilationChunk,
                CompilationEvent::FailedCompilation
            ]
        );
        assert_eq!(
            collector.release_after_final_event(),
            ReleaseAfterFinalEvent::ReleaseAfterFinalEvent
        );
        assert_eq!(
            Keeper.release_after_final_event(),
            ReleaseAfterFinalEvent::KeepAfterFinalEvent
        );
    }

    /// События и политика освобождения различаются.
    #[test]
    fn events() {
        assert_ne!(
            CompilationEvent::FinishedBaselineCompilation,
            CompilationEvent::FailedCompilation
        );
        assert_ne!(
            CompilationEvent::FinishedCompilationChunk,
            CompilationEvent::FailedCompilation
        );
        assert_ne!(
            ReleaseAfterFinalEvent::ReleaseAfterFinalEvent,
            ReleaseAfterFinalEvent::KeepAfterFinalEvent
        );
    }
}
