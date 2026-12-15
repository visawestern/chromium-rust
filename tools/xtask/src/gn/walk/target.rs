//! Объявление целей и сбор их зависимостей.

use super::*;

impl Evaluator<'_> {
    /// Объявляет цель и собирает её зависимости.
    ///
    /// Вход: `target` — имя цели; `block`; `env`; `site`.
    /// Выход: успех после записи цели и её рёбер.
    /// Ошибки: вложенный файл не читается или не разбирается.
    /// Побочные эффекты: пополняет граф.
    pub(super) fn exec_target(
        &mut self,
        kind: &str,
        target: &str,
        block: Option<&[Stmt]>,
        env: &mut Env,
        site: &Site<'_>,
    ) -> Result<(), String> {
        let (dir, file) = (site.dir, site.file);
        let label = self.format_label(&format!("//{dir}:{target}"), &self.current_toolchain);
        if !self.prepass {
            self.targets.insert(label.clone());
        }
        if let Ok(filter) = std::env::var("XTASK_TRACE_TARGETS") {
            if label.contains(filter.as_str()) {
                eprintln!("объявлена цель {label}");
            }
        }
        self.targets.insert(label.clone());
        self.target_kinds.insert(label.clone(), kind.to_string());
        env.push_scope();
        env.set("deps", Value::List(vec![]));
        env.set("public_deps", Value::List(vec![]));
        // Как в GN, у цели уже есть начальные настройки от цепочки инструментов:
        // без них `configs -= ...` делает список неизвестным.
        let defaults_name = match kind {
            "executable" => "default_executable_configs",
            "shared_library" => "default_shared_library_configs",
            "component" => "default_component_configs",
            _ => "default_compiler_configs",
        };
        if let Value::List(items) = env.get(defaults_name) {
            env.set("configs", Value::List(items));
        }
        self.target_stack.push(label.clone());
        let defaults = self.defaults.get(kind).cloned().unwrap_or_default();
        let exec = self
            .exec_stmts(&defaults, env, dir, site.guard, file)
            .and_then(|()| match block {
                Some(block) => self.exec_stmts(block, env, dir, site.guard, file),
                None => Ok(()),
            });
        // Выходы читаются до закрытия области цели: после закрытия их уже нет.
        let outputs_value = env.get("outputs");
        self.target_stack.pop();
        env.pop_scope();
        exec?;
        if let Value::List(items) = outputs_value {
            let outputs: Vec<String> = items
                .into_iter()
                .filter_map(|v| if let Value::Str(s) = v { Some(s) } else { None })
                .collect();
            if !outputs.is_empty() {
                self.target_outputs.insert(label.clone(), outputs);
            }
        }
        if self.prepass {
            self.dep_items.remove(&label);
            return Ok(());
        }
        if std::env::var("XTASK_TRACE_NEEDED").is_ok() && label.contains("platform:platform") {
            eprintln!(
                "конец цели {label}: в записях {}",
                self.dep_items.get(&label).map(|v| v.len()).unwrap_or(0)
            );
        }
        if let Some(items) = self.dep_items.remove(&label) {
            // Цель объявлена, но нужной ещё не стала: зависимости хранятся и
            // раскрываются, когда на цель действительно сошлётся граф.
            self.declared_deps.entry(label).or_default().extend(items);
        }
        Ok(())
    }
}

