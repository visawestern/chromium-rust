//! Инициализация окружений и загрузка графа от якорной цели.

use super::*;

impl Evaluator<'_> {
    /// Загружает граф от корневой цели: файл цели, затем по требованию все
    /// файлы, на которые ссылаются зависимости.
    ///
    /// Вход: `anchor` — метка корневой цели; `args` — настройки сборки.
    /// Ошибки: у цели нет файла или файл не разбирается.
    /// Побочные эффекты: пополняет граф.
    pub fn load_from_anchor(&mut self, anchor: &str, args: &Env) -> Result<(), String> {
        // Как и GN, сначала исполняем главный строительный конфиг и
        // сгенерированную конфигурацию получения: они задают глобальные
        // значения (например, build_with_chromium) до всех целей.
        let mut base = args.clone();
        // Корневые каталоги генерации: первый каталог сборки проекта.
        for (name, value) in [
            ("root_build_dir", "//out/ref"),
            ("root_out_dir", "//out/ref"),
            ("root_gen_dir", "//out/ref/gen"),
        ] {
            if !base.contains(name) {
                base.set(name, Value::Str(value.to_string()));
            }
        }
        self.exec_dotfile_defaults(&mut base)?;
        self.exec_gn_file(&mut base, "build/config/gclient_args.gni")?;
        self.exec_buildconfig(&mut base)?;
        // Шаблоны BUILDCONFIG видны в каждом файле; дальше области файлов
        // изолированы (как в GN, где импорт определяет видимость шаблона).
        self.base_templates = self.templates.clone();
        let default_toolchain = match base.get("default_toolchain") {
            Value::Str(s) => s,
            _ => "//build/toolchain/mac:clang_x64".to_string(),
        };
        self.default_toolchain = default_toolchain.clone();
        self.contexts.insert(default_toolchain.clone(), base.clone());
        let mut queue: Vec<(String, String)> = vec![(anchor.to_string(), default_toolchain)];
        let started = std::time::Instant::now();
        let limit: Option<u64> = std::env::var("XTASK_LIMIT_SECS")
            .ok()
            .and_then(|v| v.parse().ok());
        while let Some((label, toolchain)) = queue.pop() {
            // Зависимости самой цепочки инструментов входят в граф, как в GN.
            if self.queued_toolchains.insert(toolchain.clone()) {
                queue.push((toolchain.clone(), self.default_toolchain.clone()));
            }
            if let Some(limit) = limit {
                if started.elapsed().as_secs() >= limit {
                    eprintln!(
                        "предел времени {limit} с: загружено каталогов {}, попаданий кэша {}, исполнений {}, без кэша {}, очередь {}",
                        self.loaded_dirs.len(),
                        self.import_hits,
                        self.import_misses,
                        self.import_uncached,
                        queue.len()
                    );
                    break;
                }
            }
            let full_label = self.format_label(&label, &toolchain);
            self.needed.insert(full_label.clone());
            let dir = label_dir(&label).to_string();
            if self.loaded_dirs.contains(&(dir.clone(), toolchain.clone())) {
                // Файл уже разобран: раскрываем записанные зависимости цели.
                if std::env::var("XTASK_TRACE_NEEDED").is_ok() && full_label.contains("platform:platform") {
                eprintln!(
                    "раскрытие {full_label}: записано {}",
                    self.declared_deps.get(&full_label).map(|v| v.len()).unwrap_or(0)
                );
            }
            if let Some(items) = self.declared_deps.remove(&full_label) {
                    for (item, item_guard, item_kind) in items {
                        let (to, explicit) = split_toolchain(&item);
                        let to = resolve_label(&dir, to);
                        let next_tc = explicit
                            .map(str::to_string)
                            .unwrap_or_else(|| toolchain.clone());
                        queue.push((to.clone(), next_tc.clone()));
                        self.edges.insert((
                            full_label.clone(),
                            item_guard,
                            self.format_label(&to, &next_tc),
                            item_kind,
                        ));
                    }
                }
                continue;
            }
            let file = if dir.is_empty() {
                self.root.join("BUILD.gn")
            } else {
                self.root.join(&dir).join("BUILD.gn")
            };
            if !file.exists() {
                self.note(
                    &format!("{dir}/BUILD.gn"),
                    "",
                    format!("нет файла BUILD.gn для метки {label}"),
                );
                self.loaded_dirs.insert((dir, toolchain));
                continue;
            }
            let started_file = std::time::Instant::now();
            // Файл цепочки инструментов объявляет её; если цепочка ещё не
            // известна, сначала загружаем её файл в контексте по умолчанию.
            if !self.contexts.contains_key(&toolchain) {
                let tc_dir = label_dir(&toolchain).to_string();
                let tc_file = self.root.join(&tc_dir).join("BUILD.gn");
                if tc_file.exists()
                    && !self
                        .loaded_dirs
                        .contains(&(tc_dir.clone(), self.default_toolchain.clone()))
                {
                    let base_context = self
                        .contexts
                        .get(&self.default_toolchain)
                        .cloned()
                        .unwrap_or_else(Env::new);
                    self.current_toolchain = self.default_toolchain.clone();
                    self.eval_build_file(&tc_file, &base_context)?;
                }
            }
            let context = self
                .contexts
                .get(&toolchain)
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "нет окружения цепочки {toolchain}; известны: {:?}",
                        self.contexts.keys().collect::<Vec<_>>()
                    )
                })?;
            self.current_toolchain = toolchain.clone();
            self.eval_build_file(&file, &context)?;
            let spent = started_file.elapsed();
            if spent.as_secs() >= 2 {
                eprintln!("медленный файл {dir}: {spent:?}");
            }
            if std::env::var("XTASK_TRACE_NEEDED").is_ok() && full_label.contains("platform:platform") {
                eprintln!(
                    "после загрузки {full_label}: записано {}",
                    self.declared_deps.get(&full_label).map(|v| v.len()).unwrap_or(0)
                );
            }
            if let Some(items) = self.declared_deps.remove(&full_label) {
                for (item, item_guard, item_kind) in items {
                    let (to, explicit) = split_toolchain(&item);
                    let to = resolve_label(&dir, to);
                    let next_tc = explicit
                        .map(str::to_string)
                        .unwrap_or_else(|| toolchain.clone());
                    queue.push((to.clone(), next_tc.clone()));
                    self.edges.insert((
                        full_label.clone(),
                        item_guard,
                        self.format_label(&to, &next_tc),
                        item_kind,
                    ));
                }
            }
        }
        Ok(())
    }

/// Записывает метку в формате GN: без цепочки для цепочки по умолчанию.
    pub(super) fn format_label(&self, label: &str, toolchain: &str) -> String {
        if toolchain == self.default_toolchain {
            label.to_string()
        } else {
            format!("{label}({toolchain})")
        }
    }

    /// Применяет `default_args` из корневого файла `.gn` к базовому окружению.
    ///
    /// Как в GN, значения `default_args` главнее умолчаний `declare_args`,
    /// но ниже явных аргументов сборки; в нашем реестре аргументов
    /// (`registry/gn-args-mac.tsv`) ключи `default_args` отсутствуют как
    /// явные аргументы, поэтому они записываются поверх базового слоя.
    /// Неизвестные значения не записываются и отмечаются в отчёте.
    ///
    /// Вход: `env` — базовое окружение.
    /// Ошибки: файл `.gn` не читается или не разбирается.
    /// Побочные эффекты: изменяет `env`.
    fn exec_dotfile_defaults(&mut self, env: &mut Env) -> Result<(), String> {
        let path = self.root.join(".gn");
        if !path.exists() {
            return Ok(());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("не читается {}: {e}", path.display()))?;
        let stmts = parse_file(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        for stmt in &stmts {
            if let Stmt::Assign(name, op, expr) = stmt {
                if name == "default_args" && op == "=" {
                    match eval_expr(expr, env) {
                        Value::Scope(fields) => {
                            for (key, value) in fields {
                                if value == Value::Unknown {
                                    self.note(
                                        ".gn",
                                        "",
                                        format!("default_args: значение {key} неизвестно"),
                                    );
                                } else {
                                    env.set(&key, value);
                                }
                            }
                        }
                        other => {
                            self.note(
                                ".gn",
                                "",
                                format!("default_args: не область ({other:?})"),
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Исполняет `//build/config/BUILDCONFIG.gn`, если он есть в дереве.
    ///
    /// Вход: `env` — базовое окружение, пополняется значениями конфига.
    /// Ошибки: файл не читается или не разбирается.
    /// Побочные эффекты: изменяет `env`, пополняет определения шаблонов.
    fn exec_gn_file(&mut self, env: &mut Env, rel: &str) -> Result<(), String> {
        let path = self.root.join(rel);
        if !path.exists() || std::env::var("XTASK_NO_BUILDCONFIG").is_ok() {
            return Ok(());
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("не читается {}: {e}", path.display()))?;
        let stmts = parse_file(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        self.files_parsed += 1;
        let dir = rel.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
        let saved_dir = env.take_top("__current_dir");
        env.set("__current_dir", Value::Str(dir.clone()));
        let result = self.exec_stmts(&stmts, env, &dir, "", rel);
        env.set("__current_dir", saved_dir);
        result
    }

    /// Исполняет главный строительный конфиг GN в окружении эталона.
    fn exec_buildconfig(&mut self, env: &mut Env) -> Result<(), String> {
        let path = self.root.join("build/config/BUILDCONFIG.gn");
        if !path.exists() || std::env::var("XTASK_NO_BUILDCONFIG").is_ok() {
            return Ok(());
        }
        let before = env.vars().clone();
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("не читается {}: {e}", path.display()))?;
        let stmts = parse_file(&text)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        self.files_parsed += 1;
        let saved_dir = env.take_top("__current_dir");
        env.set("__current_dir", Value::Str("build/config".into()));
        let exec = self.exec_stmts(
            &stmts,
            env,
            "build/config",
            "",
            "build/config/BUILDCONFIG.gn",
        );
        env.set("__current_dir", saved_dir);
        if std::env::var("XTASK_TRACE_BUILDCONFIG").is_ok() {
            for (key, value) in env.vars() {
                if before.get(key) != Some(value) {
                    eprintln!(
                        "BUILDCONFIG {key}: {:?} -> {:?}",
                        before.get(key),
                        value
                    );
                }
            }
        }
        exec
    }
}

