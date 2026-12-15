//! Исполнение записей GN: присваивания, вызовы, объявление целей.

use super::*;

impl Evaluator<'_> {
    /// Исполняет список записей в заданном окружении.
    ///
    /// Вход: `stmts`; `env`; `dir` — каталог файла относительно корня;
    /// `guard` — текущее условие; `file` — имя файла для отчёта.
    /// Ошибки: вложенный файл не читается или не разбирается.
    /// Побочные эффекты: изменяет `env`, пополняет граф.
    pub(super) fn exec_stmts(
        &mut self,
        stmts: &[Stmt],
        env: &mut Env,
        dir: &str,
        guard: &str,
        file: &str,
    ) -> Result<(), String> {
        for (index, stmt) in stmts.iter().enumerate() {
            if let Ok(filter) = std::env::var("XTASK_TRACE_TPL_STMTS") {
                let target_ok = match std::env::var("XTASK_TRACE_TPL_TARGET") {
                    Ok(target_filter) => {
                        self.target_stack.iter().any(|t| t.contains(target_filter.as_str()))
                    }
                    Err(_) => true,
                };
                if target_ok
                    && self.template_stack.last().map(|t| t == &filter).unwrap_or(false)
                {
                    let kind = match stmt {
                        Stmt::Assign(n, _, _) => format!("присваивание {n}"),
                        Stmt::Call { name, .. } => format!("вызов {name}"),
                        Stmt::If { .. } => "ветвление".to_string(),
                        Stmt::Foreach { .. } => "перебор".to_string(),
                        Stmt::Import(_) => "импорт".to_string(),
                    };
                    eprintln!("{filter}: запись {index}: {kind}");
                }
            }
            match stmt {
                Stmt::Assign(name, op, expr) => {
                    let expr =
                        &substitute_outputs(expr, &self.target_outputs, dir, env);
                    // Внутри declare_args значение по умолчанию не перекрывает
                    // уже заданное владельцем.
                    if self.declare_args > 0 && op == "=" && env.contains(name) {
                        continue;
                    }
                    let value = eval_expr(expr, env);
                    if let Some(assigned) = self.assigned_stack.last_mut() {
                        assigned.insert(name.clone());
                    }
                    let tracks = (name == "deps"
                        || name == "public_deps"
                        || name == "data_deps")
                        && !self.target_stack.is_empty();
                    // Для обычных переменных значение забирается без копии:
                    // `+=` на больших списках иначе становится квадратичным.
                    let before = if tracks { env.get(name) } else { Value::Unknown };
                    // Без копии значение забирается только из верхнего слоя:
                    // из нижнего слоя оно читается копией, иначе закрытие области
                    // стерло бы переменную внешней области.
                    let mut current = if env.has_in_top(name) {
                        env.take_top(name)
                    } else {
                        env.get(name)
                    };
                    // Стандартная переменная цели при `+=` начинается с пустого
                    // списка, если ещё нигде не задана: так GN ведёт себя для
                    // переменных цели, не загрязняя области вызова.
                    if current == Value::Unknown && op == "+=" && is_standard_target_var(name) {
                        current = Value::List(vec![]);
                    }
                    let combined = match op.as_str() {
                        "=" => value,
                        "+=" => add(current, value),
                        "-=" => sub(current, value),
                        other => {
                            self.note(file, guard, format!("неизвестный знак присваивания {other}"));
                            Value::Unknown
                        }
                    };
                    self.trace_var_from(file, guard, name, &combined, &crate::gn::labels::render(expr));
                    if tracks {
                        self.track_deps(name, &before, &combined, guard, file);
                    }
                    if let Some(rec) = self.recordings.last_mut() {
                        if env.depth() == rec.base_depth {
                            rec.vars.push((name.clone(), combined.clone()));
                        }
                    }
                    env.set(name, combined);
                }
                Stmt::Import(expr) => {
                    let path = match eval_expr(expr, env) {
                        Value::Str(s) => s,
                        _ => {
                            self.note(
                                file,
                                guard,
                                format!("import: неизвестный путь {}", render(expr)),
                            );
                            continue;
                        }
                    };
                    // Путь с // разрешается от корня, иначе от каталога файла.
                    let key = if path.starts_with("//") {
                        path.clone()
                    } else if dir.is_empty() {
                        format!("//{path}")
                    } else {
                        format!("//{dir}/{path}")
                    };
                    let Some(stmts) = self.load_import_ast(&key)? else { continue };
                    // Повторное исполнение того же файла в том же контексте
                    // заменяется точным повторением записанного итога:
                    // отпечаток контекста считается по свободным переменным.
                    let fingerprint = self.context_fingerprint(&key, &stmts, env)?;
                    let cache_key = fingerprint.map(|fp| (key.clone(), fp));
                    if let Some(cache_key) = &cache_key {
                        if let Some(effects) = self.import_effects.get(cache_key) {
                            self.import_hits += 1;
                            for (name, value) in &effects.vars {
                                env.set(name, value.clone());
                                if let Some(rec) = self.recordings.last_mut() {
                                    if env.depth() == rec.base_depth {
                                        rec.vars.push((name.clone(), value.clone()));
                                    }
                                }
                            }
                            for (name, def) in &effects.templates {
                                self.templates.insert(name.clone(), def.clone());
                                if let Some(rec) = self.recordings.last_mut() {
                                    rec.templates.push((name.clone(), def.clone()));
                                }
                            }
                            continue;
                        }
                        self.import_misses += 1;
                    } else {
                        // Контекст слишком велик для дешёвого отпечатка:
                        // честно исполняем без кэша, а не кэшируем вслепую.
                        self.import_uncached += 1;
                    }
                    let import_dir = key
                        .strip_prefix("//")
                        .and_then(|p| p.rsplit_once('/'))
                        .map(|(d, _)| d.to_string())
                        .unwrap_or_default();
                    let import_file = key.strip_prefix("//").unwrap_or(&key).to_string();
                    let recording = cache_key.is_some();
                    if recording {
                        self.recordings.push(RecordState {
                            base_depth: env.depth(),
                            vars: Vec::new(),
                            templates: Vec::new(),
                        });
                    }
                    // Текущий каталог на время импорта — каталог импортируемого
                    // файла: от него считаются относительные пути (abspath).
                    let saved_dir = env.take_top("__current_dir");
                    env.set("__current_dir", Value::Str(import_dir.clone()));
                    let exec = self.exec_stmts(&stmts, env, &import_dir, guard, &import_file);
                    env.set("__current_dir", saved_dir);
                    if recording {
                        let rec = self.recordings.pop().expect("запись добавлена выше");
                        exec?;
                        if let Some(cache_key) = cache_key.clone() {
                            self.import_effects.insert(
                                cache_key,
                                ImportEffects {
                                    vars: rec.vars.clone(),
                                    templates: rec.templates.clone(),
                                },
                            );
                        }
                        // Вложенный итог входит и в запись объемлющего импорта.
                        if let Some(parent) = self.recordings.last_mut() {
                            parent.vars.extend(rec.vars);
                            parent.templates.extend(rec.templates);
                        }
                    } else {
                        exec?;
                    }
                }
                Stmt::Foreach { var, list, body } => match eval_expr(
                    &substitute_outputs(list, &self.target_outputs, dir, env),
                    env,
                ) {
                    Value::List(items) => {
                        let saved = env.get(var);
                        for item in items {
                            env.set(var, item);
                            self.exec_stmts(body, env, dir, guard, file)?;
                        }
                        env.set(var, saved);
                    }
                    _ => self.note(file, guard, format!("foreach: неизвестный список {}", render(list))),
                },
                Stmt::If { cond, then_branch, else_branch } => {
                    let text = render(cond);
                    let cond = &substitute_outputs(cond, &self.target_outputs, dir, env);
                    let value = truthiness(&eval_expr(cond, env));
                    if let Ok(filter) = std::env::var("XTASK_TRACE_IF") {
                        if file.contains(filter.as_str()) {
                            eprintln!("{file}: if {text} => {value:?}");
                        }
                    }
                    match value {
                        Some(true) => {
                            self.exec_stmts(then_branch, env, dir, &Self::join_guard(guard, &text), file)?
                        }
                        Some(false) => {
                            if let Some(branch) = else_branch {
                                let negated = format!("!({text})");
                                self.exec_stmts(branch, env, dir, &Self::join_guard(guard, &negated), file)?;
                            }
                        }
                        None => self.note(file, guard, format!("if: неизвестное условие {text}")),
                    }
                }
                Stmt::Call { name, args, block } => {
                    self.exec_call(
                        name,
                        args,
                        block.as_deref(),
                        env,
                        &Site { dir, guard, file },
                    )?
                }
            }
        }
        Ok(())
    }

    /// Исполняет вызов с необязательным блоком.
    pub(super) fn exec_call(
        &mut self,
        name: &str,
        args: &[crate::gn::parser::Expr],
        block: Option<&[Stmt]>,
        env: &mut Env,
        site: &Site<'_>,
    ) -> Result<(), String> {
        let (dir, guard, file) = (site.dir, site.guard, site.file);
        if name == "set_defaults" {
            // Значения по умолчанию для последующих целей указанного вида.
            if let (Some(arg), Some(block)) = (args.first(), block) {
                if let Value::Str(kind) = eval_expr(arg, env) {
                    self.defaults.insert(kind, block.to_vec());
                } else {
                    self.note(file, guard, "set_defaults: вид цели не строка".to_string());
                }
            }
            return Ok(());
        }
        if name == "toolchain" {
            // Объявление новой цепочки инструментов: её окружение - текущее
            // плюс переопределения из toolchain_args.
            if let Some(arg) = args.first() {
                let toolchain_name = match eval_expr(arg, env) {
                    Value::Str(s) => s,
                    other => {
                        self.note(
                            file,
                            guard,
                            format!("toolchain: имя неизвестно ({other:?})"),
                        );
                        return Ok(());
                    }
                };
                let toolchain_label = format!("//{dir}:{toolchain_name}");
                let mut tenv = env.clone();
                tenv.set("current_toolchain", Value::Str(toolchain_label.clone()));
                if let Some(block) = block {
                    let mut scope = tenv.clone();
                    scope.push_scope();
                    self.exec_stmts(block, &mut scope, dir, guard, file)?;
                    if let Value::Scope(fields) = scope.get("toolchain_args") {
                        for (key, value) in fields {
                            tenv.set(&key, value);
                        }
                    }
                    // У самой цели цепочки инструментов тоже есть зависимости
                    // (например, libc++): они записываются рёбрами её метки.
                    for list_name in ["deps", "public_deps"] {
                        if let Value::List(items) = scope.get(list_name) {
                            for item in items {
                                if let Value::Str(s) = item {
                                    self.declared_deps
                                        .entry(toolchain_label.clone())
                                        .or_default()
                                        .push((s, guard.to_string()));
                                }
                            }
                        }
                    }
                    tenv.set("current_toolchain", Value::Str(toolchain_label.clone()));
                }
                self.contexts.entry(toolchain_label).or_insert(tenv);
            }
            return Ok(());
        }
        if name == "forward_variables_from" {
            // Встроенная функция GN: переносит переменные области (обычно invoker)
            // в текущую. Списо�� "*" переносит всё, кроме перечисленного третьим
            // доводом; список имён переносит только их.
            if let Some(scope_expr) = args.first() {
                let mut include_all = false;
                let mut names: Vec<String> = Vec::new();
                let mut exclude: Vec<String> = Vec::new();
                for (index, arg) in args.iter().enumerate().skip(1) {
                    match eval_expr(arg, env) {
                        Value::Str(s) if s == "*" => include_all = true,
                        Value::List(items) => {
                            let list: Vec<String> = items
                                .into_iter()
                                .filter_map(|v| if let Value::Str(s) = v { Some(s) } else { None })
                                .collect();
                            if index == 1 {
                                names.extend(list);
                            } else {
                                exclude.extend(list);
                            }
                        }
                        _ => {}
                    }
                }
                // Источник: область со своими полями либо плоские ключи
                // `имя.поле` только из слоя этого invoker (без протекания
                // invoker внешних шаблонов через нижние слои).
                let source: BTreeMap<String, Value> = match eval_expr(scope_expr, env) {
                    Value::Scope(fields) => fields,
                    _ => match scope_expr {
                        Expr::Ident(scope_name) if scope_name == "invoker" => {
                            match self.invoker_depths.last() {
                                Some(idx) => env.with_prefix_in_layer("invoker.", *idx),
                                None => env.with_prefix("invoker."),
                            }
                        }
                        Expr::Ident(scope_name) => {
                            env.with_prefix_nearest(&format!("{scope_name}."))
                        }
                        _ => BTreeMap::new(),
                    },
                };
                for (key, value) in source {
                    if exclude.contains(&key) {
                        continue;
                    }
                    if include_all || names.contains(&key) {
                        self.trace_var(file, guard, &key, &value);
                        if key == "deps" || key == "public_deps" || key == "data_deps" {
                            // Сравниваем только с верхним слоем: значение из
                            // объемлющей области вызова ещё не записано рёбрами
                            // этой цели.
                            let before = if env.has_in_top(&key) {
                                env.get(&key)
                            } else {
                                Value::List(vec![])
                            };
                            self.track_deps(&key, &before, &value, guard, file);
                        }
                        env.set(&key, value.clone());
                        // Перенесённая переменная становится частью блока
                        // вызова: вложенный шаблон видит её в своём invoker.
                        if let Some(assigned) = self.assigned_stack.last_mut() {
                            assigned.insert(key);
                        }
                    }
                }
            }
            return Ok(());
        }
        if name == "declare_args" {
            // В GN declare_args задаёт переменные окружающей области, а не своей.
            if let Some(block) = block {
                self.declare_args += 1;
                let exec = self.exec_stmts(block, env, dir, guard, file);
                self.declare_args -= 1;
                exec?;
            }
            return Ok(());
        }
        if name == "template" {
            // Имя шаблона может быть переменной: BUILDCONFIG объявляет
            // source_set и static_library через foreach и template(_target_type).
            match args.first().map(|arg| eval_expr(arg, env)) {
                Some(Value::Str(template_name)) => {
                    if let Some(body) = block {
                        if std::env::var("XTASK_TRACE_TEMPLATES").is_ok() {
                            let last = body
                                .last()
                                .map(|s| format!("{s:?}"))
                                .unwrap_or_default();
                            let last: String = last.chars().take(160).collect();
                            eprintln!(
                                "шаблон {template_name} из {file}: записей {}, последняя: {last}",
                                body.len()
                            );
                        }
                        // Замыкание GN: свободные переменные тела берут
                        // значения на момент объявления шаблона. Служебные
                        // имена вызова не захватываются.
                        let captured: BTreeMap<String, Value> = free_vars(body)
                            .into_iter()
                            .filter(|n| {
                                !matches!(
                                    n.as_str(),
                                    "target_name"
                                        | "deps"
                                        | "public_deps"
                                        | "configs"
                                        | "invoker"
                                        | "current_toolchain"
                                        | "target_gen_dir"
                                        | "target_out_dir"
                                ) && !n.starts_with("invoker.")
                                    && !n.starts_with("__")
                            })
                            .filter_map(|n| env.get_ref(&n).map(|v| (n.clone(), v.clone())))
                            .collect();
                        let def: TemplateDef = std::rc::Rc::new((body.to_vec(), captured));
                        self.templates.insert(template_name.clone(), def.clone());
                        if let Some(rec) = self.recordings.last_mut() {
                            rec.templates.push((template_name, def));
                        }
                    }
                }
                _ => self.note(file, guard, "template без имени".to_string()),
            }
            return Ok(());
        }
        if let Some(def) = self.templates.get(name).cloned() {
            let body: &[Stmt] = &def.0;
            let captured: &BTreeMap<String, Value> = &def.1;
            if std::env::var("XTASK_TRACE_TEMPLATES").is_ok() {
                let target = match args.first() {
                    Some(a) => format!("{:?}", eval_expr(a, env)),
                    None => "без имени".to_string(),
                };
                eprintln!("вызов шаблона {name} -> {target} из {file}");
            }
            self.template_stack.push(name.to_string());
            let saved_instance = self.instance_name.clone();
            // Имя экземпляра нужно знать ДО исполнения блока вызова, чтобы
            // трассировка видела и его присваивания.
            let target = match args.first() {
                Some(a) => match eval_expr(a, env) {
                    Value::Str(s) => s,
                    _ => name.to_string(),
                },
                None => name.to_string(),
            };
            self.instance_name = Some(target.clone());
            // Область вызова: записи блока, затем область тела шаблона.
            // Как и в GN, у блока вызова уже есть переменные цели: без них
            // `deps += ...` или `configs += ...` в блоке вызова теряются.
            env.push_scope();
            env.set("deps", Value::List(vec![]));
            env.set("public_deps", Value::List(vec![]));
            match env.get("default_compiler_configs") {
                Value::List(items) => env.set("configs", Value::List(items)),
                _ => env.set("configs", Value::List(vec![])),
            }
            self.assigned_stack.push(BTreeSet::new());
            if let Some(block) = block {
                self.exec_stmts(block, env, dir, guard, file)?;
            }
            let assigned = self.assigned_stack.pop().unwrap_or_default();
            // invoker содержит только то, что блок вызова присвоил сам:
            // стандартные переменные цели в него не попадают.
            let invoker_vars: BTreeMap<String, Value> = assigned
                .iter()
                .filter_map(|name| env.vars().get(name).cloned().map(|v| (name.clone(), v)))
                .collect();
            // Слой замыкания под телом: значения объявления главнее
            // переменных вызывающего файла, прочее даёт вызывающий слой ниже.
            env.push_scope();
            for (key, value) in captured.iter() {
                env.set(key, value.clone());
            }
            env.push_scope();
            // Слой invoker этого вызова: forward_variables_from(invoker, ...)
            // читает только его, без протекания invoker внешних шаблонов.
            self.invoker_depths.push(env.depth() - 1);
            env.set("target_name", Value::Str(target));
            for (key, value) in invoker_vars {
                let name = format!("invoker.{key}");
                self.trace_var(file, guard, &name, &value);
                env.set(&name, value);
            }
            let exec = match self.defaults.get(name).cloned() {
                Some(defaults) => self
                    .exec_stmts(&defaults, env, dir, guard, file)
                    .and_then(|()| self.exec_stmts(body, env, dir, guard, file)),
                None => self.exec_stmts(body, env, dir, guard, file),
            };
            env.pop_scope();
            env.pop_scope();
            env.pop_scope();
            self.invoker_depths.pop();
            self.template_stack.pop();
            self.instance_name = saved_instance;
            exec?;
            return Ok(());
        }
        if name == "target" {
            // Динамический вид цели: target(вид, имя) { ... }.
            let kind = args.first().map(|a| eval_expr(a, env)).unwrap_or(Value::Unknown);
            let target = args.get(1).map(|a| eval_expr(a, env)).unwrap_or(Value::Unknown);
            return match (kind, target) {
                (Value::Str(kind), Value::Str(target)) => {
                    // Как в GN, target(вид, имя) вызывает шаблон с именем вида,
                    // если он виден; внутри самого этого шаблона вид означает
                    // встроенную цель (паттерн BUILDCONFIG).
                    let in_same_template =
                        self.template_stack.iter().any(|t| t == &kind);
                    if !in_same_template && self.templates.contains_key(&kind) {
                        let synthetic = [Expr::Str(target)];
                        self.exec_call(&kind, &synthetic, block, env, site)
                    } else {
                        self.exec_target(&kind, &target, block, env, site)
                    }
                }
                (kind, target) => {
                    self.note(
                        file,
                        guard,
                        format!("target(): вид {kind:?} или имя {target:?} неизвестны"),
                    );
                    Ok(())
                }
            };
        }
        if TARGET_KINDS.contains(&name) {
            let target = match args.first() {
                Some(a) => match eval_expr(a, env) {
                    Value::Str(s) => s,
                    other => {
                        self.note(file, guard, format!("цель {name}: имя не строка ({other:?})"));
                        return Ok(());
                    }
                },
                None => {
                    self.note(file, guard, format!("цель {name} без имени"));
                    return Ok(());
                }
            };
            return self.exec_target(name, &target, block, env, site);
        }
        // Неизвестный вызов с блоком: исполняется в отдежном окружении, а
        // объявленные внутри зависимости записываются как неизвестное место,
        // чтобы они не потерялись молча.
        if let Some(block) = block {
            if mentions_deps(block) {
                self.note(file, guard, format!("неизвестный вызов с зависимостями: {name}"));
            }
            env.push_scope();
            let exec = self.exec_stmts(block, env, dir, guard, file);
            env.pop_scope();
            exec?;
        }
        Ok(())
    }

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
