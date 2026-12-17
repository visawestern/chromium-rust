//! `wasm::WasmError` и `wasm::Result<T>` (`wasm-result.h`) эталона R0:
//! ошибка wasm и результат «значение или ошибка».
//!
//! Вход: смещение и сообщение (printf-формат эталона моделируется
//! готовой String) либо значение T.
//! Выход: согласованная ошибка и результат с доступом к значению.
//! Зависимости: нет.
//! Побочные эффекты: нет.
//! В C++ у Result всегда есть value_ (по умолчанию T{}), даже при ошибке;
//! это сохранено (struct, а не enum).
//! Безопасности: unsafe нет.


/// Ошибка wasm с позицией и сообщением (WasmError эталона).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmError {
    offset: u32,
    message: String,
}

impl Default for WasmError {
    /// Нет ошибки: смещение kNoErrorOffset и пустое сообщение.
    fn default() -> Self {
        Self {
            offset: Self::K_NO_ERROR_OFFSET,
            message: String::new(),
        }
    }
}

impl WasmError {
    /// Смещение «ошибки нет» (kNoErrorOffset).
    pub const K_NO_ERROR_OFFSET: u32 = u32::MAX;

    /// Ошибка со смещением и сообщением (DCHECK смещения и непустого
    /// сообщения как assert).
    pub fn new(offset: u32, message: String) -> Self {
        assert_ne!(offset, Self::K_NO_ERROR_OFFSET, "WasmError: смещение ошибки");
        assert!(!message.is_empty(), "WasmError: сообщение не пусто");
        Self { offset, message }
    }

    /// Есть ли ошибка; DCHECK согласованности смещения и сообщения.
    pub fn has_error(&self) -> bool {
        assert_eq!(
            self.offset == Self::K_NO_ERROR_OFFSET,
            self.message.is_empty(),
            "WasmError: согласованность смещения и сообщения"
        );
        self.offset != Self::K_NO_ERROR_OFFSET
    }

    /// Смещение ошибки.
    pub fn offset(&self) -> u32 {
        self.offset
    }

    /// Сообщение ошибки.
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Результат wasm: значение T и ошибка (Result<T> эталона). Значение есть
/// всегда (по умолчанию T{}), как в C++.
#[derive(Debug, Clone)]
pub struct WasmResult<T> {
    value: T,
    error: WasmError,
}

impl<T: Default> Default for WasmResult<T> {
    /// Успешный результат со значением по умолчанию.
    fn default() -> Self {
        Self {
            value: T::default(),
            error: WasmError::default(),
        }
    }
}

impl<T: Default> WasmResult<T> {
    /// Успешный результат со значением.
    pub fn new(value: T) -> Self {
        Self {
            value,
            error: WasmError::default(),
        }
    }

    /// Результат-ошибка со значением по умолчанию.
    pub fn from_error(error: WasmError) -> Self {
        Self {
            value: T::default(),
            error,
        }
    }

    /// Успешен ли результат.
    pub fn ok(&self) -> bool {
        !self.failed()
    }

    /// Есть ли ошибка.
    pub fn failed(&self) -> bool {
        self.error.has_error()
    }

    /// Ошибка результата.
    pub fn error(&self) -> &WasmError {
        &self.error
    }

    /// Значение (DCHECK успеха как assert).
    pub fn value(&self) -> &T {
        assert!(self.ok(), "WasmResult: value только при успехе");
        &self.value
    }

    /// Конверсия в результат другого типа (operator Result<U> эталона).
    pub fn convert<U: Default + From<T>>(self) -> WasmResult<U> {
        if self.ok() {
            WasmResult::new(U::from(self.value))
        } else {
            WasmResult::from_error(self.error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_result::*;

    /// Проверяет WasmError: умолчание, создание и согласованность.
    #[test]
    fn wasm_error() {
        let default_error = WasmError::default();
        assert_eq!(default_error.offset(), WasmError::K_NO_ERROR_OFFSET);
        assert!(!default_error.has_error());
        assert!(default_error.message().is_empty());
        let error = WasmError::new(4, String::from("bad"));
        assert!(error.has_error());
        assert_eq!(error.offset(), 4);
        assert_eq!(error.message(), "bad");
    }

    /// Проверяет DCHECK для смещения и пустого сообщения.
    #[test]
    #[should_panic]
    fn no_error_offset_panics() {
        let _ = WasmError::new(WasmError::K_NO_ERROR_OFFSET, String::from("x"));
    }

    /// Проверяет DCHECK пустого сообщения.
    #[test]
    #[should_panic]
    fn empty_message_panics() {
        let _ = WasmError::new(1, String::new());
    }

    /// Проверяет Result: успех, ошибка и доступ к значению.
    #[test]
    fn wasm_result() {
        let default_result: WasmResult<u32> = WasmResult::default();
        assert!(default_result.ok());
        assert!(!default_result.failed());
        assert_eq!(*default_result.value(), 0);
        let ok = WasmResult::new(7u32);
        assert!(ok.ok());
        assert_eq!(*ok.value(), 7);
        let failed = WasmResult::<u32>::from_error(WasmError::new(2, String::from("bad")));
        assert!(failed.failed());
        assert!(!failed.ok());
        assert_eq!(failed.error().offset(), 2);
    }

    /// Проверяет DCHECK доступа к значению при ошибке.
    #[test]
    #[should_panic]
    fn value_on_error_panics() {
        let failed = WasmResult::<u32>::from_error(WasmError::new(2, String::from("bad")));
        let _ = failed.value();
    }

    /// Проверяет конверсию в Result другого типа.
    #[test]
    fn wasm_result_conversion() {
        let ok = WasmResult::new(5u8);
        let converted: WasmResult<u32> = ok.convert();
        assert_eq!(*converted.value(), 5);
        let failed = WasmResult::<u8>::from_error(WasmError::new(1, String::from("x")));
        let converted: WasmResult<u32> = failed.convert();
        assert!(converted.failed());
        assert_eq!(converted.error().offset(), 1);
    }
}
