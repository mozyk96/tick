# Tick — передача розробки наступному агенту

Це актуальне джерело завдань для **перезапущеної лінійки 1.0.0**. Не плутати її зі старими релізами 1.x–2.0.0 / RC: вони залишаються Legacy / Experimental. Мета — перший справді стабільний Tick, на якому Кирил зможе сам писати Side та LumiOS, а не залежати від ШІ для кожного рядка.

## 1. Де продовжувати

- Репозиторій: https://github.com/mozyk96/tick
- Гілка роботи: **dev/tick-1.0-stable**. Починай з її актуального HEAD, а не зі старого локального checkout чи master.
- Останній упакований SDK: 1.0.0-beta.1. Поточна розробка: beta.2, checkpoint 12. VERSION і вивід `--version` поки відповідають упакованій beta.1; не видавати проміжний source-checkpoint за встановлений реліз.
- `master` — опублікована beta.1, `linux-x86_64` — архіви SDK. Новий канал `sdk-v1-channel.txt` окремий від історичного `channel.txt`. Не перезаписувати старі релізи, теги чи архіви.
- GitHub Actions у власника не працюють. Збірки, перевірки й release packaging робити локально. Не використовувати під-агентів без прямого прохання.
- Linux x86-64 / glibc 2.34+ — reference host. У Кирила Arch Linux, Fish, Paru, Ryzen 5 5600H, GTX 1650M, KDE Wayland. Він може перевірити реальний Vulkan/Wayland на своєму ноутбуці.

```sh
git clone --branch dev/tick-1.0-stable https://github.com/mozyk96/tick.git
cd tick
sh bootstrap/bootstrap.sh --dev
export TICK_STDLIB="$PWD/stdlib"
build/tick --version
TICK="$PWD/build/tick" python3 tests/run_tests.py
```

Якщо checkout уже існує, не затирати незакомічені зміни користувача; перевірити git status і синхронізувати потрібну гілку. Не використовувати strict bootstrap для незапакованого checkpoint: старий seed і новий stage1 мають право відрізнятися, але stage1 == stage2 обов'язково.

## 2. Архітектура та принципи

- Self-hosted компілятор у `bootstrap/*.tk`: lexer, syntax_*, semantic, generics, lower_*, IR, range/ownership checks, оптимізації, прямий машинний код.
- Не переводити Tick на LLVM, C-транспіляцію, JVM чи GC. Не заміняти самодостатній компілятор обгорткою іншої мови. Мінімальні системні ABI-адаптери допустимі; FFI — явна довірена межа.
- Без unchecked арифметики та без універсального unsafe-escape. Докази діапазонів, checked conversions, лексичні позики, володіння, звільнення ресурсів і перевірені межі буферів зберігати. Новий inference не є дозволом пропустити ці перевірки.
- `stdlib/*.tk` — SDK. Glide — високорівневе UI, TLGP — низькорівнева графіка/рендеринг/віконні примітиви для тих, кому потрібен контроль. Не видаляти TLGP лише через спрощення Glide.
- Пріоритет: діагностика → CLI → узгодження мови → якість SDK → async/FFI → новий функціонал. Не роздувати список експериментальних можливостей замість доробки наявних.
- Мінімалістичний, послідовний стиль: `fn`, `let`, `mut`, `public`, `use std.foo`, `and/or/not`, `else if`, тип після `:`, іменовані аргументи `width: 1000`, без крапок з комою. `let mut` та `elif` ще сумісні. Не вводити додаткові синоніми без причини.
- Типізація — статична; інференс для локальних значень, однозначних результатів та параметрів із літеральними defaults. Не виводити тип довільного параметра з першого call site. Публічні ABI, складні/рекурсивні контракти і неоднозначність повинні залишатися явними або отримувати зрозумілу помилку.
- Нативний Linux SDK уже має готовий інсталятор, але повністю статичний незалежний тулчейн ще не готовий. Для типових native executable збірок використовується системний C linker.

## 3. Що вже зроблено в beta.2

Дивись `CHECKPOINTS.md`, `CHANGELOG.md`, `docs/SPEC.md`, `KNOWN_ISSUES.md`.
1. До 4 незалежних помилок у тілах функцій в одному check/build; свіжі lowering arenas, без часткових бінарників/кешу. Не означає повне parser recovery.
2. `tick migrate FILE.tk [--check | -o FILE]`: не перезаписує оригінал; змінює let mut/elif, зберігає рядки/коментарі.
3. Діагностика пропущеної коми, quoted named argument, неправильного backend.
4. `TICK_DIAGNOSTICS=json tick check FILE.tk`: JSON-записи stderr з code/message/path/severity і start/end (1-based line/Unicode column, 0-based UTF-8 byte). Інші CLI-повідомлення залишаються текстом, не вважати stderr цілим JSON-документом.
5. Міграція історичних pub/loop/&&/||/!/::; підтримку цих форм у parser не повернули.
6. Інференс типу результату через звичайний optional binding з else fallback, у т.ч. з блоком повернення. Typed Result/try inference досі потребує окремої роботи.
7. Інференс елементів типізованих масивів, inferred fixed literals і параметрів-масивів.
8. CLI `--diagnostics=json` / `--diagnostics=text` з пріоритетом над env, без впливу на аргументи програми.
9. Parser recovery: до 4 незалежних помилок у збалансованих деклараціях, без часткової компіляції.
10. Інференс success payload у `else error cause` для прямих викликів з явним Result<T,E>; try propagation ще потребує явного контракту.
11. TKC semantic manifest errors із точним шляхом/рядком/колонкою та підтримкою JSON mode.
12. Інференс результатів явно типізованих declared methods на concrete record receivers.

На checkpoint 5: stage1 == stage2; native suite 174 pass / 0 fail / 4 skip. На checkpoint 6 додано regression test. Дивись останній фактичний результат у CHECKPOINTS.md, а не припускай, що попередня перевірка покриває новий commit. У старому звіті 2.0.0: 93 PASS / 1 FAIL (агрегований compiler suite); пізніша регресія backend повідомлення виправлена. Старий hardware smoke пройшов на одному фізичному GTX 1650 Wayland, це не сертифікація всіх GPU.

## 4. План виконання

### Beta.2 — завершити мову й інструменти (поточний етап)
Працюй невеликими конкретними зрізами.
1. Інференс: перевір optional і Result/try, методи, індексацію, generic call results, scope/shadowing, defaults. Додай підтримку лише там, де тип однозначний; очікуваний тип і знайдений тип в E215, E_INFER з причиною і можливим виправленням. Не обіцяти arbitrary inference/поліморфізм.
2. Діагностика: parser recovery на надійних межах (declaration/block), без каскаду хибних повідомлень, структуровані labels/notes/help для IDE, коректні spans у Unicode і після async lowering. Зрозуміло пояснювати missing return, імпорти, wrong argument names, типи, checked range failure, schema TKC path + рядок/колонка; корисні suggestions лише коли є доказова підказка.
3. CLI: єдині правила options, --help, помилок і exit codes; check не створює executable; build/run/test/fmt/migrate/clean працюють передбачувано; JSON diagnostics option у CLI (вже додано в checkpoint 8); перевірити project root discovery, кеш та пакетний workflow. Не зламати існуючі скрипти; документувати міграцію.
4. Синтаксис: аудит lexer/parser/spec/examples/stdlib. Єдиний рекомендований стиль, мінімум дублювань, міграція з dry-run; не видаляти сумісні токени до перевірки власних джерел і користувацьких програм. Не вигадувати API приклади — компілювати їх.
5. Закриття beta.2: self-host fixed point, інтеграційний прогін, docs/render.py --check, базовий SDK smoke; тільки потім оновити версію, seed, контрольні суми, пакет/Setup, окремий канал релізу. Випустити справжню beta.2 після проходження gate, не просто перейменувати beta.1.

### Beta.3 — SDK та Glide
- Інвентаризація public API: типи, ownership, помилки, naming, параметри, дублікати модулів, документація, examples. Зберегти низькорівневі capability, прибрати лише підтверджені дублікати з migration.
- Glide: єдине природне high-level API для вікна, життєвого циклу, подій, canvas/координат, layout, drawing, UI controls, тексту, клавіатури, focus, clipboard, ресурсів і multiwindow; звичайний користувач не має викликати gpu.open/pump/close вручну. TLGP доступний окремо як backend. Почати від реального `std.glide.app`, не вигадувати нові сигнатури без перевірки.
- Side як реальний reference app: вікно, координатне малювання, editor/text input, Unicode, scroller, selection, file I/O; не створювати сам Side без потреби. LumiOS use cases — системні ресурси, процеси, пам'ять, GPU.
- Перевірити math/phys, collections, text/bytes, file/IO, JSON/TOML/TKC, net/crypto, sync, device/hw, archive/compression та kernel support. Виправити суперечливі contracts, cleanup, boundary cases. Не оголошувати завершеними IME, grapheme editing, DPI/IME/accessibility, складні material/mesh можливості, поки їх нема.
- Зробити локальний smoke і API fixtures; hardware regression дати Кирилу одним скриптом і одним файлом результату, якщо потрібно.

### Beta.4 — async, concurrency, FFI
- Оцінити `bootstrap/async_lower.tk`, `stdlib/task.tk`, `stdlib/sync.tk`: існують native scalar coroutine frames, lazy futures, child/join, timer, cancellation; обмеження nested suspension, managed resources crossing await, frame layout та failure propagation. Доробляти state machine, lifetime checks, cancellation cleanup і справедливе scheduling без прихованого GC. Не видавати синхронну функцію за async.
- C: існуючий extern/export "C", bind-c, cptr, explicit ABI; довести ABI layout/alignment, structs, pointers/borrowed buffers, error paths and callbacks з conformance fixtures.
- C++: надійні explicit extern "C" bridges до класів/RAII/exception containment, opaque handles та generated wrappers за необхідності. Не обіцяти універсальний ABI для всіх compiler vendors.
- Rust: C ABI bridges, #[repr(C)], extern "C" і ownership, panic не перетинає FFI; Rust-native ABI нестабільний. Покрити виклики в обох напрямах. Документувати trusted boundary, без generic unsafe.
- Thread safety, atomics, cancellation і race-free API; тести позитивних реалізацій і відхилення неправильних loan/lifetime.

### Beta.5 — незалежний тулчейн
- Власний лінкер: спочатку ELF x86-64 relocations/symbol resolution, sections/layout, entry point, статичні об'єкти/архіви і коректні diagnostics. Потім CRT/dynamic linking, PE/COFF/AArch64, relocation coverage та libraries; не видаляти системний fallback до паритету й перевірки binaries. Власний linker != заміна libc/CRT.
- Поступово зробити незалежний installer/SDK і статичний compiler там, де реально підтримано. Верифікована reproducibility, digest, provenance.
- Покращити .tkl/package manager: immutable pins, dependency resolution, offline/cache, lockfiles, deterministic builds, ABI/target checks, rollback. Не змінювати старий channel in place.
- Не підміняти рідний codegen на Zig/LLVM як короткий шлях. Зберігати прямий codegen і self-host.

### Beta.6 — системні цілі
- Bare-metal — важлива частина місії LumiOS, не видаляти з проекту. QEMU boot, Limine ELF, freestanding, target-specific memory/interrupt/system APIs, ABI, driver boundaries; реальний boot відрізняється від emit object.
- Linux/Windows x86-64, AArch64, i686, Wasm: окрема support matrix compile/link/run/self-host. Windows/DirectX та інших GPU — реальний runtime, не тільки object emission.
- Android: наявний Compose/JNI preview, APK/device validation і native target. TickDroid/AOT Android без JVM/GC — окремий великий проект, не обіцяти його завершення в beta.6 мови.
- Пріоритезувати системний Linux/bare-metal workflow, не тримати 1.0 заручником необмеженого переліку experimental targets: чітко позначити verified vs preview.

### RC → стабільний 1.0.0
- Freeze spec, нормальний compatibility policy, API/ABI baseline, security and memory/range/ownership audit. Вирішити всі blocker defects; жодних необґрунтованих promises production maturity. Відокремити experimental features.
- Реальні програми: Side-подібний GUI, системний CLI, бібліотека C/Rust/C++ bridge, freestanding target probe. Перевірити installed SDK, upgrade/rollback, cross-target і середовища.
- Готовий installable release, release notes, checksum, changelog, documentation/examples та tutorials.
- Математичний proof engine/формальна верифікація — після стабільної основи. Не називати теперішні range/borrow checks повною формальною верифікацією.

## 5. Робочий процес — обов'язково

1. Прочитай CHECKPOINTS.md, roadmap і фактичний код. Вибери наступну малу завершену задачу; не переписуй усе без причини, не засипай власника питаннями про вже відомі вимоги.
2. Реалізуй функціонал, додай focused positive/negative test, збери native compiler зі старого seed, перевір regression. Не витрачай весь ліміт на повторення одних тестів; повний suite і fixed point на межі checkpoint/релізу.
3. Збережи робочий commit у dev/tick-1.0-stable (без force push; якщо remote рухався — спочатку перевір). Не залишай незакомічені зміни єдиною копією. Онови CHECKPOINTS.md, spec/API і CHANGELOG, якщо зміни стосуються публічного поведінки.
4. Buildable checkpoint має бути придатний до `sh bootstrap/bootstrap.sh --dev`; не змінюй VERSION/seed лише для номера checkpoint. Для packaged beta онови все узгоджено (VERSION, version command, seed_name, bin/tick, seed checksum, docs, installer metadata, separate SDK channel) і перевір package, не переписуй минулі artifacts.
5. Чесно повідомляй commit/link, що фактично проходить, що skipped/unverified/не реалізовано. Продовжуй наступну задачу без зайвих погоджень, поки є можливість. Коли зупиняєшся — наступний агент має мати точний commit і конкретну наступну дію.

Поточна наступна задача після checkpoint 12: зібрати й перевірити SDK beta.2, потім beta.3 — SDK та Glide. Структуровані notes/help і складні форми inference залишаються подальшими покращеннями, а не блокерами beta.2. Beta.2 не закрита автоматично цим документом.
