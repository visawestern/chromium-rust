//! `Object::CreateListFromArrayLike` проверки типов элементов
//! (objects.cc) и маршрут `KeyAccumulator::CollectOwnJSProxyKeys`
//! (keys.cc) эталона R0.
//!
//! Вход: тип элементов, признак Name, результат ToUint32 длины и
//! признаки revoked/undefined-ловушки proxy.
//! Выход: решение по элементу, валидность длины и маршрут ловушки.
//! Зависимости: kMaxLength FixedArray порта.
//! Побочные эффекты: нет.
//! Безопасности: unsafe нет.


use super::fixed_array_new::K_FIXED_ARRAY_MAX_LENGTH;

/// Тип допустимых элементов списка (ElementTypes эталона).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementTypes {
    /// Любые элементы.
    All = 0,
    /// Только строки и символы (Name).
    StringAndSymbol = 1,
}

impl ElementTypes {
    /// Числовое значение.
    pub const fn value(self) -> i32 {
        self as i32
    }
}

/// Решение по элементу при построении списка.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListElementOutcome {
    /// Принять как есть.
    Accept,
    /// Принять с интернированием имени (InternalizeName фабрики вызывающего).
    AcceptAndInternalize,
    /// TypeError NotPropertyName.
    ThrowNotPropertyName,
}

/// Решение по элементу: kAll принимает всё; kStringAndSymbol требует Name
/// и интернирует его.
pub const fn list_element_outcome_of(element_types: ElementTypes, is_name: bool) -> ListElementOutcome {
    match element_types {
        ElementTypes::All => ListElementOutcome::Accept,
        ElementTypes::StringAndSymbol => {
            if is_name {
                ListElementOutcome::AcceptAndInternalize
            } else {
                ListElementOutcome::ThrowNotPropertyName
            }
        }
    }
}

/// Валидна ли длина array-like: ToUint32 успешен и не больше kMaxLength
/// (иначе RangeError InvalidArrayLength оригинала).
pub const fn array_like_length_valid_of(to_uint32_length: Option<u32>) -> bool {
    match to_uint32_length {
        Some(length) => length <= K_FIXED_ARRAY_MAX_LENGTH,
        None => false,
    }
}

/// Маршрут CollectOwnJSProxyKeys эталона.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnProxyKeysRoute {
    /// Proxy revoked: TypeError.
    RevokedError,
    /// Ловушка undefined: CollectOwnJSProxyTargetKeys.
    TargetKeys,
    /// Вызов ловушки ownKeys и обработка результата.
    CallTrap,
}

/// Маршрут: revoked проверяется первым, затем отсутствие ловушки
/// уходит в сбор ключей цели, иначе вызов ловушки.
pub const fn own_proxy_keys_route_of(is_revoked: bool, trap_is_undefined: bool) -> OwnProxyKeysRoute {
    if is_revoked {
        OwnProxyKeysRoute::RevokedError
    } else if trap_is_undefined {
        OwnProxyKeysRoute::TargetKeys
    } else {
        OwnProxyKeysRoute::CallTrap
    }
}

#[cfg(test)]
mod tests {
    use super::super::array_like::*;
    use super::super::fixed_array_new::K_FIXED_ARRAY_MAX_LENGTH;

    /// Проверяет значения типов элементов.
    #[test]
    fn element_types_values() {
        assert_eq!(ElementTypes::All.value(), 0);
        assert_eq!(ElementTypes::StringAndSymbol.value(), 1);
    }

    /// Проверяет решение по элементу списка.
    #[test]
    fn list_element_outcomes() {
        assert_eq!(
            list_element_outcome_of(ElementTypes::All, false),
            ListElementOutcome::Accept
        );
        assert_eq!(
            list_element_outcome_of(ElementTypes::All, true),
            ListElementOutcome::Accept
        );
        assert_eq!(
            list_element_outcome_of(ElementTypes::StringAndSymbol, true),
            ListElementOutcome::AcceptAndInternalize
        );
        assert_eq!(
            list_element_outcome_of(ElementTypes::StringAndSymbol, false),
            ListElementOutcome::ThrowNotPropertyName
        );
    }

    /// Проверяет границы длины array-like.
    #[test]
    fn length_bounds() {
        assert!(array_like_length_valid_of(Some(0)));
        assert!(array_like_length_valid_of(Some(K_FIXED_ARRAY_MAX_LENGTH)));
        assert!(!array_like_length_valid_of(Some(K_FIXED_ARRAY_MAX_LENGTH + 1)));
        assert!(!array_like_length_valid_of(None));
    }

    /// Проверяет маршрут CollectOwnJSProxyKeys.
    #[test]
    fn own_proxy_keys_routes() {
        assert_eq!(own_proxy_keys_route_of(true, false), OwnProxyKeysRoute::RevokedError);
        assert_eq!(own_proxy_keys_route_of(true, true), OwnProxyKeysRoute::RevokedError);
        assert_eq!(own_proxy_keys_route_of(false, true), OwnProxyKeysRoute::TargetKeys);
        assert_eq!(own_proxy_keys_route_of(false, false), OwnProxyKeysRoute::CallTrap);
    }
}
