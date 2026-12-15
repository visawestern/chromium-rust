//! Порт `v8/src/objects/map-word.h` и `map-word-inl.h` эталона R0 для
//! конфигурации без сжатия указателей и без external code space; ветка
//! external code space перенесена явными методами с суффиксом.
//!
//! Соответствие имён: `MapWord` → [`MapWord`], `FromMap`/`ToMap` →
//! [`MapWord::from_map`]/[`MapWord::to_map`], `IsForwardingAddress` →
//! [`MapWord::is_forwarding_address`], `FromForwardingAddress` →
//! [`MapWord::from_forwarding_address`], `ToForwardingAddress` →
//! [`MapWord::to_forwarding_address`], `ptr()` → [`MapWord::ptr`].
//! Упаковка map-слова (V8_MAP_PACKING) в целевой конфигурации выключена:
//! [`MapWord::is_packed`] всегда ложно, как в else-ветке заголовка.
//! `IsMapOrForwarded` требует карту и InstanceTypeChecker — придёт со
//! слоем HeapObject/Map.

use super::smi::{from_intptr, smi_value};
use super::tagged::{Address, HeapObject, Map, Tagged, K_FORWARDING_TAG, K_FORWARDING_TAG_MASK, K_HEAP_OBJECT_TAG};

/// Выравнивание объектов кучи в байтах (kObjectAlignment = 1<<3 на 64 бита).
pub const K_OBJECT_ALIGNMENT: i64 = 8;

/// Значение первого слова объекта кучи (MapWord в эталоне).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapWord {
    value_: Address,
}

impl MapWord {
    /// Создаёт map-слово из сырого значения (доступно слоям кучи эталона).
    ///
    /// Вход: `value_` — сырое первое слово.
    /// Выход: map-слово.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_raw_value(value_: Address) -> Self {
        MapWord { value_ }
    }

    /// Создаёт map-слово из указателя на карту (FromMap без упаковки).
    ///
    /// Вход: `map`.
    /// Выход: map-слово с указателем карты.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_map(map: Tagged<Map>) -> Self {
        MapWord { value_: map.ptr() }
    }

    /// Представляет map-слово как указатель на карту (ToMap).
    ///
    /// Вход: нет.
    /// Выход: указатель карты.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn to_map(&self) -> Tagged<Map> {
        Tagged::from_raw(self.value_)
    }

    /// Является ли слово forwarding-адресом по тегу (без external code space).
    ///
    /// Вход: нет.
    /// Выход: true при младших битах 00 (kForwardingTag).
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_forwarding_address(&self) -> bool {
        (self.value_ & K_FORWARDING_TAG_MASK) == K_FORWARDING_TAG
    }

    /// Создаёт forwarding map-слово из адреса цели (без external code space):
    /// значение — адрес цели как есть (ptr минус kHeapObjectTag в эталоне).
    ///
    /// Вход: `_host` — владелец слова (не нужен без external); `object` — цель.
    /// Выход: map-слово с адресом цели.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn from_forwarding_address(
        _host: Tagged<HeapObject>,
        object: Tagged<HeapObject>,
    ) -> Self {
        MapWord { value_: object.ptr().wrapping_sub(K_HEAP_OBJECT_TAG) }
    }

    /// Представляет map-слово как forwarding-адрес цели.
    ///
    /// Вход: `_host` — владелец слова (не нужен без external).
    /// Выход: указатель на цель.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn to_forwarding_address(&self, _host: Tagged<HeapObject>) -> Tagged<HeapObject> {
        Tagged::from_heap_address(self.value_)
    }

    /// Является ли слово forwarding-адресом в кодировке external code space
    /// (Smi-разность от хоста): тег Smi у значения.
    ///
    /// Вход: нет.
    /// Выход: true при теге Smi.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_forwarding_address_external_code_space(&self) -> bool {
        super::tagged::has_smi_tag(self.value_)
    }

    /// Создаёт forwarding map-слово external-кодировкой: Smi от
    /// (цель - хост)/kObjectAlignment; вне диапазона Smi — паника.
    ///
    /// Вход: `host`; `object` — адреса с ptr-разностью, кратной выравниванию.
    /// Выход: map-слово с Smi-значением разности.
    /// Зависимости: [`super::smi::from_intptr`]. Побочные эффекты: паника вне диапазона Smi.
    pub fn from_forwarding_address_external_code_space(
        host: Tagged<HeapObject>,
        object: Tagged<HeapObject>,
    ) -> Self {
        let diff = (object.ptr() as i64).wrapping_sub(host.ptr() as i64);
        debug_assert!(diff % K_OBJECT_ALIGNMENT == 0);
        MapWord { value_: from_intptr(diff / K_OBJECT_ALIGNMENT).ptr() }
    }

    /// Декодирует external-forwarding слово обратно в адрес цели.
    ///
    /// Вход: `host` — владелец слова.
    /// Выход: указатель на цель.
    /// Зависимости: [`super::smi::smi_value`]. Побочные эффекты: нет.
    pub const fn to_forwarding_address_external_code_space(
        &self,
        host: Tagged<HeapObject>,
    ) -> Tagged<HeapObject> {
        let diff = (smi_value(self.value_) as i64) * K_OBJECT_ALIGNMENT;
        Tagged::from_heap_address((host.address() as i64 + diff) as Address)
    }

    /// Сырое значение слова (`ptr()` в эталоне).
    ///
    /// Вход: нет.
    /// Выход: значение первого слова.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn ptr(&self) -> Address {
        self.value_
    }

    /// Упаковано ли слово (V8_MAP_PACKING выключен в целевой конфигурации).
    ///
    /// Вход: `_mapword` — проверяемое значение.
    /// Выход: всегда false, как else-ветка заголовка.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub const fn is_packed(_mapword: Address) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::map_word::MapWord;
    use super::super::tagged::{HeapObject, Map, Tagged};

    /// Проверяет обычную ветку map-указателя и forwarding-тег ветку без external code space.
    #[test]
    fn map_and_forwarding_tag_branch() {
        let map = Tagged::<Map>::from_heap_address(0x2000);
        let word = MapWord::from_map(map);
        assert_eq!(word.ptr(), map.ptr());
        assert_eq!(word.to_map().ptr(), map.ptr());
        assert!(!word.is_forwarding_address());
        assert!(!MapWord::is_packed(word.ptr()));
        let host = Tagged::<HeapObject>::from_heap_address(0x10000);
        let target = Tagged::<HeapObject>::from_heap_address(0x10100);
        let fwd = MapWord::from_forwarding_address(host, target);
        assert_eq!(fwd.ptr(), 0x10100);
        assert!(fwd.is_forwarding_address());
        assert_eq!(fwd.to_forwarding_address(host), target);
        assert_eq!(MapWord::from_map(map), MapWord::from_map(map));
        assert_ne!(MapWord::from_map(map), fwd);
    }

    /// Проверяет external-code-space кодировку diff в Smi (явная ветка заголовка).
    #[test]
    fn forwarding_external_branch() {
        let host = Tagged::<HeapObject>::from_heap_address(0x10000);
        let target = Tagged::<HeapObject>::from_heap_address(0x10100);
        let word = MapWord::from_forwarding_address_external_code_space(host, target);
        assert!(word.is_forwarding_address_external_code_space());
        assert_eq!(word.ptr(), 32usize << 32);
        assert_eq!(word.to_forwarding_address_external_code_space(host), target);
        let back = Tagged::<HeapObject>::from_heap_address(0xf000);
        let word_back = MapWord::from_forwarding_address_external_code_space(host, back);
        assert_eq!(word_back.to_forwarding_address_external_code_space(host), back);
    }
}
