//! Значения выражений GN и послойное окружение вычисления.

use std::collections::BTreeMap;
use std::rc::Rc;

/// Значение выражения GN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Str(String),
    List(Vec<Value>),
    /// Область значений: именованные поля.
    Scope(BTreeMap<String, Value>),
    Unknown,
}

/// Записывает значение в поле области по цепочке имён полей.
///
/// Вход: `value` — значение области; `parts` — имена полей по порядку;
/// `new` — новое значение.
/// Выход: нет. Побочные эффекты: изменяет `value`, если оно область;
/// отсутствующие промежуточные поля не создаются.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn scope_set_field(value: &mut Value, parts: &[&str], new: Value) {
    if parts.is_empty() {
        *value = new;
        return;
    }
    if let Value::Scope(fields) = value {
        if parts.len() == 1 {
            fields.insert(parts[0].to_string(), new);
        } else if let Some(child) = fields.get_mut(parts[0]) {
            scope_set_field(child, &parts[1..], new);
        }
    }
}

/// Читает значение поля области по цепочке имён полей.
///
/// Вход: `value`; `parts` — имена полей по порядку.
/// Выход: значение поля либо [`Value::Unknown`], если поля нет.
/// Зависимости: нет. Побочные эффекты: нет.
pub fn scope_get_field(value: &Value, parts: &[&str]) -> Value {
    let mut cur = value;
    for part in parts {
        match cur {
            Value::Scope(fields) => match fields.get(*part) {
                Some(next) => cur = next,
                None => return Value::Unknown,
            },
            _ => return Value::Unknown,
        }
    }
    cur.clone()
}

/// Окружение вычисления: слои значений переменных.
///
/// Чтение идёт от верхнего слоя к нижнему, запись всегда в верхний.
/// Открытие слоя не копирует значения: это и есть причина, по которой
/// большие списки исходников не копируются на каждом вызове шаблона.
#[derive(Debug, Clone, Default)]
pub struct Env {
    // Слои разделяются через Rc: клонирование окружения дёшево, а запись
    // в верхний слой при общем владении копирует только этот слой.
    layers: Vec<Rc<BTreeMap<String, Value>>>,
}

impl Env {
    /// Пустое окружение с одним слоем.
    pub fn new() -> Self {
        Env { layers: vec![Rc::new(BTreeMap::new())] }
    }

    /// Окружение из готовых значений.
    pub fn from_pairs(pairs: impl IntoIterator<Item = (String, Value)>) -> Self {
        let mut env = Env::new();
        for (k, v) in pairs {
            env.set(&k, v);
        }
        env
    }

    /// Значение переменной либо [`Value::Unknown`]: поиск от верхнего слоя.
    pub fn get(&self, name: &str) -> Value {
        self.get_ref(name).cloned().unwrap_or(Value::Unknown)
    }

    /// Ссылка на значение переменной без копирования.
    pub fn get_ref(&self, name: &str) -> Option<&Value> {
        for layer in self.layers.iter().rev() {
            if let Some(value) = layer.get(name) {
                return Some(value);
            }
        }
        None
    }

    /// Забирает значение из ВЕРХНЕГО слоя без копирования.
    ///
    /// Вход: `name`.
    /// Выход: значение либо [`Value::Unknown`], если в верхнем слое его нет;
    /// нижележащие слои не изменяются.
    /// Зависимости: нет. Побочные эффекты: изменяет верхний слой.
    pub fn take_top(&mut self, name: &str) -> Value {
        self.layers
            .last_mut()
            .and_then(|layer| Rc::make_mut(layer).remove(name))
            .unwrap_or(Value::Unknown)
    }

    /// Есть ли переменная в верхнем слое.
    pub fn has_in_top(&self, name: &str) -> bool {
        self.layers.last().map(|l| l.contains_key(name)).unwrap_or(false)
    }

    /// Есть ли переменная в любом слое.
    pub fn contains(&self, name: &str) -> bool {
        self.layers.iter().any(|l| l.contains_key(name))
    }

    /// Записывает переменную в верхний слой.
    pub fn set(&mut self, name: &str, value: Value) {
        if let Some(layer) = self.layers.last_mut() {
            Rc::make_mut(layer).insert(name.to_string(), value);
        }
    }

    /// Значения верхнего слоя: то, что записано в текущей области.
    /// Копирует найденные значения с заданным началом имени из всех слоёв.
    ///
    /// Вход: `prefix` — начало имени, например `invoker.`.
    /// Выход: карта `<имя без начала -> значение>`; верхние слои главнее.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn with_prefix(&self, prefix: &str) -> BTreeMap<String, Value> {
        let mut found = BTreeMap::new();
        for layer in &self.layers {
            for (key, value) in layer.iter() {
                if let Some(rest) = key.strip_prefix(prefix) {
                    found.insert(rest.to_string(), value.clone());
                }
            }
        }
        found
    }

    /// Значения с началом имени из одного указанного слоя.
    ///
    /// Вход: `prefix`; `layer` — индекс слоя снизу.
    /// Выход: карта `<имя без начала -> значение>` только из этого слоя.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn with_prefix_in_layer(&self, prefix: &str, layer: usize) -> BTreeMap<String, Value> {
        let mut found = BTreeMap::new();
        if let Some(layer_map) = self.layers.get(layer) {
            for (key, value) in layer_map.iter() {
                if let Some(rest) = key.strip_prefix(prefix) {
                    found.insert(rest.to_string(), value.clone());
                }
            }
        }
        found
    }

    /// Значения с началом имени из ближайшего верхнего слоя, где они есть.
    ///
    /// Вход: `prefix`.
    /// Выход: карта `<имя без начала -> значение>` из одного верхнего слоя.
    /// Зависимости: нет. Побочные эффекты: нет.
    pub fn with_prefix_nearest(&self, prefix: &str) -> BTreeMap<String, Value> {
        for layer in self.layers.iter().rev() {
            if layer.keys().any(|k| k.starts_with(prefix)) {
                let mut found = BTreeMap::new();
                for (key, value) in layer.iter() {
                    if let Some(rest) = key.strip_prefix(prefix) {
                        found.insert(rest.to_string(), value.clone());
                    }
                }
                return found;
            }
        }
        BTreeMap::new()
    }

    /// Значения верхнего слоя окружения для проверок.
    pub fn vars(&self) -> &BTreeMap<String, Value> {
        self.layers.last().expect("у окружения всегда есть слой")
    }


    /// Число слоёв окружения.
    pub fn depth(&self) -> usize {
        self.layers.len()
    }

    /// Открывает новый слой без копирования значений.
    pub fn push_scope(&mut self) {
        self.layers.push(Rc::new(BTreeMap::new()));
    }

    /// Закрывает верхний слой; последний слой не закрывается.
    pub fn pop_scope(&mut self) {
        if self.layers.len() > 1 {
            self.layers.pop();
        }
    }
}

