//! `wasm::WellKnownImport` и `wasm::WellKnownImportsList`
//! (`well-known-imports.h`/`.cc`) эталона R0: статусы известных импортов.
//!
//! Вход: размер, готовые статусы или новые значения.
//! Выход: статус по индексу и результат обновления.
//! Зависимости: нет.
//! Побочные эффекты: инициализация и обновление статусов.
//! Статусы хранятся в AtomicU8 с relaxed-порядком, как в эталоне;
//! мьютекс NativeModule остаётся слою кучи. Размер проверяется всегда
//! (в эталоне только под DEBUG).
//! Безопасности: unsafe нет.

use std::sync::atomic::{AtomicU8, Ordering};

/// Статус известного импорта (WellKnownImport эталона): u8-код.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WellKnownImport(u8);

impl WellKnownImport {
    /// Код значения.
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// Значение по коду.
    pub const fn from_raw(raw: u8) -> Self {
        Self(raw)
    }

    /// Вариант WellKnownImport.
    pub const K_UNINSTANTIATED: Self = Self(0);
    /// Вариант WellKnownImport.
    pub const K_GENERIC: Self = Self(1);
    /// Вариант WellKnownImport.
    pub const K_LINK_ERROR: Self = Self(2);
    /// Вариант WellKnownImport.
    pub const K_FIRST_COMPILE_TIME_IMPORT: Self = Self(3);
    /// Вариант WellKnownImport.
    pub const K_STRING_CAST: Self = Self(3);
    /// Вариант WellKnownImport.
    pub const K_STRING_CAST_SHARED: Self = Self(4);
    /// Вариант WellKnownImport.
    pub const K_STRING_CHAR_CODE_AT: Self = Self(5);
    /// Вариант WellKnownImport.
    pub const K_STRING_CHAR_CODE_AT_SHARED: Self = Self(6);
    /// Вариант WellKnownImport.
    pub const K_STRING_CODE_POINT_AT: Self = Self(7);
    /// Вариант WellKnownImport.
    pub const K_STRING_CODE_POINT_AT_SHARED: Self = Self(8);
    /// Вариант WellKnownImport.
    pub const K_STRING_COMPARE: Self = Self(9);
    /// Вариант WellKnownImport.
    pub const K_STRING_COMPARE_SHARED: Self = Self(10);
    /// Вариант WellKnownImport.
    pub const K_STRING_CONCAT: Self = Self(11);
    /// Вариант WellKnownImport.
    pub const K_STRING_CONCAT_SHARED: Self = Self(12);
    /// Вариант WellKnownImport.
    pub const K_STRING_EQUALS: Self = Self(13);
    /// Вариант WellKnownImport.
    pub const K_STRING_EQUALS_SHARED: Self = Self(14);
    /// Вариант WellKnownImport.
    pub const K_STRING_FROM_CHAR_CODE: Self = Self(15);
    /// Вариант WellKnownImport.
    pub const K_STRING_FROM_CHAR_CODE_SHARED: Self = Self(16);
    /// Вариант WellKnownImport.
    pub const K_STRING_FROM_CODE_POINT: Self = Self(17);
    /// Вариант WellKnownImport.
    pub const K_STRING_FROM_CODE_POINT_SHARED: Self = Self(18);
    /// Вариант WellKnownImport.
    pub const K_STRING_FROM_UTF8_ARRAY: Self = Self(19);
    /// Вариант WellKnownImport.
    pub const K_STRING_FROM_UTF8_ARRAY_SHARED: Self = Self(20);
    /// Вариант WellKnownImport.
    pub const K_STRING_FROM_WTF16_ARRAY: Self = Self(21);
    /// Вариант WellKnownImport.
    pub const K_STRING_FROM_WTF16_ARRAY_SHARED: Self = Self(22);
    /// Вариант WellKnownImport.
    pub const K_STRING_INTO_UTF8_ARRAY: Self = Self(23);
    /// Вариант WellKnownImport.
    pub const K_STRING_INTO_UTF8_ARRAY_SHARED: Self = Self(24);
    /// Вариант WellKnownImport.
    pub const K_STRING_LENGTH: Self = Self(25);
    /// Вариант WellKnownImport.
    pub const K_STRING_LENGTH_SHARED: Self = Self(26);
    /// Вариант WellKnownImport.
    pub const K_STRING_MEASURE_UTF8: Self = Self(27);
    /// Вариант WellKnownImport.
    pub const K_STRING_MEASURE_UTF8_SHARED: Self = Self(28);
    /// Вариант WellKnownImport.
    pub const K_STRING_SUBSTRING: Self = Self(29);
    /// Вариант WellKnownImport.
    pub const K_STRING_SUBSTRING_SHARED: Self = Self(30);
    /// Вариант WellKnownImport.
    pub const K_STRING_TEST: Self = Self(31);
    /// Вариант WellKnownImport.
    pub const K_STRING_TEST_SHARED: Self = Self(32);
    /// Вариант WellKnownImport.
    pub const K_STRING_TO_UTF8_ARRAY: Self = Self(33);
    /// Вариант WellKnownImport.
    pub const K_STRING_TO_UTF8_ARRAY_SHARED: Self = Self(34);
    /// Вариант WellKnownImport.
    pub const K_STRING_TO_WTF16_ARRAY: Self = Self(35);
    /// Вариант WellKnownImport.
    pub const K_STRING_TO_WTF16_ARRAY_SHARED: Self = Self(36);
    /// Вариант WellKnownImport.
    pub const K_CONFIGURE_ALL_PROTOTYPES: Self = Self(37);
    /// Вариант WellKnownImport.
    pub const K_LAST_COMPILE_TIME_IMPORT: Self = Self(37);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_BIG_INT64: Self = Self(38);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_BIG_UINT64: Self = Self(39);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_FLOAT32: Self = Self(40);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_FLOAT64: Self = Self(41);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_INT8: Self = Self(42);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_INT16: Self = Self(43);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_INT32: Self = Self(44);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_UINT8: Self = Self(45);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_UINT16: Self = Self(46);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_GET_UINT32: Self = Self(47);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_BIG_INT64: Self = Self(48);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_BIG_UINT64: Self = Self(49);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_FLOAT32: Self = Self(50);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_FLOAT64: Self = Self(51);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_INT8: Self = Self(52);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_INT16: Self = Self(53);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_INT32: Self = Self(54);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_UINT8: Self = Self(55);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_UINT16: Self = Self(56);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_SET_UINT32: Self = Self(57);
    /// Вариант WellKnownImport.
    pub const K_DATA_VIEW_BYTE_LENGTH: Self = Self(58);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_ACOS: Self = Self(59);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_ASIN: Self = Self(60);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_ATAN: Self = Self(61);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_ATAN2: Self = Self(62);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_COS: Self = Self(63);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_SIN: Self = Self(64);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_TAN: Self = Self(65);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_EXP: Self = Self(66);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_LOG: Self = Self(67);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_POW: Self = Self(68);
    /// Вариант WellKnownImport.
    pub const K_MATH_F64_SQRT: Self = Self(69);
    /// Вариант WellKnownImport.
    pub const K_DOUBLE_TO_STRING: Self = Self(70);
    /// Вариант WellKnownImport.
    pub const K_INT_TO_STRING: Self = Self(71);
    /// Вариант WellKnownImport.
    pub const K_PARSE_FLOAT: Self = Self(72);
    /// Вариант WellKnownImport.
    pub const K_STRING_INDEX_OF: Self = Self(73);
    /// Вариант WellKnownImport.
    pub const K_STRING_INDEX_OF_IMPORTED: Self = Self(74);
    /// Вариант WellKnownImport.
    pub const K_STRING_TO_LOCALE_LOWER_CASE_STRINGREF: Self = Self(75);
    /// Вариант WellKnownImport.
    pub const K_STRING_TO_LOWER_CASE_STRINGREF: Self = Self(76);
    /// Вариант WellKnownImport.
    pub const K_STRING_TO_LOWER_CASE_IMPORTED: Self = Self(77);
    /// Вариант WellKnownImport.
    pub const K_FAST_APICALL: Self = Self(78);
}

/// Является ли импорт compile-time (IsCompileTimeImport эталона).
pub fn is_compile_time_import(import: WellKnownImport) -> bool {
    import.raw() >= WellKnownImport::K_FIRST_COMPILE_TIME_IMPORT.raw()
        && import.raw() <= WellKnownImport::K_LAST_COMPILE_TIME_IMPORT.raw()
}

/// Имя статуса для отладки (WellKnownImportName эталона); неизвестный код
/// паникует (UNREACHABLE).
pub fn well_known_import_name_of(import: WellKnownImport) -> &'static str {
    match import {
        WellKnownImport::K_UNINSTANTIATED => "uninstantiated",
        WellKnownImport::K_GENERIC => "generic",
        WellKnownImport::K_LINK_ERROR => "LinkError",
        WellKnownImport::K_DATA_VIEW_GET_BIG_INT64 => "DataView.getBigInt64",
        WellKnownImport::K_DATA_VIEW_GET_BIG_UINT64 => "DataView.getBigUint64",
        WellKnownImport::K_DATA_VIEW_GET_FLOAT32 => "DataView.getFloat32",
        WellKnownImport::K_DATA_VIEW_GET_FLOAT64 => "DataView.getFloat64",
        WellKnownImport::K_DATA_VIEW_GET_INT8 => "DataView.getInt8",
        WellKnownImport::K_DATA_VIEW_GET_INT16 => "DataView.getInt16",
        WellKnownImport::K_DATA_VIEW_GET_INT32 => "DataView.getInt32",
        WellKnownImport::K_DATA_VIEW_GET_UINT8 => "DataView.getUint8",
        WellKnownImport::K_DATA_VIEW_GET_UINT16 => "DataView.getUint16",
        WellKnownImport::K_DATA_VIEW_GET_UINT32 => "DataView.getUint32",
        WellKnownImport::K_DATA_VIEW_SET_BIG_INT64 => "DataView.setBigInt64",
        WellKnownImport::K_DATA_VIEW_SET_BIG_UINT64 => "DataView.setBigUint64",
        WellKnownImport::K_DATA_VIEW_SET_FLOAT32 => "DataView.setFloat32",
        WellKnownImport::K_DATA_VIEW_SET_FLOAT64 => "DataView.setFloat64",
        WellKnownImport::K_DATA_VIEW_SET_INT8 => "DataView.setInt8",
        WellKnownImport::K_DATA_VIEW_SET_INT16 => "DataView.setInt16",
        WellKnownImport::K_DATA_VIEW_SET_INT32 => "DataView.setInt32",
        WellKnownImport::K_DATA_VIEW_SET_UINT8 => "DataView.setUint8",
        WellKnownImport::K_DATA_VIEW_SET_UINT16 => "DataView.setUint16",
        WellKnownImport::K_DATA_VIEW_SET_UINT32 => "DataView.setUint32",
        WellKnownImport::K_DATA_VIEW_BYTE_LENGTH => "DataView.byteLength",
        WellKnownImport::K_MATH_F64_ACOS => "Math.acos",
        WellKnownImport::K_MATH_F64_ASIN => "Math.asin",
        WellKnownImport::K_MATH_F64_ATAN => "Math.atan",
        WellKnownImport::K_MATH_F64_ATAN2 => "Math.atan2",
        WellKnownImport::K_MATH_F64_COS => "Math.cos",
        WellKnownImport::K_MATH_F64_SIN => "Math.sin",
        WellKnownImport::K_MATH_F64_TAN => "Math.tan",
        WellKnownImport::K_MATH_F64_EXP => "Math.exp",
        WellKnownImport::K_MATH_F64_LOG => "Math.log",
        WellKnownImport::K_MATH_F64_POW => "Math.pow",
        WellKnownImport::K_MATH_F64_SQRT => "Math.sqrt",
        WellKnownImport::K_DOUBLE_TO_STRING => "DoubleToString",
        WellKnownImport::K_INT_TO_STRING => "IntToString",
        WellKnownImport::K_PARSE_FLOAT => "ParseFloat",
        WellKnownImport::K_STRING_INDEX_OF => "String.indexOf",
        WellKnownImport::K_STRING_INDEX_OF_IMPORTED => "String.indexOf",
        WellKnownImport::K_STRING_TO_LOCALE_LOWER_CASE_STRINGREF => "String.toLocaleLowerCase",
        WellKnownImport::K_STRING_TO_LOWER_CASE_STRINGREF => "String.toLowerCase",
        WellKnownImport::K_STRING_TO_LOWER_CASE_IMPORTED => "String.toLowerCase",
        WellKnownImport::K_STRING_CAST => "js-string:cast",
        WellKnownImport::K_STRING_CAST_SHARED => "js-string:cast",
        WellKnownImport::K_STRING_CHAR_CODE_AT => "js-string:charCodeAt",
        WellKnownImport::K_STRING_CHAR_CODE_AT_SHARED => "js-string:charCodeAt",
        WellKnownImport::K_STRING_CODE_POINT_AT => "js-string:codePointAt",
        WellKnownImport::K_STRING_CODE_POINT_AT_SHARED => "js-string:codePointAt",
        WellKnownImport::K_STRING_COMPARE => "js-string:compare",
        WellKnownImport::K_STRING_COMPARE_SHARED => "js-string:compare",
        WellKnownImport::K_STRING_CONCAT => "js-string:concat",
        WellKnownImport::K_STRING_CONCAT_SHARED => "js-string:concat",
        WellKnownImport::K_STRING_EQUALS => "js-string:equals",
        WellKnownImport::K_STRING_EQUALS_SHARED => "js-string:equals",
        WellKnownImport::K_STRING_FROM_CHAR_CODE => "js-string:fromCharCode",
        WellKnownImport::K_STRING_FROM_CHAR_CODE_SHARED => "js-string:fromCharCode",
        WellKnownImport::K_STRING_FROM_CODE_POINT => "js-string:fromCodePoint",
        WellKnownImport::K_STRING_FROM_CODE_POINT_SHARED => "js-string:fromCodePoint",
        WellKnownImport::K_STRING_FROM_UTF8_ARRAY => "text-decoder:decodeStringFromUTF8Array",
        WellKnownImport::K_STRING_FROM_UTF8_ARRAY_SHARED => "text-decoder:decodeStringFromUTF8Array",
        WellKnownImport::K_STRING_FROM_WTF16_ARRAY => "js-string:fromCharCodeArray",
        WellKnownImport::K_STRING_FROM_WTF16_ARRAY_SHARED => "js-string:fromCharCodeArray",
        WellKnownImport::K_STRING_INTO_UTF8_ARRAY => "text-encoder:encodeStringIntoUTF8Array",
        WellKnownImport::K_STRING_INTO_UTF8_ARRAY_SHARED => "text-encoder:encodeStringIntoUTF8Array",
        WellKnownImport::K_STRING_TO_UTF8_ARRAY => "text-encoder:encodeStringToUTF8Array",
        WellKnownImport::K_STRING_TO_UTF8_ARRAY_SHARED => "text-encoder:encodeStringToUTF8Array",
        WellKnownImport::K_STRING_LENGTH => "js-string:length",
        WellKnownImport::K_STRING_LENGTH_SHARED => "js-string:length",
        WellKnownImport::K_STRING_MEASURE_UTF8 => "text-encoder:measureStringAsUTF8",
        WellKnownImport::K_STRING_MEASURE_UTF8_SHARED => "text-encoder:measureStringAsUTF8",
        WellKnownImport::K_STRING_SUBSTRING => "js-string:substring",
        WellKnownImport::K_STRING_SUBSTRING_SHARED => "js-string:substring",
        WellKnownImport::K_STRING_TEST => "js-string:test",
        WellKnownImport::K_STRING_TEST_SHARED => "js-string:test",
        WellKnownImport::K_STRING_TO_WTF16_ARRAY => "js-string:intoCharCodeArray",
        WellKnownImport::K_STRING_TO_WTF16_ARRAY_SHARED => "js-string:intoCharCodeArray",
        WellKnownImport::K_CONFIGURE_ALL_PROTOTYPES => "js-prototypes:configureAll",
        WellKnownImport::K_FAST_APICALL => "fast API call",
        _ => panic!("WellKnownImportName: неизвестный код"),
    }
}

/// Результат обновления статусов (UpdateResult эталона).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateResult {
    /// Найдена несовместимость.
    FoundIncompatibility,
    /// Обновление успешно.
    Ok,
}

/// Список статусов известных импортов: атомарные статусы для
/// конкурентного чтения.
pub struct WellKnownImportsList {
    statuses: Vec<AtomicU8>,
    size: usize,
}

impl Default for WellKnownImportsList {
    /// Пустой неинициализированный список.
    fn default() -> Self {
        Self::new()
    }
}

impl WellKnownImportsList {
    /// Несовместимость (kFoundIncompatibility).
    pub const K_FOUND_INCOMPATIBILITY: UpdateResult = UpdateResult::FoundIncompatibility;
    /// Успех (kOK).
    pub const K_OK: UpdateResult = UpdateResult::Ok;

    /// Пустой список.
    pub fn new() -> Self {
        Self {
            statuses: Vec::new(),
            size: 0,
        }
    }

    /// Обычная инициализация: выделяет статусы kUninstantiated на размер.
    pub fn initialize(&mut self, size: usize) {
        assert_eq!(self.size, 0, "WellKnownImportsList: одна инициализация");
        self.statuses = (0..size)
            .map(|_| AtomicU8::new(WellKnownImport::K_UNINSTANTIATED.raw()))
            .collect();
        self.size = size;
    }

    /// Инициализация из готовых статусов (десериализация): все слоты должны
    /// быть пустыми.
    pub fn initialize_from_entries(&mut self, entries: &[WellKnownImport]) {
        assert_eq!(entries.len(), self.size, "WellKnownImportsList: размер совпадает");
        for (index, entry) in entries.iter().enumerate() {
            assert_eq!(
                self.statuses[index].load(Ordering::Relaxed),
                WellKnownImport::K_UNINSTANTIATED.raw(),
                "WellKnownImportsList: слот пуст"
            );
            self.statuses[index].store(entry.raw(), Ordering::Relaxed);
        }
    }

    /// Статус по индексу (DCHECK границы как assert).
    pub fn get(&self, index: usize) -> WellKnownImport {
        assert!(index < self.size, "WellKnownImportsList: индекс в пределах");
        WellKnownImport::from_raw(self.statuses[index].load(Ordering::Relaxed))
    }

    /// Обновляет статусы: generic и совпадающие пропускаются, пустые
    /// заполняются; при конфликте все статусы, кроме compile-time, становятся
    /// generic, и возвращается несовместимость.
    pub fn update(&mut self, entries: &[WellKnownImport]) -> UpdateResult {
        assert_eq!(entries.len(), self.size, "WellKnownImportsList: размер совпадает");
        for (i, entry) in entries.iter().enumerate() {
            assert_ne!(
                *entry,
                WellKnownImport::K_UNINSTANTIATED,
                "WellKnownImportsList: новый статус задан"
            );
            let old = WellKnownImport::from_raw(self.statuses[i].load(Ordering::Relaxed));
            if old == WellKnownImport::K_GENERIC {
                continue;
            }
            if old == *entry {
                continue;
            }
            if old == WellKnownImport::K_UNINSTANTIATED {
                self.statuses[i].store(entry.raw(), Ordering::Relaxed);
            } else {
                for (j, status_slot) in self.statuses.iter().enumerate() {
                    let status = WellKnownImport::from_raw(status_slot.load(Ordering::Relaxed));
                    if is_compile_time_import(status) {
                        assert_ne!(i, j, "WellKnownImportsList: конфликт не у compile-time");
                        continue;
                    }
                    status_slot.store(WellKnownImport::K_GENERIC.raw(), Ordering::Relaxed);
                }
                return UpdateResult::FoundIncompatibility;
            }
        }
        UpdateResult::Ok
    }
}

#[cfg(test)]
mod tests {
    use super::super::wasm_well_known_imports::*;

    /// Проверяет коды и диапазон compile-time импортов.
    #[test]
    fn import_codes() {
        assert_eq!(WellKnownImport::K_UNINSTANTIATED.raw(), 0);
        assert_eq!(WellKnownImport::K_GENERIC.raw(), 1);
        assert_eq!(WellKnownImport::K_LINK_ERROR.raw(), 2);
        assert_eq!(
            WellKnownImport::K_STRING_CAST,
            WellKnownImport::K_FIRST_COMPILE_TIME_IMPORT
        );
        assert_eq!(
            WellKnownImport::K_CONFIGURE_ALL_PROTOTYPES,
            WellKnownImport::K_LAST_COMPILE_TIME_IMPORT
        );
        assert!(is_compile_time_import(WellKnownImport::K_FIRST_COMPILE_TIME_IMPORT));
        assert!(is_compile_time_import(WellKnownImport::K_LAST_COMPILE_TIME_IMPORT));
        assert!(!is_compile_time_import(WellKnownImport::K_GENERIC));
        assert!(!is_compile_time_import(WellKnownImport::K_MATH_F64_COS));
    }

    /// Имена статусов: базовые, алиасы, все известные коды.
    #[test]
    fn import_names() {
        assert_eq!(
            well_known_import_name_of(WellKnownImport::K_UNINSTANTIATED),
            "uninstantiated"
        );
        assert_eq!(well_known_import_name_of(WellKnownImport::K_GENERIC), "generic");
        assert_eq!(well_known_import_name_of(WellKnownImport::K_LINK_ERROR), "LinkError");
        assert_eq!(
            well_known_import_name_of(WellKnownImport::K_STRING_CAST),
            well_known_import_name_of(WellKnownImport::K_FIRST_COMPILE_TIME_IMPORT)
        );
        assert_eq!(
            well_known_import_name_of(WellKnownImport::K_DATA_VIEW_GET_INT32),
            "DataView.getInt32"
        );
        assert_eq!(
            well_known_import_name_of(WellKnownImport::K_CONFIGURE_ALL_PROTOTYPES),
            "js-prototypes:configureAll"
        );
        assert_eq!(
            well_known_import_name_of(WellKnownImport::K_FAST_APICALL),
            "fast API call"
        );
        for raw in 0..=WellKnownImport::K_FAST_APICALL.raw() {
            assert!(!well_known_import_name_of(WellKnownImport::from_raw(raw)).is_empty());
        }
    }

    /// Неизвестный код имени паникует (UNREACHABLE эталона).
    #[test]
    #[should_panic]
    fn unknown_import_name_panics() {
        let _ = well_known_import_name_of(WellKnownImport::from_raw(200));
    }

    /// Проверяет инициализацию по размеру и доступ с границей.
    #[test]
    fn initialize_and_get() {
        let mut list = WellKnownImportsList::new();
        list.initialize(3);
        for index in 0..3 {
            assert_eq!(list.get(index), WellKnownImport::K_UNINSTANTIATED);
        }
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            list.get(3)
        }))
        .is_err());
        list.initialize_from_entries(&[
            WellKnownImport::K_GENERIC,
            WellKnownImport::K_MATH_F64_COS,
            WellKnownImport::K_LINK_ERROR,
        ]);
        assert_eq!(list.get(0), WellKnownImport::K_GENERIC);
        assert_eq!(list.get(1), WellKnownImport::K_MATH_F64_COS);
        assert_eq!(list.get(2), WellKnownImport::K_LINK_ERROR);
    }

    /// Проверяет Update: совпадение, пропуск generic и заполнение пустого
    /// слота.
    #[test]
    fn update_statuses() {
        let mut list = WellKnownImportsList::new();
        list.initialize(2);
        list.initialize_from_entries(&[
            WellKnownImport::K_MATH_F64_COS,
            WellKnownImport::K_GENERIC,
        ]);
        assert_eq!(
            list.update(&[
                WellKnownImport::K_MATH_F64_COS,
                WellKnownImport::K_MATH_F64_SIN
            ]),
            WellKnownImportsList::K_OK
        );
        assert_eq!(list.get(0), WellKnownImport::K_MATH_F64_COS);
        // Generic-статус не меняется.
        assert_eq!(list.get(1), WellKnownImport::K_GENERIC);
        let mut list = WellKnownImportsList::new();
        list.initialize(1);
        assert_eq!(
            list.update(&[WellKnownImport::K_MATH_F64_COS]),
            WellKnownImportsList::K_OK
        );
        assert_eq!(list.get(0), WellKnownImport::K_MATH_F64_COS);
    }

    /// Несовместимость: старый не-generic статус отличается от нового.
    #[test]
    fn update_incompatibility() {
        let mut list = WellKnownImportsList::new();
        list.initialize(3);
        list.update(&[
            WellKnownImport::K_STRING_CAST,
            WellKnownImport::K_MATH_F64_COS,
            WellKnownImport::K_GENERIC,
        ]);
        assert_eq!(
            list.update(&[
                WellKnownImport::K_STRING_CAST,
                WellKnownImport::K_MATH_F64_SIN,
                WellKnownImport::K_MATH_F64_TAN
            ]),
            WellKnownImportsList::K_FOUND_INCOMPATIBILITY
        );
        // Compile-time импорт сохранён, прочие стали generic.
        assert_eq!(list.get(0), WellKnownImport::K_STRING_CAST);
        assert_eq!(list.get(1), WellKnownImport::K_GENERIC);
        assert_eq!(list.get(2), WellKnownImport::K_GENERIC);
    }
}
